//! Stage wrappers over the existing image/OCR/render/export modules.

use super::{JobCtx, Stage, TextBlock};
use crate::ai;
use crate::ai_settings::ProviderConfig;
use crate::cleaner::{self, MagicWand};
use crate::dialogue::{self, DialogueRegion, PageSpan};
use crate::exporter::{self, ExportOptions};
use crate::glossary::Glossary;
use crate::ocr;
use crate::page_analysis::{self, AnalyzeOptions, CropMode, CropRect};
use crate::qa::{ChapterQa, PageQa, RegionQa};
use crate::render::{self, FontCache};
use crate::stitcher::PageInfo;
use crate::translation;
use crate::util;
use crate::vision;
use image::RgbImage;
use rayon::prelude::*;
use serde_json::json;
use std::path::{Path, PathBuf};

/// Below this size Russian text stops being readable, so the block is left alone.
const MIN_READABLE_FONT: f32 = 10.0;

pub fn registered_stages() -> &'static [&'static str] {
    &[
        "stitch",
        "detect",
        "ocr",
        "translate",
        "mask",
        "inpaint",
        "typeset",
        "qa",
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
        let similar = analyses
            .iter()
            .filter(|analysis| analysis.similar_to.is_some())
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
            "smart crop: {} cropped, {} blank, {} exact duplicates, {} similar (not reused), {} split candidates",
            cropped, blank, duplicates, similar, splits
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
    language: String,
}

impl DetectStage {
    pub fn new(step: super::config::DetectStep, job_dir: &Path, language: &str) -> Self {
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
            language: step.language.unwrap_or_else(|| language.to_string()),
        }
    }
}

impl Stage for DetectStage {
    fn name(&self) -> &'static str {
        "detect"
    }

    fn run(&self, ctx: &mut JobCtx) -> Result<Vec<String>, String> {
        let mut blocks: Vec<TextBlock> = match self.mode.as_str() {
            "auto" => {
                if ctx.pages.is_empty() {
                    return Err("detect: нет страниц".into());
                }
                let mut blocks = Vec::new();
                for (page_index, page) in ctx.pages.iter().enumerate() {
                    for rect in vision::detect_bubbles(page) {
                        blocks.push(TextBlock {
                            page: page_index,
                            x: rect.x as f32,
                            y: rect.y as f32,
                            w: rect.w as f32,
                            h: rect.h as f32,
                            kind: "unknown".into(),
                            translatable: true,
                            ..Default::default()
                        });
                    }
                }
                blocks
            }
            "manual" => {
                let Some(path) = &self.boxes else {
                    return Ok(vec!["detect: boxes не задан, блоков нет".into()]);
                };
                let bytes = std::fs::read(path).map_err(|error| {
                    format!("detect: не удалось прочитать {}: {error}", path.display())
                })?;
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
                        kind: "unknown".into(),
                        translatable: true,
                        ..Default::default()
                    });
                }
                blocks
            }
            other => {
                return Err(format!(
                    "detect: режим {other} не поддерживается (manual|auto)"
                ))
            }
        };
        blocks = order_blocks(blocks, &self.language);
        let count = blocks.len();
        let artifact = json!({
            "mode": self.mode,
            "language": self.language,
            "blocks": blocks.iter().map(|block| json!({
                "page": block.page,
                "x": block.x,
                "y": block.y,
                "w": block.w,
                "h": block.h,
            })).collect::<Vec<_>>(),
        });
        let _ = std::fs::write(
            ctx.paths.job_dir.join("detect_blocks.json"),
            serde_json::to_vec_pretty(&artifact).unwrap_or_default(),
        );
        ctx.language = self.language.clone();
        ctx.blocks = blocks;
        Ok(vec![format!(
            "detect: {count} блоков ({}), порядок чтения {}",
            self.mode, self.language
        )])
    }
}

/// Sorts blocks by page, then by the CJK reading order of that page.
fn order_blocks(blocks: Vec<TextBlock>, language: &str) -> Vec<TextBlock> {
    let mut pages: std::collections::BTreeMap<usize, Vec<usize>> =
        std::collections::BTreeMap::new();
    for (index, block) in blocks.iter().enumerate() {
        pages.entry(block.page).or_default().push(index);
    }
    let mut ordered = Vec::with_capacity(blocks.len());
    for indices in pages.values() {
        let mut regions: Vec<vision::OrderedRegion> = indices
            .iter()
            .map(|index| {
                let block = &blocks[*index];
                vision::OrderedRegion {
                    id: index.to_string(),
                    page: block.page,
                    bbox: block_rect(block),
                    kind: vision::RegionKind::Unknown,
                    order: 0,
                }
            })
            .collect();
        vision::reading_order(&mut regions, language);
        for region in regions {
            if let Ok(index) = region.id.parse::<usize>() {
                ordered.push(blocks[index].clone());
            }
        }
    }
    ordered
}

fn block_rect(block: &TextBlock) -> CropRect {
    CropRect {
        x: block.x.max(0.0) as u32,
        y: block.y.max(0.0) as u32,
        w: block.w.max(1.0) as u32,
        h: block.h.max(1.0) as u32,
    }
}

pub struct OcrStage {
    lang: String,
    parallel: bool,
    reuse_duplicates: bool,
    fallback: bool,
}

impl OcrStage {
    pub fn new(step: super::config::OcrStep) -> Self {
        Self {
            lang: step.lang,
            parallel: step.parallel,
            reuse_duplicates: step.reuse_duplicates,
            fallback: step.fallback,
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
        let duplicates = ctx.duplicate_map();
        if ctx.blocks.is_empty() {
            let targets: Vec<usize> = (0..ctx.pages.len())
                .filter(|index| duplicates.get(*index).copied().flatten().is_none())
                .collect();
            let results: Vec<(usize, Result<ocr::OcrPageResult, String>)> = if self.parallel {
                targets
                    .par_iter()
                    .map(|index| {
                        (
                            *index,
                            ocr::recognize_page_multi(&ctx.pages[*index], *index, &self.lang),
                        )
                    })
                    .collect()
            } else {
                targets
                    .iter()
                    .map(|index| {
                        (
                            *index,
                            ocr::recognize_page_multi(&ctx.pages[*index], *index, &self.lang),
                        )
                    })
                    .collect()
            };
            let mut blocks = Vec::new();
            for (index, result) in results {
                let page = result?;
                let found = page.regions.len();
                for region in page.regions {
                    blocks.push(TextBlock {
                        page: index,
                        x: region.x,
                        y: region.y,
                        w: region.w,
                        h: region.h,
                        text: region.text,
                        confidence: region.confidence,
                        kind: "unknown".into(),
                        translatable: true,
                        ..Default::default()
                    });
                }
                // Page segmentation misses isolated bubbles far more often than
                // character recognition fails. When it found little, read the
                // bubbles the CPU detector sees and keep whatever has text.
                if self.fallback && found < 2 {
                    for rect in vision::detect_bubbles(&ctx.pages[index])
                        .into_iter()
                        .take(40)
                    {
                        let candidate = TextBlock {
                            page: index,
                            x: rect.x as f32,
                            y: rect.y as f32,
                            w: rect.w as f32,
                            h: rect.h as f32,
                            kind: "unknown".into(),
                            translatable: true,
                            ..Default::default()
                        };
                        if let Ok(read) = recognize_block(&ctx.pages, &candidate, &self.lang) {
                            if !read.text.trim().is_empty() {
                                blocks.push(read);
                            }
                        }
                    }
                }
            }
            ctx.blocks = blocks;
        } else {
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
            ctx.blocks = recognized;
        }

        let mut reused = 0usize;
        if self.reuse_duplicates {
            let canonical = ctx.blocks.clone();
            let mut copies = Vec::new();
            for (page, source) in duplicates.iter().enumerate() {
                let Some(source) = source else { continue };
                if *source == page {
                    continue;
                }
                for block in canonical.iter().filter(|block| block.page == *source) {
                    let mut copy = block.clone();
                    copy.page = page;
                    copies.push(copy);
                    reused += 1;
                }
            }
            if !copies.is_empty() {
                ctx.blocks.append(&mut copies);
                ctx.blocks = order_blocks(ctx.blocks.clone(), &ctx.language);
            }
        }

        let raw_dir = ctx.paths.job_dir.clone();
        write_blocks(&raw_dir, "ocr_blocks_raw.json", &ctx.blocks);
        let (kept, fragments, empty, dropped) = classify_blocks(ctx);
        write_blocks(&raw_dir, "ocr_blocks.json", &kept);
        write_blocks(&raw_dir, "ocr_fragments.json", &fragments);
        let fragment_count = fragments.len();
        ctx.ocr_fragments = fragments;
        let with_text = kept.len();
        ctx.blocks = kept;
        let mut notes = vec![format!(
            "ocr: {with_text} блоков с текстом, {empty} пустых (OCR не прочитал), {fragment_count} фрагментов (<2 CJK, сохранены для проверки), {dropped} явно нерелевантных"
        )];
        if reused > 0 {
            notes.push(format!(
                "ocr: {reused} блоков переиспользованы с канонических дубликатов"
            ));
        }
        Ok(notes)
    }
}

/// Union of the OCR lines as a fraction of the cropped region (0..1).
///
/// `OcrLine` stores normalized coordinates, so the caller maps the result back
/// to page pixels with the block box.
pub(crate) fn lines_box(
    lines: &[ocr::OcrLine],
    _width: u32,
    _height: u32,
) -> Option<(f32, f32, f32, f32)> {
    let first = lines.first()?;
    let mut x0 = first.x;
    let mut y0 = first.y;
    let mut x1 = first.x + first.w;
    let mut y1 = first.y + first.h;
    for line in lines.iter().skip(1) {
        x0 = x0.min(line.x);
        y0 = y0.min(line.y);
        x1 = x1.max(line.x + line.w);
        y1 = y1.max(line.y + line.h);
    }
    Some((
        x0,
        y0,
        (x1 - x0).max(f32::EPSILON),
        (y1 - y0).max(f32::EPSILON),
    ))
}

fn write_blocks(dir: &Path, name: &str, blocks: &[TextBlock]) {
    let artifact = json!({
        "blocks": blocks.iter().map(|block| json!({
            "page": block.page,
            "x": block.x,
            "y": block.y,
            "w": block.w,
            "h": block.h,
            "text": block.text,
            "confidence": block.confidence,
            "kind": block.kind,
            "textBox": block.text_box,
        })).collect::<Vec<_>>(),
    });
    let _ = std::fs::write(
        dir.join(name),
        serde_json::to_vec_pretty(&artifact).unwrap_or_default(),
    );
}

fn is_cjk(ch: char) -> bool {
    matches!(ch, '\u{4e00}'..='\u{9fff}' | '\u{3400}'..='\u{4dbf}' | '\u{3040}'..='\u{30ff}' | '\u{ac00}'..='\u{d7af}')
}

/// A CJK region with a single glyph and no punctuation is an OCR fragment of a
/// larger bubble or background noise; the project has always rejected it.
pub(crate) fn is_cjk_fragment(text: &str, language: &str) -> bool {
    let cjk_language = language.starts_with("chi")
        || language.starts_with("jpn")
        || language.starts_with("kor")
        || language.starts_with("zh")
        || language.starts_with("ja");
    if !cjk_language {
        return false;
    }
    let cjk = text.chars().filter(|ch| is_cjk(*ch)).count();
    let punctuation = text
        .chars()
        .any(|ch| matches!(ch, '。' | '！' | '？' | '…' | '!' | '?' | '，' | ','));
    cjk < 2 && !punctuation
}

/// Drops empty and non-translatable regions; records the vision kind.
fn classify_blocks(ctx: &mut JobCtx) -> (Vec<TextBlock>, Vec<TextBlock>, usize, usize) {
    let page_count = ctx.pages.len();
    let language = ctx.language.clone();
    let mut kept = Vec::new();
    let mut fragments: Vec<TextBlock> = Vec::new();
    let mut empty = 0usize;
    let mut dropped = 0usize;
    for block in std::mem::take(&mut ctx.blocks) {
        if block.text.trim().is_empty() {
            empty += 1;
            continue;
        }
        if is_cjk_fragment(&block.text, &language) {
            let mut fragment = block;
            fragment.translatable = false;
            fragment.kind = "fragment".into();
            fragments.push(fragment);
            continue;
        }
        let Some(page) = ctx.pages.get(block.page) else {
            empty += 1;
            continue;
        };
        let classification = vision::classify(vision::RegionView {
            image: page,
            bbox: block_rect(&block),
            text: &block.text,
            ocr_confidence: block.confidence,
            page_index: block.page,
            page_count,
            language: &language,
        });
        let mut next = block;
        next.kind = format!("{:?}", classification.kind).to_lowercase();
        next.translatable = classification.translatable;
        // Only clearly non-dialogue regions are dropped: an uncertain
        // classification must reach the translator and the reviewer instead of
        // disappearing from the chapter.
        let clearly_skippable = !classification.translatable
            && classification.confidence >= 0.7
            && matches!(
                classification.kind,
                vision::RegionKind::Watermark
                    | vision::RegionKind::Logo
                    | vision::RegionKind::Sfx
                    | vision::RegionKind::Decoration
            );
        if clearly_skippable {
            dropped += 1;
        } else {
            kept.push(next);
        }
    }
    (kept, fragments, empty, dropped)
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
    if let Some(bounds) = lines_box(&result.lines, result.width, result.height) {
        // OcrLine coordinates are normalized to 0..1 of the cropped region.
        next.text_box = Some([
            block.x + bounds.0 * block.w,
            block.y + bounds.1 * block.h,
            (bounds.2 * block.w).max(1.0),
            (bounds.3 * block.h).max(1.0),
        ]);
    }
    Ok(next)
}

pub struct TranslateStage {
    provider: String,
    target: Option<String>,
    model: Option<String>,
    base_url: Option<String>,
    api_key_env: Option<String>,
    context: Option<String>,
    review: bool,
}

impl TranslateStage {
    pub fn new(step: super::config::TranslateStep) -> Self {
        Self {
            provider: step.provider,
            target: step.target,
            model: step.model,
            base_url: step.base_url,
            api_key_env: step.api_key_env,
            context: step.context,
            review: step.review,
        }
    }

    fn provider_config(&self) -> Result<(ProviderConfig, Option<String>), String> {
        let kind = self.provider.to_ascii_lowercase();
        let (default_url, default_model) = match kind.as_str() {
            "ollama" => ("http://127.0.0.1:11434", Some("qwen2.5")),
            "openai" => ("https://api.openai.com/v1", Some("gpt-4o-mini")),
            "openrouter" => ("https://openrouter.ai/api/v1", None),
            "anthropic" => ("https://api.anthropic.com", None),
            "gemini" => ("https://generativelanguage.googleapis.com", None),
            other => {
                return Err(format!(
                    "translate: провайдер {other} не поддерживается (ollama|openai|openrouter|anthropic|gemini|none)"
                ))
            }
        };
        let model = self
            .model
            .clone()
            .or_else(|| default_model.map(|value| value.to_string()))
            .ok_or_else(|| format!("translate: для провайдера {kind} задайте model в job-файле"))?;
        let config = ProviderConfig {
            id: kind.clone(),
            name: kind.clone(),
            kind: kind.clone(),
            base_url: self
                .base_url
                .clone()
                .unwrap_or_else(|| default_url.to_string()),
            model,
            max_tokens: None,
        };
        let key = match &self.api_key_env {
            Some(name) => std::env::var(name).ok(),
            None => {
                let name = match kind.as_str() {
                    "openai" => "OPENAI_API_KEY",
                    "openrouter" => "OPENROUTER_API_KEY",
                    "anthropic" => "ANTHROPIC_API_KEY",
                    "gemini" => "GEMINI_API_KEY",
                    _ => "",
                };
                if name.is_empty() {
                    None
                } else {
                    std::env::var(name).ok()
                }
            }
        };
        if key.is_none() && !matches!(kind.as_str(), "ollama") {
            return Err(format!(
                "translate: не найден API-ключ для {kind}; задайте api_key_env в job-файле"
            ));
        }
        Ok((config, key))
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
        if ctx.blocks.is_empty() {
            return Ok(vec!["translate: нет блоков".into()]);
        }
        let (config, key) = self.provider_config()?;
        let target = self.target.clone().unwrap_or_else(|| "ru".into());
        let glossary = ctx.glossary.clone().unwrap_or_default();
        let spans: Vec<PageSpan> = ctx
            .page_infos
            .iter()
            .map(|page| PageSpan {
                page: page.index,
                top: page.y,
                bottom: page.y + page.height,
            })
            .collect();
        let regions: Vec<DialogueRegion> = ctx
            .blocks
            .iter()
            .enumerate()
            .map(|(index, block)| DialogueRegion {
                id: format!("b{index}"),
                page: block.page,
                bbox: block_rect(block),
                text: block.text.clone(),
                kind: vision::RegionKind::Speech,
                ocr_confidence: block.confidence,
            })
            .collect();
        let units = dialogue::build_units(&regions, &spans, &ctx.language, &glossary);
        if units.is_empty() {
            return Ok(vec!["translate: нет логических реплик".into()]);
        }
        let pairs = glossary_pairs(&glossary, &ctx.blocks);
        let context = self.context.clone().unwrap_or_default();
        let instructions =
            translation::build_instructions(vision::RegionKind::Speech, None, &pairs);
        let requests: Vec<(String, String)> = units
            .iter()
            .map(|unit| (unit.id.clone(), unit.text.clone()))
            .collect();
        let translated = tauri::async_runtime::block_on(ai::translate_batch(
            &config,
            key.as_deref(),
            &requests,
            &target,
            &pairs,
            &context,
            &instructions,
        ))?;
        let mut by_unit: std::collections::HashMap<String, String> = translated
            .into_iter()
            .map(|(id, text)| {
                (
                    id,
                    glossary.apply_locked(&translation::clean_model_output(&text)),
                )
            })
            .collect();

        let mut reviewed = 0usize;
        if self.review {
            let review_requests: Vec<(String, String)> = units
                .iter()
                .filter_map(|unit| {
                    let draft = by_unit.get(&unit.id)?;
                    Some((
                        unit.id.clone(),
                        translation::review_context(&unit.text, draft, &context, &pairs),
                    ))
                })
                .collect();
            if !review_requests.is_empty() {
                let reviewed_batch = tauri::async_runtime::block_on(ai::translate_batch(
                    &config,
                    key.as_deref(),
                    &review_requests,
                    &target,
                    &pairs,
                    &context,
                    translation::review_instructions(),
                ))?;
                for (id, text) in reviewed_batch {
                    let cleaned = glossary.apply_locked(&translation::clean_model_output(&text));
                    if !cleaned.trim().is_empty() {
                        by_unit.insert(id, cleaned);
                        reviewed += 1;
                    }
                }
            }
        }

        let mut units = units;
        let mut translated_units = 0usize;
        for unit in units.iter_mut() {
            if let Some(text) = by_unit.get(&unit.id) {
                if !text.trim().is_empty() {
                    unit.translation = text.clone();
                    unit.status = if self.review {
                        "reviewed"
                    } else {
                        "translated"
                    }
                    .into();
                    translated_units += 1;
                }
            }
            for region_id in &unit.region_ids {
                if let Some(index) = region_id
                    .strip_prefix('b')
                    .and_then(|value| value.parse::<usize>().ok())
                {
                    if let Some(block) = ctx.blocks.get_mut(index) {
                        block.translation = unit.translation.clone();
                    }
                }
            }
        }
        let skipped = units
            .iter()
            .filter(|unit| unit.translation.trim().is_empty())
            .count();
        ctx.units = units;

        let job_dir = ctx.paths.job_dir.clone();
        let _ = std::fs::write(
            job_dir.join("dialogue_units.json"),
            serde_json::to_vec_pretty(&ctx.units).unwrap_or_default(),
        );
        let translations = json!({
            "provider": config.kind,
            "model": config.model,
            "target": target,
            "review": self.review,
            "units": ctx.units.len(),
            "translated": translated_units,
            "skipped": skipped,
            "items": ctx.units.iter().map(|unit| json!({
                "id": unit.id,
                "pageStart": unit.page_start,
                "pageEnd": unit.page_end,
                "source": unit.text,
                "translation": unit.translation,
                "status": unit.status,
            })).collect::<Vec<_>>(),
        });
        let _ = std::fs::write(
            job_dir.join("translations.json"),
            serde_json::to_vec_pretty(&translations).unwrap_or_default(),
        );

        let mut notes = vec![format!(
            "translate: {} из {} реплик переведено ({}, {}{})",
            translated_units,
            ctx.units.len(),
            config.kind,
            config.model,
            if self.review {
                format!(", review {reviewed}")
            } else {
                String::new()
            }
        )];
        if skipped > 0 {
            notes.push(format!(
                "translate: {skipped} реплик без перевода — требуют ручной проверки"
            ));
        }
        Ok(notes)
    }
}

fn glossary_pairs(glossary: &Glossary, blocks: &[TextBlock]) -> Vec<(String, String)> {
    let joined: String = blocks
        .iter()
        .map(|block| block.text.as_str())
        .collect::<Vec<_>>()
        .join("\n");
    glossary.prompt_pairs(&joined, 32)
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
    clean: bool,
}

impl TypesetStage {
    pub fn new(step: super::config::TypesetStep) -> Self {
        Self {
            font: step.font,
            auto_fit: step.auto_fit,
            font_size: step.font_size,
            clean: step.clean,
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
        let mut unreadable = 0usize;
        for page_index in 0..ctx.pages.len() {
            let indices: Vec<usize> = ctx
                .blocks
                .iter()
                .enumerate()
                .filter(|(_, block)| {
                    block.page == page_index && !block.translation.trim().is_empty()
                })
                .map(|(index, _)| index)
                .collect();
            if indices.is_empty() {
                continue;
            }
            let mut items = Vec::new();
            for index in indices {
                let (x, y, w, h, text) = {
                    let block = &ctx.blocks[index];
                    (
                        block.x,
                        block.y,
                        block.w.max(8.0),
                        block.h.max(8.0),
                        block.translation.clone(),
                    )
                };
                if self.clean {
                    let pad = 2.0;
                    let report = {
                        let page = &mut ctx.pages[page_index];
                        cleaner::erase_text_region(
                            page,
                            (x - pad).max(0.0) as i32,
                            (y - pad).max(0.0) as i32,
                            (w + pad * 2.0) as u32,
                            (h + pad * 2.0) as u32,
                            "telea",
                        )
                    };
                    ctx.cleaning.attempted += 1;
                    let erased = report.map(|value| value.applied).unwrap_or(false);
                    if erased {
                        ctx.cleaning.succeeded += 1;
                    } else {
                        ctx.cleaning.rejected += 1;
                    }
                    ctx.blocks[index].cleaned = erased;
                }
                let fitted = if self.auto_fit {
                    fonts
                        .get_for_text(&self.font, false, false, &text)
                        .map(|font| {
                            render::fit_font_size(
                                &font,
                                &text,
                                w,
                                h,
                                1.2,
                                MIN_READABLE_FONT,
                                self.font_size.max(MIN_READABLE_FONT),
                            )
                        })
                        .unwrap_or(self.font_size)
                } else {
                    self.font_size
                };
                if fitted < MIN_READABLE_FONT {
                    ctx.blocks[index].fits = false;
                    unreadable += 1;
                    continue;
                }
                ctx.blocks[index].fits = true;
                ctx.blocks[index].font_size = fitted;
                items.push(json!({
                    "kind": "text",
                    "x": x,
                    "y": y,
                    "w": w,
                    "h": h,
                    "text": text,
                    "fontFamily": self.font,
                    "fontSize": fitted,
                    "color": "#000000",
                    "lineSpacing": 1.2,
                    "align": "center",
                    "autoFit": false,
                    "visible": true,
                    "layer": "text"
                }));
            }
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
        let mut notes = vec![format!("typeset: {rendered} блоков")];
        if self.clean {
            notes.push(format!(
                "typeset: очищено {} из {} ({} отклонено)",
                ctx.cleaning.succeeded, ctx.cleaning.attempted, ctx.cleaning.rejected
            ));
        }
        if unreadable > 0 {
            notes.push(format!(
                "typeset: {unreadable} блоков пропущено — текст не помещается без нечитаемого кегля"
            ));
        }
        Ok(notes)
    }
}

pub struct QaStage {
    out: PathBuf,
}

impl QaStage {
    pub fn new(step: super::config::QaStep, job_dir: &Path) -> Self {
        let out = Path::new(&step.out);
        Self {
            out: if out.is_absolute() {
                out.to_path_buf()
            } else {
                job_dir.join(out)
            },
        }
    }
}

impl Stage for QaStage {
    fn name(&self) -> &'static str {
        "qa"
    }

    fn run(&self, ctx: &mut JobCtx) -> Result<Vec<String>, String> {
        let mut fonts = FontCache::new();
        let mut missing_glyphs = 0usize;
        let pages: Vec<PageQa> = ctx
            .page_analysis
            .iter()
            .map(|analysis| PageQa {
                page: analysis.index,
                width: analysis.width,
                height: analysis.height,
                kind: analysis.kind,
                blank: analysis.blank,
                crop: analysis.crop,
                duplicate_of: analysis.duplicate_of,
                regions: ctx
                    .blocks
                    .iter()
                    .filter(|block| block.page == analysis.index)
                    .count(),
                translated: ctx
                    .blocks
                    .iter()
                    .filter(|block| {
                        block.page == analysis.index && !block.translation.trim().is_empty()
                    })
                    .count(),
            })
            .collect();
        let mut regions = Vec::with_capacity(ctx.blocks.len());
        for (index, block) in ctx.blocks.iter().enumerate() {
            if !block.translation.trim().is_empty() {
                missing_glyphs +=
                    fonts.missing_glyphs("Noto Sans", false, false, &block.translation);
            }
            let issues = if block.translation.trim().is_empty() {
                Vec::new()
            } else {
                translation::quality_issues(&block.text, &block.translation, None)
            };
            regions.push(RegionQa {
                id: format!("p{}-b{}", block.page + 1, index),
                page: block.page,
                kind: block.kind.clone(),
                source: block.text.clone(),
                translation: block.translation.clone(),
                issues,
                font_size: block.font_size,
                detection_confidence: block.confidence,
                fits: block.fits,
                cleaned: block.cleaned,
            });
        }
        let qa = ChapterQa::from_parts(pages, regions, ctx.cleaning, missing_glyphs, Vec::new())
            .with_ocr_fragments(ctx.ocr_fragments.len());
        let bytes = serde_json::to_vec_pretty(&qa)
            .map_err(|error| format!("qa: не удалось сериализовать отчёт: {error}"))?;
        std::fs::write(&self.out, bytes)
            .map_err(|error| format!("qa: не удалось записать {}: {error}", self.out.display()))?;
        let mut notes = vec![format!(
            "qa: {} (переведено {}, пропущено {}, откатов очистки {}, проблем {})",
            self.out.display(),
            qa.translated,
            qa.skipped,
            qa.cleaning.rolled_back,
            qa.problems.len()
        )];
        notes.push(format!(
            "qa: cleaning={:.2} lettering={:.2} translation={:.2}",
            qa.scores["cleaning"].score,
            qa.scores["lettering"].score,
            qa.scores["translation"].score
        ));
        Ok(notes)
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
