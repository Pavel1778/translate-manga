//! Stage wrappers over the existing image/OCR/render/export modules.

use super::{JobCtx, Stage, TextBlock};
use crate::cleaner::{self, MagicWand};
use crate::exporter::{self, ExportOptions};
use crate::ocr;
use crate::page_analysis::{self, AnalyzeOptions, CropMode};
use crate::render::{self, FontCache};
use crate::stitcher::PageInfo;
use crate::util;
use image::RgbImage;
use rayon::prelude::*;
use serde_json::json;
use std::path::{Path, PathBuf};

pub fn registered_stages() -> &'static [&'static str] {
    &[
        "stitch",
        "detect",
        "ocr",
        "translate",
        "mask",
        "inpaint",
        "typeset",
        "export",
    ]
}

pub struct StitchStage {
    direction: String,
    crop: CropMode,
    crop_margin: u32,
    deskew: bool,
}

impl StitchStage {
    pub fn new(step: super::config::StitchStep) -> Result<Self, String> {
        if step.direction != "vertical" {
            return Err("stitch: поддерживается только direction = \"vertical\"".into());
        }
        let crop = CropMode::parse(&step.crop)
            .ok_or_else(|| format!("stitch: неизвестный crop = \"{}\"", step.crop))?;
        Ok(Self {
            direction: step.direction,
            crop,
            crop_margin: step.crop_margin,
            deskew: step.deskew,
        })
    }
}

impl Stage for StitchStage {
    fn name(&self) -> &'static str {
        "stitch"
    }

    fn run(&self, ctx: &mut JobCtx) -> Result<Vec<String>, String> {
        if ctx.page_paths.is_empty() {
            return Err("stitch: список страниц пуст".into());
        }
        let mut pages = Vec::with_capacity(ctx.page_paths.len());
        for path in &ctx.page_paths {
            let reader = image::ImageReader::open(path)
                .map_err(|error| format!("stitch: не удалось открыть {}: {error}", path.display()))?
                .with_guessed_format()
                .map_err(|error| format!("stitch: формат {}: {error}", path.display()))?;
            let mut reader = reader;
            reader.limits(util::decode_limits());
            let decoded = reader
                .decode()
                .map_err(|error| format!("stitch: декодирование {}: {error}", path.display()))?;
            pages.push(decoded.to_rgb8());
        }
        let options = AnalyzeOptions {
            mode: self.crop,
            margin: self.crop_margin,
            detect_skew: self.deskew,
            apply_deskew: self.deskew,
            ..Default::default()
        };
        let mut analyses = page_analysis::analyze_pages(&pages, &options);
        if self.deskew {
            for (page, analysis) in pages.iter_mut().zip(analyses.iter_mut()) {
                if analysis.skew_degrees.abs() >= 0.6 {
                    let (rotated, _) = page_analysis::deskew_image(page, analysis);
                    *page = rotated;
                    *analysis = page_analysis::analyze_page(page, analysis.index, &options);
                }
            }
        }
        for (page, analysis) in pages.iter_mut().zip(analyses.iter()) {
            *page = page_analysis::apply_crop(page, analysis);
        }
        let cropped = analyses
            .iter()
            .filter(|analysis| analysis.crop.is_some())
            .count();
        let blank = analyses.iter().filter(|analysis| analysis.blank).count();
        let duplicates = analyses
            .iter()
            .filter(|analysis| analysis.duplicate_of.is_some())
            .count();
        let splits = analyses
            .iter()
            .filter(|analysis| analysis.split_candidate)
            .count();
        let target_width = pages.iter().map(|page| page.width()).max().unwrap_or(1);
        for page in &mut pages {
            if page.width() != target_width {
                let height = ((page.height() as f64 * target_width as f64
                    / page.width().max(1) as f64)
                    .round() as u32)
                    .max(1);
                *page = image::imageops::resize(
                    page,
                    target_width,
                    height,
                    image::imageops::FilterType::Lanczos3,
                );
            }
        }
        let mut page_infos = Vec::with_capacity(pages.len());
        let mut y = 0u32;
        for (index, page) in pages.iter().enumerate() {
            page_infos.push(PageInfo {
                index,
                name: ctx.page_paths[index]
                    .file_name()
                    .map(|value| value.to_string_lossy().to_string())
                    .unwrap_or_else(|| format!("page-{}", index + 1)),
                path: ctx.page_paths[index].display().to_string(),
                width: page.width(),
                height: page.height(),
                y,
                format: "image".into(),
                extension_mismatch: false,
            });
            y += page.height();
        }
        let mut notes = vec![format!(
            "stitch: {} страниц, {}x{} ({})",
            pages.len(),
            target_width,
            y,
            self.direction
        )];
        notes.push(format!(
            "smart crop: {} cropped, {} blank, {} duplicates, {} split candidates",
            cropped, blank, duplicates, splits
        ));
        for analysis in analyses
            .iter()
            .filter(|analysis| {
                !analysis.notes.is_empty()
                    || !matches!(analysis.kind, page_analysis::PageKind::Content)
            })
            .take(12)
        {
            notes.push(format!(
                "page {}: {:?}{}{}",
                analysis.index + 1,
                analysis.kind,
                if analysis.blank { " blank" } else { "" },
                if analysis.notes.is_empty() {
                    String::new()
                } else {
                    format!(" — {}", analysis.notes.join("; "))
                }
            ));
        }
        ctx.page_analysis = analyses;
        ctx.pages = pages;
        ctx.page_infos = page_infos;
        ctx.rebuild_strip();
        Ok(notes)
    }
}

pub struct DetectStage {
    mode: String,
    boxes: Option<PathBuf>,
}

impl DetectStage {
    pub fn new(step: super::config::DetectStep, job_dir: &Path) -> Self {
        Self {
            mode: step.mode,
            boxes: step.boxes.map(|value| {
                let path = Path::new(&value);
                if path.is_absolute() {
                    path.to_path_buf()
                } else {
                    job_dir.join(path)
                }
            }),
        }
    }
}

impl Stage for DetectStage {
    fn name(&self) -> &'static str {
        "detect"
    }

    fn run(&self, ctx: &mut JobCtx) -> Result<Vec<String>, String> {
        if self.mode != "manual" {
            return Err(format!(
                "detect: режим {} не поддерживается (только manual)",
                self.mode
            ));
        }
        let Some(path) = &self.boxes else {
            return Ok(vec!["detect: boxes не задан, блоков нет".into()]);
        };
        let bytes = std::fs::read(path)
            .map_err(|error| format!("detect: не удалось прочитать {}: {error}", path.display()))?;
        let value: serde_json::Value = serde_json::from_slice(&bytes)
            .map_err(|error| format!("detect: JSON {}: {error}", path.display()))?;
        let items = value
            .get("boxes")
            .and_then(|value| value.as_array())
            .or_else(|| value.as_array())
            .ok_or_else(|| "detect: ожидался массив boxes".to_string())?;
        let mut blocks = Vec::new();
        for item in items {
            let page = item
                .get("page")
                .and_then(|value| value.as_u64())
                .unwrap_or(0) as usize;
            let x = item
                .get("x")
                .and_then(|value| value.as_f64())
                .unwrap_or(0.0) as f32;
            let y = item
                .get("y")
                .and_then(|value| value.as_f64())
                .unwrap_or(0.0) as f32;
            let w = item
                .get("w")
                .and_then(|value| value.as_f64())
                .unwrap_or(0.0) as f32;
            let h = item
                .get("h")
                .and_then(|value| value.as_f64())
                .unwrap_or(0.0) as f32;
            blocks.push(TextBlock {
                page,
                x,
                y,
                w,
                h,
                ..TextBlock::default()
            });
        }
        let count = blocks.len();
        ctx.blocks = blocks;
        Ok(vec![format!("detect: {count} ручных блоков")])
    }
}

pub struct OcrStage {
    lang: String,
    parallel: bool,
}

impl OcrStage {
    pub fn new(step: super::config::OcrStep) -> Self {
        Self {
            lang: step.lang,
            parallel: step.parallel,
        }
    }
}

impl Stage for OcrStage {
    fn name(&self) -> &'static str {
        "ocr"
    }

    fn run(&self, ctx: &mut JobCtx) -> Result<Vec<String>, String> {
        if ctx.pages.is_empty() {
            return Err("ocr: нет страниц".into());
        }
        if ctx.blocks.is_empty() {
            let results: Vec<Result<ocr::OcrPageResult, String>> = if self.parallel {
                (0..ctx.pages.len())
                    .into_par_iter()
                    .map(|index| ocr::recognize_page_multi(&ctx.pages[index], index, &self.lang))
                    .collect()
            } else {
                (0..ctx.pages.len())
                    .map(|index| ocr::recognize_page_multi(&ctx.pages[index], index, &self.lang))
                    .collect()
            };
            let mut blocks = Vec::new();
            for result in results {
                let page = result?;
                for region in page.regions {
                    blocks.push(TextBlock {
                        page: page.page_index,
                        x: region.x,
                        y: region.y,
                        w: region.w,
                        h: region.h,
                        text: region.text,
                        confidence: region.confidence,
                    });
                }
            }
            let count = blocks.len();
            ctx.blocks = blocks;
            return Ok(vec![format!("ocr: {count} регионов")]);
        }

        let pages = &ctx.pages;
        let blocks = &ctx.blocks;
        let results: Vec<Result<TextBlock, String>> = if self.parallel {
            blocks
                .par_iter()
                .map(|block| recognize_block(pages, block, &self.lang))
                .collect()
        } else {
            blocks
                .iter()
                .map(|block| recognize_block(pages, block, &self.lang))
                .collect()
        };
        let mut recognized = Vec::with_capacity(results.len());
        for result in results {
            recognized.push(result?);
        }
        let count = recognized
            .iter()
            .filter(|block| !block.text.is_empty())
            .count();
        ctx.blocks = recognized;
        Ok(vec![format!("ocr: {count} блоков с текстом")])
    }
}

fn recognize_block(pages: &[RgbImage], block: &TextBlock, lang: &str) -> Result<TextBlock, String> {
    let page = pages
        .get(block.page)
        .ok_or_else(|| format!("ocr: страница {} не найдена", block.page))?;
    let x = block.x.max(0.0).round() as u32;
    let y = block.y.max(0.0).round() as u32;
    let w = block.w.max(1.0).round() as u32;
    let h = block.h.max(1.0).round() as u32;
    let x = x.min(page.width().saturating_sub(1));
    let y = y.min(page.height().saturating_sub(1));
    let w = w.min(page.width() - x).max(1);
    let h = h.min(page.height() - y).max(1);
    let crop = image::imageops::crop_imm(page, x, y, w, h).to_image();
    let result = ocr::recognize_region(&crop, lang)?;
    let mut next = block.clone();
    next.text = result.text;
    next.confidence = result.confidence;
    Ok(next)
}

pub struct TranslateStage {
    provider: String,
    target: Option<String>,
}

impl TranslateStage {
    pub fn new(step: super::config::TranslateStep) -> Self {
        Self {
            provider: step.provider,
            target: step.target,
        }
    }
}

impl Stage for TranslateStage {
    fn name(&self) -> &'static str {
        "translate"
    }

    fn run(&self, ctx: &mut JobCtx) -> Result<Vec<String>, String> {
        let provider = self.provider.to_ascii_lowercase();
        if matches!(provider.as_str(), "none" | "passthrough" | "stub") {
            return Ok(vec![format!(
                "translate: провайдер {provider}, перевод не выполняется ({} блоков)",
                ctx.blocks.len()
            )]);
        }
        let mut message = format!(
            "translate: провайдер {} требует настроек GUI/ключа; в CLI поддержан только none",
            self.provider
        );
        if let Some(target) = &self.target {
            message.push_str(&format!(" (target={target})"));
        }
        Err(message)
    }
}

pub struct MaskStage {
    mode: String,
    page: Option<usize>,
    seed: Option<[u32; 2]>,
    tolerance: u8,
    contiguous: bool,
}

impl MaskStage {
    pub fn new(step: super::config::MaskStep) -> Self {
        Self {
            mode: step.mode,
            page: step.page,
            seed: step.seed,
            tolerance: step.tolerance,
            contiguous: step.contiguous,
        }
    }
}

impl Stage for MaskStage {
    fn name(&self) -> &'static str {
        "mask"
    }

    fn run(&self, ctx: &mut JobCtx) -> Result<Vec<String>, String> {
        if self.mode != "magic_wand" {
            return Err(format!("mask: режим {} не поддерживается", self.mode));
        }
        let page = self.page.unwrap_or(0);
        let image = ctx
            .pages
            .get(page)
            .ok_or_else(|| format!("mask: страница {page} не найдена"))?;
        let seed = self
            .seed
            .ok_or_else(|| "mask: для magic_wand нужен seed = [x, y]".to_string())?;
        let mask = cleaner::magic_wand(
            image,
            &MagicWand {
                seed: (seed[0], seed[1]),
                tolerance: self.tolerance,
                contiguous: self.contiguous,
            },
        )?;
        let selected = mask.as_slice().iter().filter(|value| **value != 0).count();
        ctx.masks.push((page, mask));
        Ok(vec![format!(
            "mask: magic_wand, страница {page}, {selected} px"
        )])
    }
}

pub struct InpaintStage {
    method: String,
    radius: u32,
}

impl InpaintStage {
    pub fn new(step: super::config::InpaintStep) -> Self {
        Self {
            method: step.method,
            radius: step.radius,
        }
    }
}

impl Stage for InpaintStage {
    fn name(&self) -> &'static str {
        "inpaint"
    }

    fn run(&self, ctx: &mut JobCtx) -> Result<Vec<String>, String> {
        if ctx.pages.is_empty() {
            return Err("inpaint: нет страниц".into());
        }
        let masks = if ctx.masks.is_empty() {
            masks_from_blocks(ctx)?
        } else {
            ctx.masks.clone()
        };
        if masks.is_empty() {
            return Err("inpaint: нет масок".into());
        }
        for (page, mask) in &masks {
            let image = ctx
                .pages
                .get(*page)
                .ok_or_else(|| format!("inpaint: страница {page} не найдена"))?;
            ctx.pages[*page] = cleaner::inpaint_patch(image, mask.as_slice(), &self.method);
        }
        ctx.rebuild_strip();
        Ok(vec![format!(
            "inpaint: {} масок, method={}, radius={}",
            masks.len(),
            self.method,
            self.radius
        )])
    }
}

fn masks_from_blocks(ctx: &JobCtx) -> Result<Vec<(usize, cleaner::Mask)>, String> {
    let mut masks: Vec<(usize, cleaner::Mask)> = Vec::new();
    for block in &ctx.blocks {
        let page = ctx
            .pages
            .get(block.page)
            .ok_or_else(|| format!("inpaint: страница {} не найдена", block.page))?;
        let mut mask = cleaner::Mask::new(page.width(), page.height());
        let x0 = block.x.max(0.0) as u32;
        let y0 = block.y.max(0.0) as u32;
        let x1 = (block.x + block.w).max(0.0) as u32;
        let y1 = (block.y + block.h).max(0.0) as u32;
        for y in y0..y1.min(page.height()) {
            for x in x0..x1.min(page.width()) {
                mask.data[y as usize * mask.width as usize + x as usize] = 255;
            }
        }
        masks.push((block.page, mask));
    }
    Ok(masks)
}

pub struct TypesetStage {
    font: String,
    auto_fit: bool,
    font_size: f32,
}

impl TypesetStage {
    pub fn new(step: super::config::TypesetStep) -> Self {
        Self {
            font: step.font,
            auto_fit: step.auto_fit,
            font_size: step.font_size,
        }
    }
}

impl Stage for TypesetStage {
    fn name(&self) -> &'static str {
        "typeset"
    }

    fn run(&self, ctx: &mut JobCtx) -> Result<Vec<String>, String> {
        if ctx.blocks.is_empty() {
            return Ok(vec!["typeset: нет блоков".into()]);
        }
        let mut fonts = FontCache::new();
        let mut rendered = 0usize;
        for page_index in 0..ctx.pages.len() {
            let items: Vec<serde_json::Value> = ctx
                .blocks
                .iter()
                .filter(|block| block.page == page_index && !block.text.trim().is_empty())
                .map(|block| {
                    json!({
                        "kind": "text",
                        "x": block.x,
                        "y": block.y,
                        "w": block.w.max(8.0),
                        "h": block.h.max(8.0),
                        "text": block.text,
                        "fontFamily": self.font,
                        "fontSize": self.font_size,
                        "color": "#000000",
                        "lineSpacing": 1.2,
                        "align": "center",
                        "autoFit": self.auto_fit,
                        "visible": true,
                        "layer": "text"
                    })
                })
                .collect();
            if items.is_empty() {
                continue;
            }
            let page = &ctx.pages[page_index];
            let mut canvas = util::rgba_region(page, 0, 0, page.width(), page.height());
            render::render_items(&mut canvas, &items, 0, &mut fonts);
            ctx.pages[page_index] = image::DynamicImage::ImageRgba8(canvas).to_rgb8();
            rendered += items.len();
        }
        ctx.rebuild_strip();
        Ok(vec![format!("typeset: {rendered} блоков")])
    }
}

pub struct ExportStage {
    format: String,
    out: PathBuf,
    quality: u8,
    scale: f32,
}

impl ExportStage {
    pub fn new(step: super::config::ExportStep, job_dir: &Path) -> Self {
        let out = Path::new(&step.out);
        Self {
            format: step.format,
            out: if out.is_absolute() {
                out.to_path_buf()
            } else {
                job_dir.join(out)
            },
            quality: step.quality,
            scale: step.scale,
        }
    }
}

impl Stage for ExportStage {
    fn name(&self) -> &'static str {
        "export"
    }

    fn run(&self, ctx: &mut JobCtx) -> Result<Vec<String>, String> {
        let strip = ctx
            .strip
            .as_ref()
            .ok_or_else(|| "export: нет ленты".to_string())?;
        let rects = ctx.page_rects();
        if rects.is_empty() {
            return Err("export: нет страниц".into());
        }
        std::fs::create_dir_all(&self.out).map_err(|error| {
            format!("export: не удалось создать {}: {error}", self.out.display())
        })?;
        let format = match self.format.to_ascii_lowercase().as_str() {
            "jpg" | "jpeg" => "jpg",
            "png" => "png",
            "cbz" => "cbz",
            "psd" => "psd",
            "webp" => "webp",
            "pdf" => "pdf",
            other => return Err(format!("export: формат {other} не поддерживается")),
        };
        let options = ExportOptions {
            format: format.into(),
            max_height: 4000,
            quality: self.quality.clamp(30, 100),
            scale: self.scale,
            zip: false,
            archive_name: ctx.params.job_id.clone(),
            page_index: None,
            mobile_width: None,
            text_boost: None,
            page_wise: true,
            page_start: None,
            page_end: None,
        };
        let result = exporter::export_pages(strip, &[], &self.out, &options, &rects)?;
        let mut notes = vec![format!(
            "export: {} файлов в {}",
            result.files.len(),
            self.out.display()
        )];
        if let Some(zip) = result.zip_path {
            notes.push(format!("export: архив {}", zip.display()));
        }
        Ok(notes)
    }
}
