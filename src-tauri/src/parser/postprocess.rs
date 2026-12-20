//! Post-processing: split tall webtoon images, merge a chapter, flatten alpha.

use image::{Rgb, RgbImage, RgbaImage};
use std::path::{Path, PathBuf};

#[derive(Debug, Default, Clone, PartialEq, Eq)]
pub struct PostReport {
    pub split: usize,
    pub merged: Option<PathBuf>,
}

/// Split an image taller than `max_height` into equal-height parts.
pub fn split_tall(image: &RgbImage, max_height: u32) -> Vec<RgbImage> {
    if max_height == 0 || image.height() <= max_height {
        return vec![image.clone()];
    }
    let mut parts = Vec::new();
    let mut top = 0;
    while top < image.height() {
        let height = (image.height() - top).min(max_height);
        parts.push(image::imageops::crop_imm(image, 0, top, image.width(), height).to_image());
        top += height;
    }
    parts
}

/// Stack images vertically, centering narrower pages on a white canvas.
pub fn merge_images(images: &[RgbImage]) -> Option<RgbImage> {
    let width = images.iter().map(|image| image.width()).max()?;
    let height: u32 = images.iter().map(|image| image.height()).sum();
    if width == 0 || height == 0 {
        return None;
    }
    let mut merged = RgbImage::from_pixel(width, height, Rgb([255, 255, 255]));
    let mut y = 0i64;
    for image in images {
        let x = ((width - image.width()) / 2) as i64;
        image::imageops::replace(&mut merged, image, x, y);
        y += image.height() as i64;
    }
    Some(merged)
}

/// Composite RGBA on white for formats without an alpha channel.
pub fn normalize_rgba(image: RgbaImage) -> RgbImage {
    RgbImage::from_fn(image.width(), image.height(), |x, y| {
        let pixel = image.get_pixel(x, y);
        let alpha = pixel[3] as u32;
        let blend =
            |channel: u8| -> u8 { ((channel as u32 * alpha + 255 * (255 - alpha)) / 255) as u8 };
        Rgb([blend(pixel[0]), blend(pixel[1]), blend(pixel[2])])
    })
}

fn image_files(dir: &Path) -> Result<Vec<PathBuf>, String> {
    let entries = std::fs::read_dir(dir)
        .map_err(|error| format!("не удалось прочитать {}: {error}", dir.display()))?;
    let mut files: Vec<PathBuf> = entries
        .filter_map(Result::ok)
        .map(|entry| entry.path())
        .filter(|path| {
            path.file_name()
                .map(|name| name.to_string_lossy().to_lowercase())
                .map(|name| {
                    name.ends_with(".jpg")
                        || name.ends_with(".jpeg")
                        || name.ends_with(".png")
                        || name.ends_with(".webp")
                        || name.ends_with(".gif")
                        || name.ends_with(".bmp")
                })
                .unwrap_or(false)
                && !path
                    .file_name()
                    .map(|name| name.to_string_lossy().starts_with("full_chapter"))
                    .unwrap_or(false)
        })
        .collect();
    files.sort();
    Ok(files)
}

fn write_atomic(path: &Path, image: &RgbImage) -> Result<(), String> {
    let mut temp = path.as_os_str().to_os_string();
    temp.push(format!(".part-{}", std::process::id()));
    let temp = PathBuf::from(temp);
    let format = image::ImageFormat::from_path(path)
        .map_err(|error| format!("неизвестный формат {}: {error}", path.display()))?;
    image
        .save_with_format(&temp, format)
        .map_err(|error| format!("не удалось сохранить {}: {error}", temp.display()))?;
    std::fs::rename(&temp, path).map_err(|error| {
        let _ = std::fs::remove_file(&temp);
        format!("не удалось завершить запись {}: {error}", path.display())
    })
}

/// Split tall pages and optionally merge the chapter into `full_chapter.jpg`.
pub fn postprocess_chapter(
    dir: &Path,
    split: bool,
    max_height: u32,
    merge_full: bool,
) -> Result<PostReport, String> {
    let mut report = PostReport::default();
    if split {
        for path in image_files(dir)? {
            let image = image::open(&path)
                .map_err(|error| format!("не удалось открыть {}: {error}", path.display()))?
                .to_rgb8();
            let parts = split_tall(&image, max_height);
            if parts.len() <= 1 {
                continue;
            }
            let stem = path
                .file_stem()
                .map(|stem| stem.to_string_lossy().to_string())
                .unwrap_or_else(|| "page".into());
            let extension = path
                .extension()
                .map(|extension| extension.to_string_lossy().to_lowercase())
                .unwrap_or_else(|| "jpg".into());
            for (index, part) in parts.iter().enumerate() {
                let target = dir.join(format!("{stem}_{}.{extension}", index + 1));
                write_atomic(&target, part)?;
            }
            let _ = std::fs::remove_file(&path);
            report.split += 1;
        }
    }
    if merge_full {
        let files = image_files(dir)?;
        let mut images = Vec::new();
        for path in files {
            let image = image::open(&path)
                .map_err(|error| format!("не удалось открыть {}: {error}", path.display()))?
                .to_rgb8();
            images.push(image);
        }
        if let Some(merged) = merge_images(&images) {
            let target = dir.join("full_chapter.jpg");
            let dynamic = image::DynamicImage::ImageRgb8(merged);
            let mut bytes = Vec::new();
            image::codecs::jpeg::JpegEncoder::new_with_quality(&mut bytes, 90)
                .encode_image(&dynamic)
                .map_err(|error| format!("не удалось закодировать full_chapter: {error}"))?;
            std::fs::write(&target, bytes)
                .map_err(|error| format!("не удалось записать {}: {error}", target.display()))?;
            report.merged = Some(target);
        }
    }
    Ok(report)
}

#[cfg(test)]
mod tests {
    use super::*;
    use image::Rgba;

    #[test]
    fn splits_only_tall_images() {
        let image = RgbImage::from_pixel(10, 25, Rgb([1, 2, 3]));
        assert_eq!(split_tall(&image, 100).len(), 1);
        let parts = split_tall(&image, 10);
        assert_eq!(parts.len(), 3);
        assert_eq!(parts[0].height(), 10);
        assert_eq!(parts[2].height(), 5);
        assert_eq!(parts.iter().map(|part| part.height()).sum::<u32>(), 25);
    }

    #[test]
    fn merge_centers_narrower_pages() {
        let wide = RgbImage::from_pixel(20, 5, Rgb([10, 10, 10]));
        let narrow = RgbImage::from_pixel(10, 5, Rgb([200, 0, 0]));
        let merged = merge_images(&[wide, narrow]).unwrap();
        assert_eq!(merged.dimensions(), (20, 10));
        assert_eq!(merged.get_pixel(0, 0), &Rgb([10, 10, 10]));
        assert_eq!(merged.get_pixel(0, 5), &Rgb([255, 255, 255]));
        assert_eq!(merged.get_pixel(5, 5), &Rgb([200, 0, 0]));
        assert_eq!(merged.get_pixel(14, 5), &Rgb([200, 0, 0]));
        assert_eq!(merged.get_pixel(15, 5), &Rgb([255, 255, 255]));
    }

    #[test]
    fn normalizes_alpha_on_white() {
        let mut image = RgbaImage::from_pixel(3, 1, Rgba([0, 0, 0, 0]));
        image.put_pixel(1, 0, Rgba([0, 0, 0, 255]));
        image.put_pixel(2, 0, Rgba([0, 0, 0, 128]));
        let rgb = normalize_rgba(image);
        assert_eq!(rgb.get_pixel(0, 0), &Rgb([255, 255, 255]));
        assert_eq!(rgb.get_pixel(1, 0), &Rgb([0, 0, 0]));
        let half = rgb.get_pixel(2, 0)[0];
        assert!((120..=135).contains(&half), "{half}");
    }

    #[test]
    fn postprocesses_a_chapter_directory() {
        let dir = std::env::temp_dir().join(format!("zps-parser-post-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        RgbImage::from_pixel(10, 30, Rgb([1, 2, 3]))
            .save(dir.join("001.png"))
            .unwrap();
        RgbImage::from_pixel(10, 10, Rgb([4, 5, 6]))
            .save(dir.join("002.png"))
            .unwrap();
        let report = postprocess_chapter(&dir, true, 20, true).unwrap();
        assert_eq!(report.split, 1);
        assert!(dir.join("001_1.png").is_file());
        assert!(dir.join("001_2.png").is_file());
        assert!(!dir.join("001.png").exists());
        let merged = report.merged.expect("merged chapter");
        let merged = image::open(merged).unwrap().to_rgb8();
        assert_eq!(merged.width(), 10);
        assert_eq!(merged.height(), 40);
        let _ = std::fs::remove_dir_all(&dir);
    }
}
