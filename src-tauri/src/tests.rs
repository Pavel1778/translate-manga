use crate::{cleaner, exporter, project, render, stitcher, util};
use image::{Rgb, RgbImage, Rgba, RgbaImage};
use serde_json::json;
use std::path::PathBuf;

fn temp_dir(name: &str) -> PathBuf {
    let path = std::env::temp_dir().join(format!(
        "zps-test-{}-{}",
        std::process::id(),
        name
    ));
    let _ = std::fs::remove_dir_all(&path);
    std::fs::create_dir_all(&path).unwrap();
    path
}

#[test]
fn natural_sorting_orders_numbers() {
    let mut names = vec!["10.png", "2.png", "1.png", "109.png", "20.png"];
    names.sort_by(|left, right| util::natural_cmp(left, right));
    assert_eq!(names, vec!["1.png", "2.png", "10.png", "20.png", "109.png"]);
}

#[test]
fn stitching_uses_most_common_width() {
    let dir = temp_dir("stitch");
    for (index, width, height) in [(1u8, 800u32, 100u32), (2, 800, 120), (3, 600, 90)] {
        let image = RgbImage::from_pixel(width, height, Rgb([index * 30, 0, 0]));
        image.save(dir.join(format!("{index}.png"))).unwrap();
    }
    let result = stitcher::stitch_folder(&dir).unwrap();
    assert_eq!(result.image.width(), 800);
    assert_eq!(result.pages, 3);
    assert_eq!(result.image.height(), 100 + 120 + 120);
    std::fs::remove_dir_all(&dir).ok();
}

#[test]
fn smart_cuts_fall_into_blank_gaps() {
    let mut image = RgbImage::from_pixel(400, 9000, Rgb([255, 255, 255]));
    for (start, end) in [(0u32, 3800u32), (3900, 7700), (7800, 9000)] {
        for y in start..end {
            for x in 0..400u32 {
                image.put_pixel(
                    x,
                    y,
                    Rgb([
                        ((x * 7 + y * 13) % 255) as u8,
                        ((x * 3) % 255) as u8,
                        ((y * 5) % 255) as u8,
                    ]),
                );
            }
        }
    }
    let cuts = exporter::find_cuts(&image, 4000, 300);
    assert!(cuts.len() >= 3, "ожидалось минимум 3 границы: {cuts:?}");
    for pair in cuts.windows(2) {
        assert!(pair[1] - pair[0] <= 4000);
    }
    for cut in &cuts[1..cuts.len() - 1] {
        let pixel = image.get_pixel(10, *cut);
        assert!(pixel[0] > 200, "разрез попал в кадр: y={cut} {pixel:?}");
    }
}

#[test]
fn inpainting_removes_dark_text() {
    let mut image = RgbImage::from_pixel(200, 120, Rgb([250, 250, 250]));
    for y in 40..70 {
        for x in 70..130 {
            image.put_pixel(x, y, Rgb([0, 0, 0]));
        }
    }
    let patch = cleaner::inpaint_rect(&mut image, 60, 30, 80, 50, 5, "telea", false)
        .expect("патч inpainting");
    let filled = image.get_pixel(100, 55);
    assert!(filled[0] > 150, "фон не восстановлен: {filled:?}");
    assert_eq!(patch.before.get_pixel(0, 0)[0], 250);
}

#[test]
fn project_roundtrip() {
    let dir = temp_dir("project");
    let clean = RgbImage::from_pixel(120, 240, Rgb([10, 20, 30]));
    let original = clean.clone();
    let items = vec![json!({"kind": "text", "x": 1, "y": 2, "w": 30, "h": 40, "text": "Привет"})];
    let layers = json!({"text": true, "shapes": false});
    let meta = json!({"title": "Тест"});
    let saved = project::save_project(
        &dir.join("chapter.zpproj"),
        &clean,
        &original,
        &items,
        &layers,
        &meta,
    )
    .unwrap();
    let loaded = project::load_project(&saved).unwrap();
    assert_eq!(loaded.clean.width(), 120);
    assert_eq!(loaded.items.len(), 1);
    assert_eq!(loaded.meta["title"], "Тест");
    std::fs::remove_dir_all(&dir).ok();
}

#[test]
fn renderer_draws_text_and_shapes() {
    let mut slice = RgbaImage::from_pixel(320, 220, Rgba([255, 255, 255, 255]));
    let items = vec![
        json!({
            "kind": "text", "x": 10, "y": 10, "w": 240, "h": 90,
            "text": "Привет, мир!", "fontFamily": "DejaVu Sans",
            "fontSize": 26, "color": "#111111", "strokeWidth": 0
        }),
        json!({
            "kind": "rect", "x": 40, "y": 120, "w": 160, "h": 70,
            "fill": "#ff3333", "stroke": "#111111", "strokeWidth": 3
        }),
    ];
    let mut fonts = render::FontCache::new();
    render::render_items(&mut slice, &items, 0, &mut fonts);
    assert!(slice.pixels().any(|pixel| pixel[0] < 40));
    assert!(slice.pixels().any(|pixel| pixel[0] > 200 && pixel[1] < 120));
}

#[test]
fn export_writes_jpeg_and_zip() {
    let dir = temp_dir("export");
    let mut image = RgbImage::from_pixel(400, 5000, Rgb([255, 255, 255]));
    for (start, end) in [(0u32, 2400u32), (2500, 5000)] {
        for y in start..end {
            for x in 0..400u32 {
                image.put_pixel(x, y, Rgb([((x + y) % 200) as u8, 120, 90]));
            }
        }
    }
    let items = vec![json!({
        "kind": "rect", "x": 30, "y": 40, "w": 200, "h": 120,
        "fill": "#ffffff", "stroke": "#111111", "strokeWidth": 3
    })];
    let result = exporter::export_chapter(&image, &items, &dir, 2000, 92, true, "chapter").unwrap();
    assert!(result.files.len() >= 2, "файлов: {}", result.files.len());
    assert!(result.zip_path.is_some());
    for file in &result.files {
        let decoded = image::open(file).unwrap();
        assert_eq!(decoded.width(), 400);
    }
    std::fs::remove_dir_all(&dir).ok();
}

#[test]
fn crop_and_band_removal() {
    let image = RgbImage::from_pixel(100, 500, Rgb([200, 200, 200]));
    let cropped = cleaner::crop_vertical(&image, 50, 30).unwrap();
    assert_eq!(cropped.height(), 420);
    let band = cleaner::remove_band(&image, 100, 200).unwrap();
    assert_eq!(band.height(), 400);
}
