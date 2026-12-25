use crate::psd::{rgba_from_rgb, write_psd, PsdLayer};
use crate::render::{render_item_layer, render_items, FontCache};
use crate::util::value_str;
use image::{ImageEncoder, RgbImage, RgbaImage};
use rayon::prelude::*;
use serde_json::Value;
use std::io::Write;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};

/// Cooperative cancellation for the currently running export. Only one export
/// runs at a time, so a single process-wide flag is enough.
static CANCEL: AtomicBool = AtomicBool::new(false);

pub fn reset_cancel() {
    CANCEL.store(false, Ordering::SeqCst);
}

pub fn request_cancel() {
    CANCEL.store(true, Ordering::SeqCst);
}

pub(crate) fn cancelled() -> bool {
    CANCEL.load(Ordering::SeqCst)
}

/// Stop the export if cancellation was requested, removing any files already
/// written in this run so a cancelled export leaves no partial output.
fn guard_cancel(files: &[PathBuf], is_cancelled: bool) -> Result<(), String> {
    if is_cancelled {
        for file in files {
            let _ = std::fs::remove_file(file);
        }
        Err("Экспорт отменён".into())
    } else {
        Ok(())
    }
}

/// Gather parallel page results in order. Cancellation removes every file that
/// was written before the flag was observed; a real error leaves the partial
/// output alone, matching the previous sequential behaviour.
fn collect_parallel_files(results: Vec<Result<PathBuf, String>>) -> Result<Vec<PathBuf>, String> {
    let mut files: Vec<PathBuf> = Vec::new();
    let mut first_error: Option<String> = None;
    for result in results {
        match result {
            Ok(path) => files.push(path),
            Err(error) => {
                if first_error.is_none() {
                    first_error = Some(error);
                }
            }
        }
    }
    if cancelled() {
        guard_cancel(&files, true)?;
    }
    if let Some(error) = first_error {
        return Err(error);
    }
    Ok(files)
}

/// Sibling temp path used for atomic writes: a file is fully encoded there and
/// only renamed onto the final path once complete, so a failed export (ENOSPC,
/// permission denied, cancel) never leaves a truncated file that looks valid.
pub(crate) fn temp_sibling(path: &Path) -> PathBuf {
    let mut name = path
        .file_name()
        .map(|value| value.to_os_string())
        .unwrap_or_default();
    name.push(format!(".part-{}", std::process::id()));
    path.with_file_name(name)
}

pub(crate) fn finalize_temp(tmp: &Path, final_path: &Path) -> Result<(), String> {
    std::fs::rename(tmp, final_path).map_err(|error| {
        let _ = std::fs::remove_file(tmp);
        format!(
            "Не удалось завершить запись {}: {error}",
            final_path.display()
        )
    })
}

pub(crate) fn exists_error(path: &Path) -> String {
    format!(
        "Файл уже существует: {}. Выберите пустую папку или удалите старые файлы экспорта.",
        path.display()
    )
}

#[derive(Debug)]
pub struct ExportResult {
    pub files: Vec<PathBuf>,
    pub zip_path: Option<PathBuf>,
    pub cuts: Vec<u32>,
}

pub fn find_cuts(image: &RgbImage, max_height: u32, min_height: u32) -> Vec<u32> {
    let height = image.height() as usize;
    if height <= max_height as usize {
        return vec![0, height as u32];
    }

    let mut row_std = vec![0f32; height];
    let mut row_mean = vec![0f32; height];
    let stride = image.width() as usize * 3;
    let raw = image.as_raw();
    for y in 0..height {
        let mut sum = 0f64;
        let mut sum_squares = 0f64;
        let mut count = 0f64;
        let row = &raw[y * stride..(y + 1) * stride];
        for chunk in row.as_chunks::<3>().0.iter().step_by(2) {
            let value = (0.299 * chunk[0] as f32
                + 0.587 * chunk[1] as f32
                + 0.114 * chunk[2] as f32) as f64;
            sum += value;
            sum_squares += value * value;
            count += 1.0;
        }
        if count <= 0.0 {
            continue;
        }
        let mean = sum / count;
        let variance = (sum_squares / count - mean * mean).max(0.0);
        row_std[y] = variance.sqrt() as f32;
        row_mean[y] = mean as f32;
    }

    let mut sorted = row_std.clone();
    sorted.sort_by(|left, right| left.partial_cmp(right).unwrap_or(std::cmp::Ordering::Equal));
    let median = sorted[height / 2];
    let threshold = (median * 0.2).max(2.0);

    let blank: Vec<bool> = row_std.iter().map(|value| *value <= threshold).collect();
    let mut runs: Vec<(usize, usize)> = Vec::new();
    let mut start: Option<usize> = None;
    for (index, value) in blank.iter().enumerate() {
        if *value && start.is_none() {
            start = Some(index);
        } else if !*value {
            if let Some(begin) = start.take() {
                if index - begin >= 8 {
                    runs.push((begin, index));
                }
            }
        }
    }
    if let Some(begin) = start {
        if height - begin >= 8 {
            runs.push((begin, height));
        }
    }

    let mut cuts: Vec<u32> = vec![0];
    let mut position = 0usize;
    let max_height = max_height as usize;
    let min_height = min_height as usize;

    while height - position > max_height {
        let limit = position + max_height;
        let low = position + max_height * 55 / 100;
        let mut best: Option<usize> = None;
        let mut best_score = f64::MIN;

        for (run_start, run_end) in &runs {
            if *run_end <= low {
                continue;
            }
            if *run_start >= limit {
                break;
            }
            let a = (*run_start).max(low);
            let b = (*run_end).min(limit);
            if b <= a {
                continue;
            }
            let cut = (a + b) / 2;
            if cut <= position + min_height {
                continue;
            }
            let length = (*run_end - *run_start) as f64;
            let brightness = row_mean[*run_start..*run_end]
                .iter()
                .map(|value| *value as f64)
                .sum::<f64>()
                / (*run_end - *run_start) as f64
                / 255.0;
            let score = (length.min(80.0) / 80.0) * 2.0 + brightness
                - (limit - cut) as f64 / max_height as f64 * 1.5;
            if score > best_score {
                best_score = score;
                best = Some(cut);
            }
        }

        let cut = best.unwrap_or(limit);
        cuts.push(cut as u32);
        position = cut;
    }
    cuts.push(height as u32);

    if cuts.len() > 2 && cuts[cuts.len() - 1] - cuts[cuts.len() - 2] < min_height as u32 {
        cuts.remove(cuts.len() - 2);
    }
    cuts
}

pub(crate) fn sanitize_archive_name(value: &str) -> String {
    let base = value.rsplit(['/', '\\']).next().unwrap_or("").trim();
    let cleaned: String = base
        .chars()
        .map(|character| {
            if character.is_alphanumeric() || matches!(character, '-' | '_' | ' ') {
                character
            } else {
                '_'
            }
        })
        .collect();
    let cleaned = cleaned.trim_matches(|character| matches!(character, ' ' | '_' | '.'));
    if cleaned.is_empty() {
        "chapter".to_string()
    } else {
        cleaned.to_string()
    }
}

pub fn export_chapter(
    image: &RgbImage,
    items: &[Value],
    out_dir: &Path,
    max_height: u32,
    quality: u8,
    make_zip: bool,
    archive_name: &str,
) -> Result<ExportResult, String> {
    std::fs::create_dir_all(out_dir)
        .map_err(|error| format!("Не удалось создать папку экспорта: {error}"))?;

    let cuts = find_cuts(image, max_height, 300);
    let slices: Vec<(usize, u32, u32)> = cuts
        .windows(2)
        .enumerate()
        .filter_map(|(index, pair)| {
            let (top, bottom) = (pair[0], pair[1]);
            (bottom > top).then_some((index, top, bottom - top))
        })
        .collect();
    let results: Vec<Result<PathBuf, String>> = slices
        .par_iter()
        .map_init(FontCache::new, |fonts, (index, top, height)| {
            if cancelled() {
                return Err("Экспорт отменён".into());
            }
            let mut slice = crate::util::rgba_region(image, 0, *top, image.width(), *height);
            render_items(&mut slice, items, *top as i32, fonts);
            let rgb = image::DynamicImage::ImageRgba8(slice).to_rgb8();
            let path = out_dir.join(format!("{:03}.jpg", index + 1));
            encode_image(
                &image::DynamicImage::ImageRgb8(rgb),
                &path,
                quality,
                EncodeFormat::Jpeg,
            )?;
            Ok(path)
        })
        .collect();
    let files = collect_parallel_files(results)?;

    let zip_path = if make_zip && !files.is_empty() {
        Some(make_archive(&files, out_dir, archive_name, "zip")?)
    } else {
        None
    };

    Ok(ExportResult {
        files,
        zip_path,
        cuts,
    })
}

#[derive(serde::Deserialize, Clone, Debug)]
#[serde(rename_all = "camelCase")]
pub struct ExportOptions {
    pub format: String,
    pub max_height: u32,
    pub quality: u8,
    pub scale: f32,
    pub zip: bool,
    pub archive_name: String,
    #[serde(default)]
    pub page_index: Option<usize>,
    #[serde(default)]
    pub mobile_width: Option<u32>,
    #[serde(default)]
    pub text_boost: Option<f32>,
    #[serde(default)]
    pub page_wise: bool,
    #[serde(default)]
    pub page_start: Option<usize>,
    #[serde(default)]
    pub page_end: Option<usize>,
}

/// Validates a half-open page range `[start, end)` and clamps it to the chapter.
pub fn page_range(
    len: usize,
    start: Option<usize>,
    end: Option<usize>,
) -> Result<(usize, usize), String> {
    let start = start.unwrap_or(0).min(len);
    let end = end.unwrap_or(len).min(len);
    if start >= end {
        return Err("Пустой диапазон страниц для экспорта".into());
    }
    Ok((start, end))
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub(crate) enum EncodeFormat {
    Png,
    Jpeg,
    Webp,
}

impl EncodeFormat {
    pub(crate) fn parse(format: &str) -> Self {
        match format.to_ascii_lowercase().as_str() {
            "png" => Self::Png,
            "webp" => Self::Webp,
            _ => Self::Jpeg,
        }
    }

    pub(crate) fn extension(self) -> &'static str {
        match self {
            Self::Png => "png",
            Self::Jpeg => "jpg",
            Self::Webp => "webp",
        }
    }
}

/// Write bytes through a sibling temp file so a crash never leaves a partial
/// page behind.
pub(crate) fn write_atomic(path: &Path, bytes: &[u8]) -> Result<(), String> {
    if path.exists() {
        return Err(exists_error(path));
    }
    let tmp = temp_sibling(path);
    let result = std::fs::write(&tmp, bytes)
        .map_err(|error| format!("Не удалось записать {}: {error}", tmp.display()));
    match result {
        Ok(()) => finalize_temp(&tmp, path),
        Err(error) => {
            let _ = std::fs::remove_file(&tmp);
            Err(error)
        }
    }
}

fn encode_image(
    image: &image::DynamicImage,
    path: &Path,
    quality: u8,
    format: EncodeFormat,
) -> Result<(), String> {
    if path.exists() {
        return Err(exists_error(path));
    }
    let tmp = temp_sibling(path);
    let result = (|| -> Result<(), String> {
        let file = std::fs::File::create(&tmp)
            .map_err(|error| format!("Не удалось создать {}: {error}", tmp.display()))?;
        match format {
            EncodeFormat::Png => {
                // Export is a batch operation; the adaptive default spends most
                // of its time searching filters. Fast + Up is lossless and
                // roughly three times quicker on page-sized images.
                image::codecs::png::PngEncoder::new_with_quality(
                    file,
                    image::codecs::png::CompressionType::Fast,
                    image::codecs::png::FilterType::Up,
                )
                .write_image(
                    image.as_bytes(),
                    image.width(),
                    image.height(),
                    image.color().into(),
                )
                .map_err(|error| format!("Не удалось сохранить {}: {error}", path.display()))?;
                Ok(())
            }
            EncodeFormat::Jpeg => {
                let mut encoder = image::codecs::jpeg::JpegEncoder::new_with_quality(
                    file,
                    quality.clamp(30, 100),
                );
                encoder
                    .encode_image(image)
                    .map_err(|error| format!("Не удалось закодировать JPEG: {error}"))
            }
            EncodeFormat::Webp => image::codecs::webp::WebPEncoder::new_lossless(file)
                .encode(
                    image.as_bytes(),
                    image.width(),
                    image.height(),
                    image.color().into(),
                )
                .map_err(|error| format!("Не удалось закодировать WebP: {error}")),
        }
    })();
    match result {
        Ok(()) => finalize_temp(&tmp, path),
        Err(error) => {
            let _ = std::fs::remove_file(&tmp);
            Err(error)
        }
    }
}

pub(crate) fn scaled(image: image::DynamicImage, scale: f32) -> image::DynamicImage {
    if !scale.is_finite() || scale <= 0.0 {
        return image;
    }
    // The scale comes over IPC; an extreme value would allocate an enormous
    // image and can OOM the process.
    let scale = scale.clamp(0.1, 4.0);
    if (scale - 1.0).abs() < 0.001 {
        return image;
    }
    let width = ((image.width() as f32 * scale).round() as u32).max(1);
    let height = ((image.height() as f32 * scale).round() as u32).max(1);
    image.resize_exact(width, height, image::imageops::FilterType::Lanczos3)
}

fn make_archive(
    files: &[PathBuf],
    out_dir: &Path,
    archive_name: &str,
    extension: &str,
) -> Result<PathBuf, String> {
    let name = sanitize_archive_name(archive_name);
    let path = out_dir.join(format!("{name}.{extension}"));
    if path.exists() {
        return Err(exists_error(&path));
    }
    let tmp = temp_sibling(&path);
    let result = (|| -> Result<(), String> {
        let file = std::fs::File::create(&tmp)
            .map_err(|error| format!("Не удалось создать {}: {error}", tmp.display()))?;
        let mut archive = zip::ZipWriter::new(file);
        // Pages are already JPEG/PNG; deflating them burns CPU for no gain.
        // Stored entries are the norm for CBZ and make large archives much
        // quicker to write.
        let options = zip::write::SimpleFileOptions::default()
            .compression_method(zip::CompressionMethod::Stored);
        for file_path in files {
            let file_name = file_path
                .file_name()
                .and_then(|value| value.to_str())
                .unwrap_or("page.jpg");
            archive
                .start_file(file_name, options)
                .map_err(|error| format!("Ошибка архива: {error}"))?;
            let bytes = std::fs::read(file_path).map_err(|error| {
                format!("Не удалось прочитать {}: {error}", file_path.display())
            })?;
            archive
                .write_all(&bytes)
                .map_err(|error| format!("Ошибка записи архива: {error}"))?;
        }
        archive
            .finish()
            .map_err(|error| format!("Не удалось завершить архив: {error}"))?;
        Ok(())
    })();
    match result {
        Ok(()) => {
            finalize_temp(&tmp, &path)?;
            Ok(path)
        }
        Err(error) => {
            let _ = std::fs::remove_file(&tmp);
            Err(error)
        }
    }
}

pub fn export_chapter_v2(
    image: &RgbImage,
    items: &[Value],
    out_dir: &Path,
    options: &ExportOptions,
    item_offset_y: i32,
) -> Result<ExportResult, String> {
    std::fs::create_dir_all(out_dir)
        .map_err(|error| format!("Не удалось создать папку экспорта: {error}"))?;
    let format = options.format.as_str();
    if format == "psd" {
        return export_psd_single(image, items, out_dir, options, item_offset_y);
    }
    if format == "pdf" {
        return crate::pdf::export_pdf_strip(image, items, out_dir, options, item_offset_y);
    }
    let encode = EncodeFormat::parse(format);
    let png = encode == EncodeFormat::Png;
    let quality = options.quality.clamp(30, 100);

    if format == "mobile" {
        return export_mobile(image, items, out_dir, options, item_offset_y);
    }

    if format == "jpg-long" || format == "long" {
        let mut full = crate::util::rgba_region(image, 0, 0, image.width(), image.height());
        let mut fonts = FontCache::new();
        render_items(&mut full, items, item_offset_y, &mut fonts);
        let dynamic = scaled(
            image::DynamicImage::ImageRgba8(full).to_rgb8().into(),
            options.scale,
        );
        let name = sanitize_archive_name(&options.archive_name);
        let path = out_dir.join(format!("{name}.jpg"));
        encode_image(&dynamic, &path, quality, EncodeFormat::Jpeg)?;
        return Ok(ExportResult {
            files: vec![path],
            zip_path: None,
            cuts: vec![0, image.height()],
        });
    }

    let cuts = find_cuts(image, options.max_height.max(300), 300);
    let extension = encode.extension();
    let slices: Vec<(usize, u32, u32)> = cuts
        .windows(2)
        .enumerate()
        .filter_map(|(index, pair)| {
            let (top, bottom) = (pair[0], pair[1]);
            (bottom > top).then_some((index, top, bottom - top))
        })
        .collect();
    let results: Vec<Result<PathBuf, String>> = slices
        .par_iter()
        .map_init(FontCache::new, |fonts, (index, top, height)| {
            if cancelled() {
                return Err("Экспорт отменён".into());
            }
            let mut slice = crate::util::rgba_region(image, 0, *top, image.width(), *height);
            render_items(&mut slice, items, item_offset_y + *top as i32, fonts);
            let dynamic = scaled(
                image::DynamicImage::ImageRgba8(slice).to_rgb8().into(),
                options.scale,
            );
            let path = out_dir.join(format!("{:03}.{extension}", index + 1));
            encode_image(&dynamic, &path, quality, encode)?;
            Ok(path)
        })
        .collect();
    let files = collect_parallel_files(results)?;

    // The chosen format decides packaging; `zip` only adds an archive for the
    // plain JPEG/folder formats where it used to be an optional extra.
    let mut zip_path = None;
    if !files.is_empty() && !png {
        if format == "zip" || (format != "cbz" && options.zip) {
            zip_path = Some(make_archive(&files, out_dir, &options.archive_name, "zip")?);
        }
        if format == "cbz" {
            zip_path = Some(make_archive(&files, out_dir, &options.archive_name, "cbz")?);
        }
    }

    Ok(ExportResult {
        files,
        zip_path,
        cuts,
    })
}

fn scale_item_for_mobile(
    item: &Value,
    ratio: f32,
    boost: f32,
    top: u32,
    bottom: u32,
    y_shift: i32,
) -> Option<Value> {
    let kind = item.get("kind").and_then(|value| value.as_str())?;
    if item.get("visible").and_then(|value| value.as_bool()) == Some(false) {
        return None;
    }
    let x = item
        .get("x")
        .and_then(|value| value.as_f64())
        .unwrap_or(0.0) as f32;
    let y = item
        .get("y")
        .and_then(|value| value.as_f64())
        .unwrap_or(0.0) as f32
        - y_shift as f32;
    let w = item
        .get("w")
        .and_then(|value| value.as_f64())
        .unwrap_or(0.0) as f32;
    let h = item
        .get("h")
        .and_then(|value| value.as_f64())
        .unwrap_or(0.0) as f32;
    if y + h < top as f32 || y > bottom as f32 {
        return None;
    }
    let mut scaled = item.clone();
    let object = scaled.as_object_mut()?;
    object.insert("x".into(), serde_json::json!((x * ratio) as f64));
    object.insert(
        "y".into(),
        serde_json::json!(((y - top as f32) * ratio) as f64),
    );
    object.insert("w".into(), serde_json::json!((w * ratio) as f64));
    object.insert("h".into(), serde_json::json!((h * ratio) as f64));
    if kind == "text" {
        let font = item
            .get("fontSize")
            .and_then(|value| value.as_f64())
            .unwrap_or(24.0) as f32;
        object.insert(
            "fontSize".into(),
            serde_json::json!((font * ratio * boost) as f64),
        );
    }
    Some(scaled)
}

fn export_mobile(
    image: &RgbImage,
    items: &[Value],
    out_dir: &Path,
    options: &ExportOptions,
    item_offset_y: i32,
) -> Result<ExportResult, String> {
    std::fs::create_dir_all(out_dir)
        .map_err(|error| format!("Не удалось создать папку экспорта: {error}"))?;
    let target_width = options
        .mobile_width
        .unwrap_or(720)
        .clamp(320, image.width().max(320));
    let ratio = target_width as f32 / image.width().max(1) as f32;
    let boost = options.text_boost.unwrap_or(1.2).clamp(1.0, 2.5);
    let quality = options.quality.clamp(30, 100);
    // Phone screens read long strips best when every slice stays shorter than the
    // viewport, so the cut height is capped by the mobile max height.
    let max_height = options.max_height.max(600);
    let cuts = find_cuts(image, max_height, 300);
    let slices: Vec<(usize, u32, u32)> = cuts
        .windows(2)
        .enumerate()
        .filter_map(|(index, pair)| {
            let (top, bottom) = (pair[0], pair[1]);
            (bottom > top).then_some((index, top, bottom - top))
        })
        .collect();
    let results: Vec<Result<PathBuf, String>> = slices
        .par_iter()
        .map_init(FontCache::new, |fonts, (index, top, height)| {
            if cancelled() {
                return Err("Экспорт отменён".into());
            }
            let top = *top;
            let height = *height;
            let slice = image::imageops::crop_imm(image, 0, top, image.width(), height).to_image();
            let scaled_slice = image::DynamicImage::ImageRgb8(slice).resize_exact(
                target_width,
                ((height as f32 * ratio).round() as u32).max(1),
                image::imageops::FilterType::Lanczos3,
            );
            let mut canvas = scaled_slice.to_rgba8();
            let adjusted: Vec<Value> = items
                .iter()
                .filter_map(|item| {
                    scale_item_for_mobile(item, ratio, boost, top, top + height, item_offset_y)
                })
                .collect();
            render_items(&mut canvas, &adjusted, 0, fonts);
            let path = out_dir.join(format!("{:03}.jpg", index + 1));
            encode_image(
                &image::DynamicImage::ImageRgba8(canvas).to_rgb8().into(),
                &path,
                quality,
                EncodeFormat::Jpeg,
            )?;
            Ok(path)
        })
        .collect();
    let files = collect_parallel_files(results)?;

    let zip_path = if !files.is_empty() {
        Some(make_archive(&files, out_dir, &options.archive_name, "zip")?)
    } else {
        None
    };

    Ok(ExportResult {
        files,
        zip_path,
        cuts,
    })
}

/// Exports one file per source page instead of smart strip cuts. This keeps the
/// chapter's page numbering intact, which upload targets expect.
fn psd_item_name(item: &Value, index: usize) -> String {
    if let Some(name) = item.get("name").and_then(|value| value.as_str()) {
        let ascii: String = name
            .chars()
            .filter(|character| character.is_ascii_graphic() || *character == ' ')
            .take(40)
            .collect();
        if !ascii.trim().is_empty() {
            return ascii.trim().to_string();
        }
    }
    let kind = value_str(item, "kind", "item");
    if kind == "text" {
        let text = value_str(item, "text", "");
        let ascii: String = text
            .chars()
            .filter(|character| character.is_ascii_graphic() || *character == ' ')
            .take(30)
            .collect();
        if !ascii.trim().is_empty() {
            return format!("Text {} {}", index + 1, ascii.trim());
        }
        return format!("Text {}", index + 1);
    }
    format!("Shape {}", index + 1)
}

fn write_psd_page(
    background: RgbaImage,
    items: &[Value],
    offset_y: i32,
    out_dir: &Path,
    file_name: &str,
    fonts: &mut FontCache,
) -> Result<PathBuf, String> {
    let width = background.width();
    let height = background.height();
    let mut composite = background.clone();
    render_items(&mut composite, items, offset_y, fonts);

    let mut layers = vec![PsdLayer::new("Background", background, 0, 0)];
    for (index, item) in items.iter().enumerate() {
        let Some(rendered) = render_item_layer(item, offset_y, fonts) else {
            continue;
        };
        let source_width = rendered.image.width() as i32;
        let source_height = rendered.image.height() as i32;
        let x0 = rendered.dx.max(0);
        let y0 = rendered.dy.max(0);
        let x1 = (rendered.dx + source_width).min(width as i32);
        let y1 = (rendered.dy + source_height).min(height as i32);
        if x1 <= x0 || y1 <= y0 {
            continue;
        }
        let image = image::imageops::crop_imm(
            &rendered.image,
            (x0 - rendered.dx) as u32,
            (y0 - rendered.dy) as u32,
            (x1 - x0) as u32,
            (y1 - y0) as u32,
        )
        .to_image();
        layers.push(PsdLayer::new(psd_item_name(item, index), image, x0, y0));
    }

    let path = out_dir.join(format!("{file_name}.psd"));
    write_psd(&path, width, height, &layers, &composite)?;
    Ok(path)
}

pub fn export_psd_pages(
    image: &RgbImage,
    items: &[Value],
    out_dir: &Path,
    options: &ExportOptions,
    pages: &[(u32, u32, u32)],
) -> Result<ExportResult, String> {
    std::fs::create_dir_all(out_dir)
        .map_err(|error| format!("Не удалось создать папку экспорта: {error}"))?;
    let prepared: Vec<(usize, u32, u32, u32)> = pages
        .iter()
        .enumerate()
        .map(|(index, (y, height, width))| {
            let top = (*y).min(image.height().saturating_sub(1));
            let height = (*height).min(image.height().saturating_sub(top)).max(1);
            let page_width = (*width).min(image.width()).max(1);
            (index, top, height, page_width)
        })
        .collect();
    let mut cuts: Vec<u32> = vec![0];
    for (_, top, height, _) in &prepared {
        cuts.push(top + height);
    }
    let results: Vec<Result<PathBuf, String>> = prepared
        .par_iter()
        .map_init(FontCache::new, |fonts, (index, top, height, page_width)| {
            if cancelled() {
                return Err("Экспорт отменён".into());
            }
            let crop = image::imageops::crop_imm(image, 0, *top, *page_width, *height).to_image();
            write_psd_page(
                rgba_from_rgb(&crop),
                items,
                *top as i32,
                out_dir,
                &format!("{:03}", options.page_start.unwrap_or(0) + index + 1),
                fonts,
            )
        })
        .collect();
    let files = collect_parallel_files(results)?;

    Ok(ExportResult {
        files,
        zip_path: None,
        cuts,
    })
}

pub fn export_psd_single(
    image: &RgbImage,
    items: &[Value],
    out_dir: &Path,
    options: &ExportOptions,
    offset_y: i32,
) -> Result<ExportResult, String> {
    std::fs::create_dir_all(out_dir)
        .map_err(|error| format!("Не удалось создать папку экспорта: {error}"))?;
    let mut fonts = FontCache::new();
    let name = sanitize_archive_name(&options.archive_name);
    let path = write_psd_page(
        rgba_from_rgb(image),
        items,
        offset_y,
        out_dir,
        &name,
        &mut fonts,
    )?;
    Ok(ExportResult {
        files: vec![path],
        zip_path: None,
        cuts: vec![0, image.height()],
    })
}

pub fn export_pages(
    image: &RgbImage,
    items: &[Value],
    out_dir: &Path,
    options: &ExportOptions,
    pages: &[(u32, u32, u32)],
) -> Result<ExportResult, String> {
    if options.format == "psd" {
        return export_psd_pages(image, items, out_dir, options, pages);
    }
    if options.format == "pdf" {
        return crate::pdf::export_pdf_pages(image, items, out_dir, options, pages);
    }
    std::fs::create_dir_all(out_dir)
        .map_err(|error| format!("Не удалось создать папку экспорта: {error}"))?;
    let encode = EncodeFormat::parse(&options.format);
    let png = encode == EncodeFormat::Png;
    let extension = encode.extension();
    let quality = options.quality.clamp(30, 100);
    let mobile = options.format == "mobile";
    let target_width = options
        .mobile_width
        .unwrap_or(720)
        .clamp(320, image.width().max(320));
    let boost = options.text_boost.unwrap_or(1.2).clamp(1.0, 2.5);
    let prepared: Vec<(usize, u32, u32, u32)> = pages
        .iter()
        .enumerate()
        .map(|(index, (y, height, width))| {
            let top = (*y).min(image.height().saturating_sub(1));
            let height = (*height).min(image.height().saturating_sub(top)).max(1);
            let page_width = (*width).min(image.width()).max(1);
            (index, top, height, page_width)
        })
        .collect();
    let mut cuts: Vec<u32> = vec![0];
    for (_, top, height, _) in &prepared {
        cuts.push(top + height);
    }

    // Pages are independent files; render and encode them in parallel. Each
    // rayon worker keeps its own FontCache via `map_init`, so font loading is
    // per thread instead of per page.
    let results: Vec<Result<PathBuf, String>> = prepared
        .par_iter()
        .map_init(FontCache::new, |fonts, (index, top, height, page_width)| {
            if cancelled() {
                return Err("Экспорт отменён".into());
            }
            let top = *top;
            let height = *height;
            let page_width = *page_width;
            let ratio = target_width as f32 / page_width as f32;
            if mobile {
                let crop = image::imageops::crop_imm(image, 0, top, page_width, height).to_image();
                let scaled_image = image::DynamicImage::ImageRgb8(crop).resize_exact(
                    target_width,
                    ((height as f32 * ratio).round() as u32).max(1),
                    image::imageops::FilterType::Lanczos3,
                );
                let mut canvas = scaled_image.to_rgba8();
                let adjusted: Vec<Value> = items
                    .iter()
                    .filter_map(|item| {
                        scale_item_for_mobile(item, ratio, boost, top, top + height, 0)
                    })
                    .collect();
                render_items(&mut canvas, &adjusted, 0, fonts);
                let path = out_dir.join(format!(
                    "{:03}.{extension}",
                    options.page_start.unwrap_or(0) + index + 1
                ));
                encode_image(
                    &image::DynamicImage::ImageRgba8(canvas).to_rgb8().into(),
                    &path,
                    quality,
                    encode,
                )?;
                Ok(path)
            } else {
                let mut canvas = crate::util::rgba_region(image, 0, top, page_width, height);
                render_items(&mut canvas, items, top as i32, fonts);
                let dynamic = scaled(
                    image::DynamicImage::ImageRgba8(canvas).to_rgb8().into(),
                    options.scale,
                );
                let path = out_dir.join(format!(
                    "{:03}.{extension}",
                    options.page_start.unwrap_or(0) + index + 1
                ));
                encode_image(&dynamic, &path, quality, encode)?;
                Ok(path)
            }
        })
        .collect();
    let files = collect_parallel_files(results)?;

    let mut zip_path = None;
    if !files.is_empty() && !png {
        if options.format == "cbz" {
            zip_path = Some(make_archive(&files, out_dir, &options.archive_name, "cbz")?);
        } else if options.format == "zip" || options.zip {
            zip_path = Some(make_archive(&files, out_dir, &options.archive_name, "zip")?);
        }
    }

    Ok(ExportResult {
        files,
        zip_path,
        cuts,
    })
}

#[cfg(test)]
mod psd_export_tests {
    use super::*;
    use image::Rgb;

    fn options() -> ExportOptions {
        ExportOptions {
            format: "psd".into(),
            max_height: 4000,
            quality: 90,
            scale: 1.0,
            zip: false,
            archive_name: "chapter".into(),
            page_index: None,
            mobile_width: None,
            text_boost: None,
            page_wise: true,
            page_start: None,
            page_end: None,
        }
    }

    #[test]
    fn exports_one_layered_psd_per_page() {
        let dir = std::env::temp_dir().join(format!("zps-psd-pages-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let image = RgbImage::from_pixel(24, 40, Rgb([12, 34, 56]));
        let items = vec![
            serde_json::json!({
                "kind": "text",
                "x": 2,
                "y": 4,
                "w": 12,
                "h": 8,
                "text": "Hi",
                "fontFamily": "DejaVu Sans",
                "fontSize": 10,
                "color": "#000000",
                "lineSpacing": 1.2,
                "align": "center",
                "visible": true,
                "layer": "text"
            }),
            serde_json::json!({
                "kind": "rect",
                "x": 1,
                "y": 2,
                "w": 5,
                "h": 5,
                "fill": "#ff0000",
                "stroke": "#000000",
                "strokeWidth": 1,
                "radius": 0,
                "opacity": 1.0,
                "visible": true,
                "layer": "shapes"
            }),
        ];
        let result = export_psd_pages(
            &image,
            &items,
            &dir,
            &options(),
            &[(0, 20, 24), (20, 20, 24)],
        )
        .expect("psd pages exported");
        assert_eq!(result.files.len(), 2);
        for path in &result.files {
            let bytes = std::fs::read(path).expect("read psd");
            assert_eq!(&bytes[0..4], b"8BPS");
            assert!(bytes.len() > 100);
            // Background + one raster layer per text/shape object.
            assert_eq!(i16::from_be_bytes([bytes[42], bytes[43]]), 3);
            assert!(bytes.windows(9).any(|window| window == b"Text 1 Hi"));
            assert!(bytes.windows(7).any(|window| window == b"Shape 2"));
        }
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn validates_page_ranges() {
        assert_eq!(page_range(10, None, None).unwrap(), (0, 10));
        assert_eq!(page_range(10, Some(3), Some(7)).unwrap(), (3, 7));
        assert_eq!(page_range(10, Some(8), Some(99)).unwrap(), (8, 10));
        assert!(page_range(10, Some(5), Some(5)).is_err());
        assert!(page_range(0, None, None).is_err());
    }

    #[test]
    fn names_range_files_by_original_page_numbers() {
        let dir = std::env::temp_dir().join(format!("zps-psd-range-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let image = RgbImage::from_pixel(12, 20, Rgb([9, 8, 7]));
        let mut opts = options();
        opts.page_start = Some(4);
        opts.page_end = Some(6);
        let result = export_psd_pages(&image, &[], &dir, &opts, &[(0, 10, 12), (10, 10, 12)])
            .expect("range psd");
        let names: Vec<String> = result
            .files
            .iter()
            .map(|path| path.file_name().unwrap().to_string_lossy().to_string())
            .collect();
        assert_eq!(names, vec!["005.psd", "006.psd"]);
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn exports_single_page_psd() {
        let dir = std::env::temp_dir().join(format!("zps-psd-single-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let image = RgbImage::from_pixel(16, 16, Rgb([1, 2, 3]));
        let result = export_psd_single(&image, &[], &dir, &options(), 0).expect("single psd");
        assert_eq!(result.files.len(), 1);
        let bytes = std::fs::read(&result.files[0]).expect("read psd");
        assert_eq!(&bytes[0..4], b"8BPS");
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn encode_image_is_atomic_and_leaves_no_temp_files() {
        let dir = std::env::temp_dir().join(format!("zps-atomic-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let image = image::DynamicImage::ImageRgb8(RgbImage::from_pixel(8, 8, Rgb([9, 8, 7])));
        let path = dir.join("page.jpg");
        encode_image(&image, &path, 85, EncodeFormat::Jpeg).expect("encode");
        assert!(path.exists());
        let bytes = std::fs::read(&path).unwrap();
        assert_eq!(&bytes[0..2], &[0xFF, 0xD8], "valid JPEG magic");
        // No leftover temp files that look like a second output.
        let leftovers = std::fs::read_dir(&dir)
            .unwrap()
            .filter_map(Result::ok)
            .filter(|entry| entry.file_name().to_string_lossy().contains(".part-"))
            .count();
        assert_eq!(leftovers, 0);
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn webp_export_is_lossless_and_round_trips() {
        let dir = std::env::temp_dir().join(format!("zps-webp-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let mut image = RgbImage::new(32, 48);
        for (x, y, pixel) in image.enumerate_pixels_mut() {
            *pixel = Rgb([(x * 7) as u8, (y * 5) as u8, ((x + y) * 3) as u8]);
        }
        let dynamic = image::DynamicImage::ImageRgb8(image.clone());
        let path = dir.join("page.webp");
        encode_image(&dynamic, &path, 90, EncodeFormat::Webp).expect("encode");
        let bytes = std::fs::read(&path).unwrap();
        assert_eq!(&bytes[0..4], b"RIFF");
        assert_eq!(&bytes[8..12], b"WEBP");
        let decoded = image::open(&path).unwrap().to_rgb8();
        assert_eq!(decoded.dimensions(), image.dimensions());
        assert!(decoded.pixels().eq(image.pixels()), "lossless roundtrip");
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn encode_image_refuses_to_overwrite_existing_file() {
        let dir = std::env::temp_dir().join(format!("zps-noclobber-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("page.jpg");
        std::fs::write(&path, b"ORIGINAL").unwrap();
        let image = image::DynamicImage::ImageRgb8(RgbImage::from_pixel(8, 8, Rgb([1, 1, 1])));
        let error = encode_image(&image, &path, 85, EncodeFormat::Jpeg).expect_err("must refuse");
        assert!(error.contains("уже существует"));
        assert_eq!(std::fs::read(&path).unwrap(), b"ORIGINAL");
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn cancel_guard_removes_partial_output_only_when_cancelled() {
        let dir = std::env::temp_dir().join(format!("zps-cancel-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let file = dir.join("001.jpg");
        std::fs::write(&file, b"partial").unwrap();
        // Not cancelled: file is kept.
        assert!(guard_cancel(std::slice::from_ref(&file), false).is_ok());
        assert!(file.exists());
        // Cancelled: file is removed and an error is returned.
        let error = guard_cancel(std::slice::from_ref(&file), true).expect_err("cancelled");
        assert!(error.contains("отменён"));
        assert!(!file.exists());
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn cbz_archive_uses_stored_entries_and_round_trips() {
        use std::io::Read;
        let dir = std::env::temp_dir().join(format!("zps-cbz-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let first = dir.join("001.jpg");
        let second = dir.join("002.jpg");
        std::fs::write(&first, b"first page").unwrap();
        std::fs::write(&second, b"second page").unwrap();
        let archive = make_archive(&[first.clone(), second.clone()], &dir, "chapter", "cbz")
            .expect("archive");
        let mut zip = zip::ZipArchive::new(std::fs::File::open(&archive).unwrap()).unwrap();
        assert_eq!(zip.len(), 2);
        for (name, expected) in [
            ("001.jpg", b"first page" as &[u8]),
            ("002.jpg", b"second page" as &[u8]),
        ] {
            let mut entry = zip.by_name(name).unwrap();
            assert_eq!(entry.compression(), zip::CompressionMethod::Stored);
            let mut bytes = Vec::new();
            entry.read_to_end(&mut bytes).unwrap();
            assert_eq!(bytes, expected);
        }
        drop(zip);
        let _ = std::fs::remove_dir_all(&dir);
    }
}
