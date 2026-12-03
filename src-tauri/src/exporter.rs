use crate::render::{render_items, FontCache};
use crate::util::luma;
use image::{RgbImage, Rgba, RgbaImage};
use serde_json::Value;
use std::fs::File;
use std::io::Write;
use std::path::{Path, PathBuf};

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
    for y in 0..height {
        let mut sum = 0f64;
        let mut sum_squares = 0f64;
        let mut count = 0f64;
        for x in (0..image.width()).step_by(2) {
            let value = luma(image.get_pixel(x, y as u32)) as f64;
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

fn sanitize_archive_name(value: &str) -> String {
    let base = value
        .rsplit(|character| character == '/' || character == '\\')
        .next()
        .unwrap_or("")
        .trim();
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
    let mut fonts = FontCache::new();
    let mut files: Vec<PathBuf> = Vec::new();

    for (index, pair) in cuts.windows(2).enumerate() {
        let (top, bottom) = (pair[0], pair[1]);
        let slice_height = bottom - top;
        if slice_height == 0 {
            continue;
        }
        let mut slice = RgbaImage::new(image.width(), slice_height);
        for y in 0..slice_height {
            for x in 0..image.width() {
                let pixel = image.get_pixel(x, top + y);
                slice.put_pixel(x, y, Rgba([pixel[0], pixel[1], pixel[2], 255]));
            }
        }

        render_items(&mut slice, items, top as i32, &mut fonts);

        let rgb = image::DynamicImage::ImageRgba8(slice).to_rgb8();
        let path = out_dir.join(format!("{:03}.jpg", index + 1));
        let file = File::create(&path)
            .map_err(|error| format!("Не удалось создать {}: {error}", path.display()))?;
        let mut encoder = image::codecs::jpeg::JpegEncoder::new_with_quality(file, quality);
        encoder
            .encode_image(&rgb)
            .map_err(|error| format!("Не удалось закодировать JPEG: {error}"))?;
        files.push(path);
    }

    let zip_path = if make_zip && !files.is_empty() {
        let name = sanitize_archive_name(archive_name);
        let path = out_dir.join(format!("{name}.zip"));
        let file =
            File::create(&path).map_err(|error| format!("Не удалось создать архив: {error}"))?;
        let mut archive = zip::ZipWriter::new(file);
        let options = zip::write::SimpleFileOptions::default()
            .compression_method(zip::CompressionMethod::Deflated);
        for file_path in &files {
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
        Some(path)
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
}

fn encode_image(
    image: &image::DynamicImage,
    path: &Path,
    quality: u8,
    png: bool,
) -> Result<(), String> {
    if png {
        image
            .save_with_format(path, image::ImageFormat::Png)
            .map_err(|error| format!("Не удалось сохранить {}: {error}", path.display()))
    } else {
        let file = File::create(path)
            .map_err(|error| format!("Не удалось создать {}: {error}", path.display()))?;
        let mut encoder =
            image::codecs::jpeg::JpegEncoder::new_with_quality(file, quality.clamp(30, 100));
        encoder
            .encode_image(image)
            .map_err(|error| format!("Не удалось закодировать JPEG: {error}"))
    }
}

fn scaled(image: image::DynamicImage, scale: f32) -> image::DynamicImage {
    if (scale - 1.0).abs() < 0.001 || scale <= 0.0 {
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
    let file = File::create(&path).map_err(|error| format!("Не удалось создать архив: {error}"))?;
    let mut archive = zip::ZipWriter::new(file);
    let options = zip::write::SimpleFileOptions::default()
        .compression_method(zip::CompressionMethod::Deflated);
    for file_path in files {
        let file_name = file_path
            .file_name()
            .and_then(|value| value.to_str())
            .unwrap_or("page.jpg");
        archive
            .start_file(file_name, options)
            .map_err(|error| format!("Ошибка архива: {error}"))?;
        let bytes = std::fs::read(file_path)
            .map_err(|error| format!("Не удалось прочитать {}: {error}", file_path.display()))?;
        archive
            .write_all(&bytes)
            .map_err(|error| format!("Ошибка записи архива: {error}"))?;
    }
    archive
        .finish()
        .map_err(|error| format!("Не удалось завершить архив: {error}"))?;
    Ok(path)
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
    let png = format == "png";
    let quality = options.quality.clamp(30, 100);

    if format == "jpg-long" || format == "long" {
        let mut full = RgbaImage::new(image.width(), image.height());
        for (x, y, pixel) in image.enumerate_pixels() {
            full.put_pixel(x, y, Rgba([pixel[0], pixel[1], pixel[2], 255]));
        }
        let mut fonts = FontCache::new();
        render_items(&mut full, items, item_offset_y, &mut fonts);
        let dynamic = scaled(
            image::DynamicImage::ImageRgba8(full).to_rgb8().into(),
            options.scale,
        );
        let name = sanitize_archive_name(&options.archive_name);
        let path = out_dir.join(format!("{name}.jpg"));
        encode_image(&dynamic, &path, quality, false)?;
        return Ok(ExportResult {
            files: vec![path],
            zip_path: None,
            cuts: vec![0, image.height()],
        });
    }

    let cuts = find_cuts(image, options.max_height.max(300), 300);
    let mut fonts = FontCache::new();
    let mut files: Vec<PathBuf> = Vec::new();
    let extension = if png { "png" } else { "jpg" };

    for (index, pair) in cuts.windows(2).enumerate() {
        let (top, bottom) = (pair[0], pair[1]);
        let slice_height = bottom - top;
        if slice_height == 0 {
            continue;
        }
        let mut slice = RgbaImage::new(image.width(), slice_height);
        for y in 0..slice_height {
            for x in 0..image.width() {
                let pixel = image.get_pixel(x, top + y);
                slice.put_pixel(x, y, Rgba([pixel[0], pixel[1], pixel[2], 255]));
            }
        }
        render_items(&mut slice, items, item_offset_y + top as i32, &mut fonts);
        let dynamic = scaled(
            image::DynamicImage::ImageRgba8(slice).to_rgb8().into(),
            options.scale,
        );
        let path = out_dir.join(format!("{:03}.{extension}", index + 1));
        encode_image(&dynamic, &path, quality, png)?;
        files.push(path);
    }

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
