use crate::util::natural_cmp;
use image::{imageops::FilterType, ImageFormat, RgbImage};
use rayon::prelude::*;
use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::io::Read;
use std::path::{Path, PathBuf};
use walkdir::WalkDir;

const EXTENSIONS: &[&str] = &[
    "png", "jpg", "jpeg", "webp", "bmp", "gif", "tif", "tiff", "avif",
];
const MAX_PIXELS: u64 = 600_000_000;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PageInfo {
    pub index: usize,
    pub name: String,
    pub path: String,
    pub width: u32,
    pub height: u32,
    pub y: u32,
    pub format: String,
    pub extension_mismatch: bool,
}

#[derive(Debug)]
pub struct StitchResult {
    pub image: RgbImage,
    pub pages: usize,
    pub page_infos: Vec<PageInfo>,
    pub target_width: u32,
    pub errors: Vec<String>,
    pub warnings: Vec<String>,
}

struct LoadedPage {
    image: RgbImage,
    format: String,
    mismatch: bool,
    warning: Option<String>,
}

pub fn sniff_format(path: &Path) -> Option<ImageFormat> {
    let mut file = std::fs::File::open(path).ok()?;
    let mut header = [0u8; 32];
    let read = file.read(&mut header).ok()?;
    let bytes = &header[..read];
    if bytes.starts_with(&[0xFF, 0xD8, 0xFF]) {
        Some(ImageFormat::Jpeg)
    } else if bytes.starts_with(&[0x89, 0x50, 0x4E, 0x47, 0x0D, 0x0A, 0x1A, 0x0A]) {
        Some(ImageFormat::Png)
    } else if bytes.len() >= 12 && &bytes[0..4] == b"RIFF" && &bytes[8..12] == b"WEBP" {
        Some(ImageFormat::WebP)
    } else if bytes.starts_with(b"GIF87a") || bytes.starts_with(b"GIF89a") {
        Some(ImageFormat::Gif)
    } else if bytes.starts_with(b"BM") {
        Some(ImageFormat::Bmp)
    } else if bytes.starts_with(b"II*\0") || bytes.starts_with(b"MM\0*") {
        Some(ImageFormat::Tiff)
    } else if bytes.len() >= 12
        && &bytes[4..8] == b"ftyp"
        && (&bytes[8..12] == b"avif" || &bytes[8..12] == b"avis")
    {
        Some(ImageFormat::Avif)
    } else {
        None
    }
}

fn expected_extensions(format: ImageFormat) -> &'static [&'static str] {
    match format {
        ImageFormat::Jpeg => &["jpg", "jpeg"],
        ImageFormat::Png => &["png"],
        ImageFormat::WebP => &["webp"],
        ImageFormat::Gif => &["gif"],
        ImageFormat::Bmp => &["bmp"],
        ImageFormat::Tiff => &["tif", "tiff"],
        ImageFormat::Avif => &["avif"],
        _ => &[],
    }
}

fn relative_key(folder: &Path, path: &Path) -> String {
    path.strip_prefix(folder)
        .unwrap_or(path)
        .to_string_lossy()
        .to_lowercase()
}

fn consider(path: &Path, files: &mut Vec<PathBuf>) {
    let name = path
        .file_name()
        .and_then(|value| value.to_str())
        .unwrap_or("");
    if name.is_empty() || name.starts_with('.') || name.eq_ignore_ascii_case("Thumbs.db") {
        return;
    }
    let known = path
        .extension()
        .and_then(|value| value.to_str())
        .map(|extension| EXTENSIONS.contains(&extension.to_lowercase().as_str()))
        .unwrap_or(false);
    // Unknown extensions are still considered when the file signature is an image.
    if known || sniff_format(path).is_some() {
        files.push(path.to_path_buf());
    }
}

pub fn collect_images(folder: &Path, recursive: bool) -> Result<Vec<PathBuf>, String> {
    if !folder.is_dir() {
        return Err(format!("Папка не найдена: {}", folder.display()));
    }
    let mut files = Vec::new();
    if recursive {
        for entry in WalkDir::new(folder)
            .follow_links(false)
            .into_iter()
            .filter_map(|entry| entry.ok())
        {
            if entry.file_type().is_file() {
                consider(entry.path(), &mut files);
            }
        }
    } else {
        for entry in std::fs::read_dir(folder)
            .map_err(|error| format!("Не удалось прочитать папку: {error}"))?
        {
            let path = entry
                .map_err(|error| format!("Не удалось прочитать элемент папки: {error}"))?
                .path();
            if path.is_file() {
                consider(&path, &mut files);
            }
        }
    }
    // Compute the natural-sort key once per file instead of twice per
    // comparison; the old comparator lower-cased every path on every swap.
    let mut keyed: Vec<(String, PathBuf)> = files
        .into_iter()
        .map(|path| (relative_key(folder, &path), path))
        .collect();
    keyed.sort_by(|left, right| natural_cmp(&left.0, &right.0));
    let mut files: Vec<PathBuf> = keyed.into_iter().map(|(_, path)| path).collect();
    files.dedup();
    Ok(files)
}

fn load_page(path: &Path) -> Result<LoadedPage, String> {
    if let Ok(probe) = image::ImageReader::open(path)
        .and_then(|reader| reader.with_guessed_format().map_err(std::io::Error::other))
    {
        if let Ok((probe_width, probe_height)) = probe.into_dimensions() {
            if probe_width as u64 * probe_height as u64 > MAX_PIXELS {
                return Err(format!(
                    "страница слишком большая: {probe_width}x{probe_height} px"
                ));
            }
        }
    }
    let reader = image::ImageReader::open(path)
        .map_err(|error| format!("не удалось открыть файл: {error}"))?;
    let mut reader = reader
        .with_guessed_format()
        .map_err(|error| format!("не удалось определить формат: {error}"))?;
    reader.limits(crate::util::decode_limits());
    let guessed = reader.format();
    let decoded = reader.decode().map_err(|error| {
        let hint = match sniff_format(path) {
            Some(format) => format!("; сигнатура файла похожа на {format:?}"),
            None => "; сигнатура не похожа на изображение (возможно, HTML-ответ или неполный файл)"
                .to_string(),
        };
        format!("ошибка декодирования: {error}{hint}")
    })?;
    let format = guessed
        .map(|value| format!("{value:?}"))
        .unwrap_or_else(|| "unknown".to_string());
    let extension = path
        .extension()
        .and_then(|value| value.to_str())
        .unwrap_or("")
        .to_lowercase();
    let mismatch = guessed
        .map(|value| !expected_extensions(value).contains(&extension.as_str()))
        .unwrap_or(false);
    let warning = if mismatch {
        Some(format!(
            "реальный формат {format}, расширение .{extension} не совпадает"
        ))
    } else {
        None
    };
    Ok(LoadedPage {
        image: decoded.to_rgb8(),
        format,
        mismatch,
        warning,
    })
}

fn collect_psd_files(folder: &Path, recursive: bool) -> Vec<String> {
    let depth = if recursive { usize::MAX } else { 1 };
    WalkDir::new(folder)
        .max_depth(depth)
        .follow_links(false)
        .into_iter()
        .filter_map(|entry| entry.ok())
        .filter(|entry| entry.file_type().is_file())
        .filter(|entry| {
            entry
                .path()
                .extension()
                .and_then(|value| value.to_str())
                .map(|extension| extension.eq_ignore_ascii_case("psd"))
                .unwrap_or(false)
        })
        .map(|entry| relative_key(folder, entry.path()))
        .collect()
}

pub fn stitch_folder(folder: &Path, recursive: bool) -> Result<StitchResult, String> {
    let files = collect_images(folder, recursive)?;
    let psd_files = collect_psd_files(folder, recursive);
    if files.is_empty() {
        let psd_hint = if psd_files.is_empty() {
            String::new()
        } else {
            format!(
                " Найдены PSD-файлы ({}), но импорт PSD не поддерживается — только экспорт. Конвертируйте их в PNG/JPEG.",
                psd_files.join(", ")
            )
        };
        return Err(format!(
            "В выбранной папке нет изображений. Поддерживаются JPG, PNG, WEBP, GIF, BMP, TIFF, AVIF.{psd_hint}"
        ));
    }

    let loaded: Vec<(PathBuf, Result<LoadedPage, String>)> = files
        .into_par_iter()
        .map(|path| {
            let result = load_page(&path);
            (path, result)
        })
        .collect();

    let mut errors = Vec::new();
    let mut warnings: Vec<String> = psd_files
        .iter()
        .map(|name| format!("{name}: импорт PSD не поддерживается (только экспорт), файл пропущен"))
        .collect();
    let mut pages_data = Vec::new();
    for (path, result) in loaded {
        let name = path
            .file_name()
            .and_then(|value| value.to_str())
            .unwrap_or("страница")
            .to_string();
        match result {
            Ok(page) => {
                if let Some(warning) = &page.warning {
                    warnings.push(format!("{name}: {warning}"));
                }
                pages_data.push((path, name, page));
            }
            Err(error) => errors.push(format!("{name}: {error}")),
        }
    }

    if pages_data.is_empty() {
        return Err(format!(
            "Не удалось декодировать ни одной страницы. {}",
            errors.join(" | ")
        ));
    }

    let mut widths: HashMap<u32, usize> = HashMap::new();
    for (_, _, page) in &pages_data {
        *widths.entry(page.image.width()).or_insert(0) += 1;
    }
    let target_width = widths
        .into_iter()
        .max_by_key(|(_, count)| *count)
        .map(|(width, _)| width)
        .unwrap_or_else(|| pages_data[0].2.image.width())
        .max(1);

    let resized: Vec<(PathBuf, String, RgbImage, String, bool)> = pages_data
        .into_par_iter()
        .map(|(path, name, page)| {
            let image = if page.image.width() == target_width {
                page.image
            } else {
                let height = ((page.image.height() as f64 * target_width as f64
                    / page.image.width() as f64)
                    .round() as u32)
                    .max(1);
                image::imageops::resize(&page.image, target_width, height, FilterType::Lanczos3)
            };
            (path, name, image, page.format, page.mismatch)
        })
        .collect();

    let total_height: u64 = resized
        .iter()
        .map(|(_, _, image, _, _)| image.height() as u64)
        .sum();
    if total_height > u32::MAX as u64 {
        return Err("Слишком высокая лента для обработки".into());
    }
    if target_width as u64 * total_height > MAX_PIXELS {
        return Err(format!(
            "Глава слишком большая: {} мегапикселей. Разделите её на части.",
            target_width as u64 * total_height / 1_000_000
        ));
    }

    // Every page was resized to `target_width`, so the strip is one contiguous
    // byte buffer. Appending each page avoids zero-filling the whole strip and
    // then copying over it.
    let mut output_bytes = Vec::with_capacity(target_width as usize * 3 * total_height as usize);
    let mut offset = 0u32;
    let mut page_infos = Vec::with_capacity(resized.len());
    for (index, (path, name, image, format, mismatch)) in resized.into_iter().enumerate() {
        let height = image.height();
        debug_assert_eq!(image.width(), target_width);
        output_bytes.extend_from_slice(image.as_raw());
        page_infos.push(PageInfo {
            index,
            name,
            path: path.display().to_string(),
            width: target_width,
            height,
            y: offset,
            format,
            extension_mismatch: mismatch,
        });
        offset += height;
    }
    let output = RgbImage::from_raw(target_width, total_height as u32, output_bytes)
        .ok_or_else(|| "Не удалось собрать главу: размеры буфера не совпали".to_string())?;

    Ok(StitchResult {
        image: output,
        pages: page_infos.len(),
        page_infos,
        target_width,
        errors,
        warnings,
    })
}
