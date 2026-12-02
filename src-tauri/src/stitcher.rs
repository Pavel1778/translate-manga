use crate::util::natural_cmp;
use image::{imageops::FilterType, RgbImage};
use rayon::prelude::*;
use std::collections::HashMap;
use std::path::{Path, PathBuf};

const EXTENSIONS: &[&str] = &[
    "png", "jpg", "jpeg", "webp", "bmp", "gif", "tif", "tiff",
];

pub struct StitchResult {
    pub image: RgbImage,
    pub pages: usize,
    pub target_width: u32,
}

pub fn collect_images(folder: &Path) -> Result<Vec<PathBuf>, String> {
    if !folder.is_dir() {
        return Err(format!("Папка не найдена: {}", folder.display()));
    }
    let entries = std::fs::read_dir(folder)
        .map_err(|error| format!("Не удалось прочитать папку: {error}"))?;
    let mut files: Vec<PathBuf> = entries
        .filter_map(|entry| entry.ok().map(|entry| entry.path()))
        .filter(|path| path.is_file())
        .filter(|path| {
            path.extension()
                .and_then(|extension| extension.to_str())
                .map(|extension| EXTENSIONS.contains(&extension.to_lowercase().as_str()))
                .unwrap_or(false)
        })
        .collect();
    files.sort_by(|left, right| {
        natural_cmp(
            &left.file_name().unwrap_or_default().to_string_lossy(),
            &right.file_name().unwrap_or_default().to_string_lossy(),
        )
    });
    Ok(files)
}

fn load_image(path: &Path) -> Result<RgbImage, String> {
    let image = image::open(path)
        .map_err(|error| format!("Не удалось открыть {}: {error}", path.display()))?;
    Ok(image.to_rgb8())
}

pub fn stitch_folder(folder: &Path) -> Result<StitchResult, String> {
    let files = collect_images(folder)?;
    if files.is_empty() {
        return Err(
            "В выбранной папке нет изображений. Поддерживаются PNG, JPG, WEBP, BMP, TIFF.".into(),
        );
    }

    let loaded: Result<Vec<RgbImage>, String> = files
        .par_iter()
        .map(|path| load_image(path))
        .collect();
    let images = loaded?;

    let mut widths: HashMap<u32, usize> = HashMap::new();
    for image in &images {
        *widths.entry(image.width()).or_insert(0) += 1;
    }
    let target_width = widths
        .into_iter()
        .max_by_key(|(_, count)| *count)
        .map(|(width, _)| width)
        .unwrap_or_else(|| images[0].width())
        .max(1);

    let resized: Vec<RgbImage> = images
        .into_par_iter()
        .map(|image| {
            if image.width() == target_width {
                image
            } else {
                let height = ((image.height() as f64 * target_width as f64 / image.width() as f64)
                    .round() as u32)
                    .max(1);
                image::imageops::resize(&image, target_width, height, FilterType::Lanczos3)
            }
        })
        .collect();

    let total_height: u64 = resized.iter().map(|image| image.height() as u64).sum();
    if total_height > u32::MAX as u64 {
        return Err("Слишком высокая лента для обработки".into());
    }

    let mut output = RgbImage::new(target_width, total_height as u32);
    let mut offset = 0u32;
    for image in &resized {
        image::imageops::replace(&mut output, image, 0, offset as i64);
        offset += image.height();
    }

    Ok(StitchResult {
        image: output,
        pages: resized.len(),
        target_width,
    })
}
