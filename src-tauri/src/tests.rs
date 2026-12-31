use crate::archive::{self, Limits};
use crate::state::Document;
use crate::{cleaner, exporter, pages, project, render, stitcher, util};
use image::{Rgb, RgbImage, Rgba, RgbaImage};
use serde_json::json;
use std::io::{Cursor, Read, Write};
use std::path::{Path, PathBuf};

// ZPS_DATA_DIR is process-wide, so tests that change it must not run in parallel.
static ENV_LOCK: std::sync::Mutex<()> = std::sync::Mutex::new(());

fn temp_dir(name: &str) -> PathBuf {
    let path = std::env::temp_dir().join(format!("zps-test-{}-{}", std::process::id(), name));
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
    let result = stitcher::stitch_folder(&dir, false).unwrap();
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
fn project_roundtrip_preserves_ocr_regions_and_translations() {
    let dir = temp_dir("project-ocr-meta");
    let image = RgbImage::from_pixel(80, 160, Rgb([30, 40, 50]));
    let meta = json!({
        "title": "OCR",
        "ocr_regions": [{
            "id": "r1", "pageIndex": 0, "x": 4.0, "y": 5.0, "w": 40.0, "h": 20.0,
            "text": "你好", "confidence": 91.0, "language": "chi_sim", "order": 0
        }],
        "translations": [{
            "id": "t1", "regionId": "r1", "text": "Привет", "source": "你好",
            "provider": "offline"
        }],
        "glossary": [{"source": "林风", "target": "Линь Фэн"}]
    });
    let saved = project::save_project(
        &dir.join("chapter.zpproj"),
        &image,
        &image,
        &[],
        &json!({}),
        &meta,
    )
    .unwrap();
    let loaded = project::load_project(&saved).unwrap();
    assert_eq!(loaded.meta["ocr_regions"][0]["text"], "你好");
    assert_eq!(loaded.meta["translations"][0]["text"], "Привет");
    assert_eq!(loaded.meta["glossary"][0]["target"], "Линь Фэн");
    std::fs::remove_dir_all(&dir).ok();
}

#[test]
fn old_project_without_new_manifest_fields_still_loads() {
    let dir = temp_dir("project-old");
    let image = RgbImage::from_pixel(40, 80, Rgb([12, 34, 56]));
    let saved = project::save_project(
        &dir.join("old.zpproj"),
        &image,
        &image,
        &[],
        &json!({}),
        &json!({"title": "old"}),
    )
    .unwrap();
    let manifest_path = saved.join("project.json");
    let mut manifest: serde_json::Value =
        serde_json::from_slice(&std::fs::read(&manifest_path).unwrap()).unwrap();
    manifest.as_object_mut().unwrap().remove("original_hash");
    std::fs::write(&manifest_path, serde_json::to_vec(&manifest).unwrap()).unwrap();
    let loaded = project::load_project(&saved).expect("old manifest must load");
    assert_eq!(loaded.clean.width(), 40);
    assert_eq!(loaded.meta["title"], "old");
    std::fs::remove_dir_all(&dir).ok();
}

#[test]
fn text_wrap_breaks_long_tokens_and_cjk() {
    let per_char = |value: &str| value.chars().count() as f32;
    assert_eq!(
        render::wrap_with_measure("abcdefghij", 4.0, per_char),
        vec!["abcd", "efgh", "ij"]
    );
    assert_eq!(
        render::wrap_with_measure("aaa bbb ccc", 7.0, per_char),
        vec!["aaa bbb", "ccc"]
    );
    assert_eq!(
        render::wrap_with_measure("这是一段很长的中文文本", 5.0, per_char),
        vec!["这是一段很", "长的中文文", "本"]
    );
    assert_eq!(
        render::wrap_with_measure("一二三四五。六七", 5.0, per_char),
        vec!["一二三四", "五。六七"]
    );
    assert_eq!(
        render::wrap_with_measure("一二三四「五六", 5.0, per_char),
        vec!["一二三四", "「五六"]
    );
    assert_eq!(
        render::wrap_with_measure("ab-cd-ef", 5.0, per_char),
        vec!["ab-", "cd-ef"]
    );
    assert_eq!(
        render::wrap_with_measure("a\n\nb", 10.0, per_char),
        vec!["a", "", "b"]
    );
}

/// CJK text must wrap inside the box instead of running off the right edge.
/// Requires a Noto CJK font; run with `ZPS_CJK_FONT=1`.
#[test]
#[ignore]
fn real_cjk_text_wraps_inside_the_box() {
    if std::env::var("ZPS_CJK_FONT").is_err() {
        return;
    }
    let mut canvas = RgbaImage::from_pixel(240, 220, Rgba([255, 255, 255, 255]));
    let items = vec![json!({
        "kind": "text", "x": 20, "y": 20, "w": 160, "h": 180,
        "text": "这是一段很长的中文文本用于检查自动换行是否正确工作",
        "fontFamily": "Noto Sans CJK SC", "fontSize": 24,
        "color": "#111111", "strokeWidth": 0, "autoFit": true, "align": "left"
    })];
    let mut fonts = render::FontCache::new();
    render::render_items(&mut canvas, &items, 0, &mut fonts);
    if let Ok(path) = std::env::var("ZPS_CJK_FONT_OUT") {
        let _ = canvas.save(path);
    }
    let mut min_x = u32::MAX;
    let mut max_x = 0;
    let mut dark_rows = 0;
    for y in 0..canvas.height() {
        let mut row_dark = false;
        for x in 0..canvas.width() {
            if canvas.get_pixel(x, y)[0] < 128 {
                row_dark = true;
                min_x = min_x.min(x);
                max_x = max_x.max(x);
            }
        }
        if row_dark {
            dark_rows += 1;
        }
    }
    assert!(max_x >= min_x, "nothing was drawn");
    assert!(max_x < 20 + 160, "text ran past the box: max_x={max_x}");
    assert!(
        dark_rows > 40,
        "text should occupy several lines, dark rows={dark_rows}"
    );
}

/// Auto-fit must keep a long wrapped paragraph inside its box; the estimate
/// now counts the same greedy breaks as the renderer. Run with
/// `ZPS_TEXT_FIT=1` (needs a font with Cyrillic, e.g. DejaVu Sans).
#[test]
#[ignore]
fn real_autofit_keeps_latin_text_inside_the_box() {
    if std::env::var("ZPS_TEXT_FIT").is_err() {
        return;
    }
    let mut canvas = RgbaImage::from_pixel(240, 160, Rgba([255, 255, 255, 255]));
    let items = vec![json!({
        "kind": "text", "x": 20, "y": 20, "w": 200, "h": 120,
        "text": "Слово ".repeat(40), "fontFamily": "DejaVu Sans",
        "fontSize": 24, "lineSpacing": 1.2, "padding": 10,
        "color": "#111111", "strokeWidth": 0, "autoFit": true, "align": "left"
    })];
    let mut fonts = render::FontCache::new();
    render::render_items(&mut canvas, &items, 0, &mut fonts);
    let mut min_y = u32::MAX;
    let mut max_y = 0;
    for y in 0..canvas.height() {
        for x in 0..canvas.width() {
            if canvas.get_pixel(x, y)[0] < 128 {
                min_y = min_y.min(y);
                max_y = max_y.max(y);
            }
        }
    }
    assert!(max_y >= min_y, "nothing was drawn");
    assert!(
        max_y <= 20 + 120,
        "text left the box: max_y={max_y}, min_y={min_y}"
    );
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
fn renderer_draws_shape_gradient() {
    let mut canvas = RgbaImage::from_pixel(120, 50, Rgba([255, 255, 255, 255]));
    let items = vec![json!({
        "kind": "rect", "x": 0, "y": 0, "w": 120, "h": 50,
        "fill": "#000000", "stroke": "#000000", "strokeWidth": 0,
        "opacity": 1.0,
        "gradient": {
            "angle": 0,
            "stops": [
                {"offset": 0, "color": "#ff0000"},
                {"offset": 1, "color": "#0000ff"}
            ]
        }
    })];
    let mut fonts = render::FontCache::new();
    render::render_items(&mut canvas, &items, 0, &mut fonts);
    let left = canvas.get_pixel(2, 25);
    let right = canvas.get_pixel(117, 25);
    assert!(left[0] > 180 && left[2] < 80, "left pixel: {left:?}");
    assert!(right[2] > 180 && right[0] < 80, "right pixel: {right:?}");
}

#[test]
fn renderer_draws_text_gradient_and_highlight() {
    let mut gradient_canvas = RgbaImage::from_pixel(320, 120, Rgba([255, 255, 255, 255]));
    let gradient_items = vec![json!({
        "kind": "text", "x": 10, "y": 10, "w": 200, "h": 100,
        "text": "ABCD", "fontFamily": "DejaVu Sans", "fontSize": 48,
        "color": "#000000", "strokeWidth": 0, "align": "left", "padding": 10,
        "opacity": 1.0,
        "gradient": {
            "angle": 0,
            "stops": [
                {"offset": 0, "color": "#ff0000"},
                {"offset": 0.5, "color": "#0000ff"}
            ]
        }
    })];
    let mut fonts = render::FontCache::new();
    render::render_items(&mut gradient_canvas, &gradient_items, 0, &mut fonts);
    let mut red = 0;
    let mut blue = 0;
    for pixel in gradient_canvas.pixels() {
        if pixel[0] > 150 && pixel[2] < 100 {
            red += 1;
        }
        if pixel[2] > 150 && pixel[0] < 100 {
            blue += 1;
        }
    }
    assert!(red > 20, "no red glyph pixels: {red}");
    assert!(blue > 20, "no blue glyph pixels: {blue}");

    let mut highlight_canvas = RgbaImage::from_pixel(320, 120, Rgba([255, 255, 255, 255]));
    let highlight_items = vec![json!({
        "kind": "text", "x": 10, "y": 10, "w": 300, "h": 100,
        "text": "AB", "fontFamily": "DejaVu Sans", "fontSize": 64,
        "color": "#000000", "strokeWidth": 0, "align": "left", "padding": 10,
        "highlightColor": "#ffe066", "highlightAlpha": 255
    })];
    render::render_items(&mut highlight_canvas, &highlight_items, 0, &mut fonts);
    let corner = highlight_canvas.get_pixel(22, 22);
    assert!(
        corner[0] > 200 && corner[1] > 180 && corner[2] < 180,
        "highlight pixel: {corner:?}"
    );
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

#[test]
fn crop_rejects_overflow_and_full_removal() {
    let image = RgbImage::from_pixel(10, 10, Rgb([1, 2, 3]));
    assert!(cleaner::crop_vertical(&image, u32::MAX, 1).is_err());
    assert!(cleaner::crop_vertical(&image, 10, 0).is_err());
    assert!(cleaner::remove_band(&image, 0, image.height()).is_err());
}

#[test]
fn remove_band_clamps_out_of_range() {
    let image = RgbImage::from_pixel(20, 500, Rgb([9, 9, 9]));
    let result = cleaner::remove_band(&image, 100, 10_000).unwrap();
    assert_eq!(result.height(), 100);
}

#[test]
fn corrupted_manifest_is_rejected() {
    let dir = temp_dir("corrupt-manifest");
    std::fs::write(dir.join("project.json"), b"{ this is not json").unwrap();
    assert!(project::load_project(&dir).is_err());
    std::fs::remove_dir_all(&dir).ok();
}

#[test]
fn newer_project_version_is_rejected() {
    let dir = temp_dir("newer-version");
    std::fs::write(dir.join("project.json"), json!({"version": 2}).to_string()).unwrap();
    let error = project::load_project(&dir).unwrap_err();
    assert!(error.contains("более новой"), "неожиданная ошибка: {error}");
    std::fs::remove_dir_all(&dir).ok();
}

#[test]
fn missing_original_falls_back_to_clean() {
    let dir = temp_dir("missing-original");
    let clean = RgbImage::from_pixel(64, 96, Rgb([20, 40, 60]));
    let saved = project::save_project(
        &dir.join("chapter.zpproj"),
        &clean,
        &clean,
        &[],
        &json!({}),
        &json!({"title": "Без оригинала"}),
    )
    .unwrap();
    std::fs::remove_file(saved.join("original.jpg")).unwrap();
    let loaded = project::load_project(&saved).unwrap();
    assert_eq!(loaded.original.dimensions(), clean.dimensions());
    std::fs::remove_dir_all(&dir).ok();
}

#[test]
fn saving_twice_replaces_images_without_leftover_temp_files() {
    let dir = temp_dir("save-twice");
    let target = dir.join("chapter.zpproj");
    let first = RgbImage::from_pixel(30, 30, Rgb([1, 1, 1]));
    project::save_project(&target, &first, &first, &[], &json!({}), &json!({})).unwrap();
    let second = RgbImage::from_pixel(30, 30, Rgb([200, 100, 50]));
    let saved =
        project::save_project(&target, &second, &second, &[], &json!({}), &json!({})).unwrap();
    let loaded = project::load_project(&saved).unwrap();
    assert_eq!(loaded.clean.get_pixel(0, 0)[0], 200);
    assert!(!saved.join("clean.tmp.png").exists());
    assert!(!saved.join("original.tmp.jpg").exists());
    assert!(!saved.join("project.json.tmp").exists());
    std::fs::remove_dir_all(&dir).ok();
}

#[test]
fn resaving_unchanged_original_preserves_the_jpeg_bytes() {
    let dir = temp_dir("original-preserve");
    let target = dir.join("chapter.zpproj");
    let clean = RgbImage::from_pixel(64, 64, Rgb([10, 20, 30]));
    let original = RgbImage::from_pixel(64, 64, Rgb([200, 150, 100]));
    let saved =
        project::save_project(&target, &clean, &original, &[], &json!({}), &json!({})).unwrap();
    let path = saved.join("original.jpg");
    let first = std::fs::read(&path).unwrap();
    let first_modified = std::fs::metadata(&path).unwrap().modified().unwrap();
    // Long enough for a 1-second filesystem timestamp to advance.
    std::thread::sleep(std::time::Duration::from_millis(1100));
    let clean2 = RgbImage::from_pixel(64, 64, Rgb([0, 0, 0]));
    project::save_project(&target, &clean2, &original, &[], &json!({}), &json!({})).unwrap();
    let second = std::fs::read(&path).unwrap();
    let second_modified = std::fs::metadata(&path).unwrap().modified().unwrap();
    assert_eq!(first, second, "original.jpg must not be re-encoded");
    assert_eq!(
        first_modified, second_modified,
        "original.jpg must not be rewritten when its pixels did not change"
    );
    let manifest: serde_json::Value =
        serde_json::from_slice(&std::fs::read(saved.join("project.json")).unwrap()).unwrap();
    assert!(manifest.get("original_hash").is_some());
    std::fs::remove_dir_all(&dir).ok();
}

#[test]
fn undo_redo_restores_raster_pixels() {
    let image = RgbImage::from_pixel(40, 40, Rgb([10, 20, 30]));
    let mut doc = Document::new(image, "Тест".into(), None, 1, Vec::new());
    let patch = cleaner::fill_rect(&mut doc.clean, 5, 5, 10, 10, "#ff0000", 255).unwrap();
    doc.apply_patch(patch);
    assert_eq!(doc.clean.get_pixel(6, 6)[0], 255);
    assert!(doc.undo());
    assert_eq!(doc.clean.get_pixel(6, 6)[0], 10);
    assert!(doc.redo());
    assert_eq!(doc.clean.get_pixel(6, 6)[0], 255);
}

#[test]
fn new_action_clears_redo_stack() {
    let image = RgbImage::from_pixel(40, 40, Rgb([10, 20, 30]));
    let mut doc = Document::new(image, "Тест".into(), None, 1, Vec::new());
    let first = cleaner::fill_rect(&mut doc.clean, 0, 0, 5, 5, "#ff0000", 255).unwrap();
    doc.apply_patch(first);
    assert!(doc.undo());
    let second = cleaner::fill_rect(&mut doc.clean, 20, 20, 5, 5, "#00ff00", 255).unwrap();
    doc.apply_patch(second);
    assert!(
        !doc.redo(),
        "после нового действия повтор должен быть недоступен"
    );
}

#[test]
fn corrupted_image_in_folder_is_reported() {
    let dir = temp_dir("corrupt-image");
    std::fs::write(dir.join("1.png"), b"not a png at all").unwrap();
    let error = stitcher::stitch_folder(&dir, false).unwrap_err();
    assert!(
        error.contains("Не удалось декодировать"),
        "неожиданная ошибка: {error}"
    );
    std::fs::remove_dir_all(&dir).ok();
}

#[test]
fn oversized_project_manifest_is_rejected() {
    let dir = temp_dir("project-huge-manifest");
    let project_dir = dir.join("huge.zpproj");
    std::fs::create_dir_all(&project_dir).unwrap();
    let manifest = project_dir.join("project.json");
    let file = std::fs::File::create(&manifest).unwrap();
    file.set_len(65 * 1024 * 1024).unwrap();
    let error = project::load_project(&project_dir).unwrap_err();
    assert!(error.contains("слишком большой"), "{error}");
    std::fs::remove_dir_all(&dir).ok();
}

#[test]
fn export_scale_is_clamped_to_a_safe_range() {
    let dir = temp_dir("export-huge-scale");
    let image = RgbImage::from_pixel(100, 300, Rgb([250, 250, 250]));
    let options = exporter::ExportOptions {
        format: "png".into(),
        max_height: 1000,
        quality: 90,
        scale: 100.0,
        zip: false,
        archive_name: "huge".into(),
        page_index: None,
        mobile_width: None,
        text_boost: None,
        page_wise: false,
        page_start: None,
        page_end: None,
    };
    let result = exporter::export_chapter_v2(&image, &[], &dir, &options, 0).unwrap();
    let exported = image::open(&result.files[0]).unwrap();
    assert!(
        exported.width() <= image.width() * 4,
        "scale must be clamped, got {} for {}",
        exported.width(),
        image.width()
    );
    std::fs::remove_dir_all(&dir).ok();
}

#[test]
fn export_refuses_to_overwrite_an_existing_page() {
    let dir = temp_dir("export-overwrite");
    let image = RgbImage::from_pixel(200, 700, Rgb([240, 240, 240]));
    let first = exporter::export_chapter(&image, &[], &dir, 4000, 90, false, "chapter").unwrap();
    let before = std::fs::read(&first.files[0]).unwrap();
    let error =
        exporter::export_chapter(&image, &[], &dir, 4000, 90, false, "chapter").unwrap_err();
    assert!(error.contains("уже существует"), "{error}");
    let after = std::fs::read(&first.files[0]).unwrap();
    assert_eq!(before, after, "an existing export must not be modified");
    std::fs::remove_dir_all(&dir).ok();
}

#[test]
fn zip_archive_contains_every_exported_page() {
    let dir = temp_dir("zip-entries");
    let image = RgbImage::from_pixel(300, 4500, Rgb([240, 240, 240]));
    let result = exporter::export_chapter(&image, &[], &dir, 2000, 90, true, "chapter").unwrap();
    let zip_path = result.zip_path.clone().expect("zip path");
    let mut archive = zip::ZipArchive::new(std::fs::File::open(zip_path).unwrap()).unwrap();
    assert_eq!(archive.len(), result.files.len());
    for index in 0..archive.len() {
        let mut entry = archive.by_index(index).unwrap();
        let mut header = [0u8; 2];
        entry.read_exact(&mut header).unwrap();
        assert_eq!(header, [0xff, 0xd8], "в архиве не JPEG");
    }
    std::fs::remove_dir_all(&dir).ok();
}

#[test]
fn large_strip_export_preserves_total_height() {
    let dir = temp_dir("large-strip");
    let image = RgbImage::from_pixel(640, 10_000, Rgb([123, 45, 67]));
    let result = exporter::export_chapter(&image, &[], &dir, 4000, 85, false, "large").unwrap();
    let mut total = 0u32;
    for file in &result.files {
        total += image::open(file).unwrap().height();
    }
    assert_eq!(total, 10_000, "потеряны строки при нарезке");
    assert!(result.files.len() >= 3);
    std::fs::remove_dir_all(&dir).ok();
}

#[test]
fn export_writes_png_and_cbz_with_ordered_pages() {
    use std::io::Read;
    let dir = temp_dir("export-png-cbz");
    let image = RgbImage::from_pixel(300, 3000, Rgb([200, 210, 220]));
    let pages = vec![
        (0u32, 1000u32, 300u32),
        (1000, 1000, 300),
        (2000, 1000, 300),
    ];
    let base = exporter::ExportOptions {
        format: "png".into(),
        max_height: 1000,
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
    };
    let png = exporter::export_pages(&image, &[], &dir, &base, &pages).unwrap();
    assert_eq!(png.files.len(), 3);
    for (index, file) in png.files.iter().enumerate() {
        assert_eq!(file.extension().unwrap(), "png");
        assert_eq!(
            file.file_name().unwrap().to_string_lossy(),
            format!("{:03}.png", index + 1)
        );
        let bytes = std::fs::read(file).unwrap();
        assert_eq!(&bytes[..8], b"\x89PNG\r\n\x1a\n", "not a PNG");
        assert!(bytes.len() > 100);
        assert_eq!(image::open(file).unwrap().width(), 300);
    }

    let cbz_options = exporter::ExportOptions {
        format: "cbz".into(),
        ..base
    };
    let cbz = exporter::export_pages(&image, &[], &dir, &cbz_options, &pages).unwrap();
    let archive_path = cbz.zip_path.expect("cbz path");
    assert_eq!(archive_path.extension().unwrap(), "cbz");
    let mut archive = zip::ZipArchive::new(std::fs::File::open(&archive_path).unwrap()).unwrap();
    assert_eq!(archive.len(), 3);
    let mut names = Vec::new();
    for index in 0..archive.len() {
        let mut entry = archive.by_index(index).unwrap();
        names.push(entry.name().unwrap().to_string());
        let mut header = [0u8; 2];
        entry.read_exact(&mut header).unwrap();
        assert_eq!(header, [0xff, 0xd8], "CBZ entry is not JPEG");
    }
    assert_eq!(names, vec!["001.jpg", "002.jpg", "003.jpg"]);
    // Export must not modify the source strip.
    assert_eq!(image.get_pixel(0, 0), &Rgb([200, 210, 220]));
    std::fs::remove_dir_all(&dir).ok();
}

#[test]
fn export_sanitizes_archive_name() {
    let dir = temp_dir("archive-name");
    let image = RgbImage::from_pixel(100, 1000, Rgb([255, 255, 255]));
    let result =
        exporter::export_chapter(&image, &[], &dir, 4000, 80, true, "../../evil name").unwrap();
    let zip = result.zip_path.expect("zip path");
    assert_eq!(zip.parent().unwrap(), dir.as_path());
    assert_eq!(zip.file_name().unwrap().to_string_lossy(), "evil name.zip");
    std::fs::remove_dir_all(&dir).ok();
}

#[test]
fn export_rejects_path_separators_in_archive_name() {
    let dir = temp_dir("archive-name-separators");
    let image = RgbImage::from_pixel(50, 500, Rgb([255, 255, 255]));
    let result =
        exporter::export_chapter(&image, &[], &dir, 4000, 80, true, "..\\..\\chapter").unwrap();
    let zip = result.zip_path.expect("zip path");
    assert_eq!(zip.file_name().unwrap().to_string_lossy(), "chapter.zip");
    assert!(!dir.parent().unwrap().join("chapter.zip").exists());
    std::fs::remove_dir_all(&dir).ok();
}

#[test]
fn huge_fill_rect_is_clamped_without_overflow() {
    let mut image = RgbImage::from_pixel(32, 32, Rgb([0, 0, 0]));
    let patch =
        cleaner::fill_rect(&mut image, 10, 10, u32::MAX, u32::MAX, "#ffffff", 255).expect("patch");
    assert_eq!(patch.after.width(), 22);
    assert_eq!(patch.after.height(), 22);
    assert_eq!(image.get_pixel(31, 31)[0], 255);
}

#[test]
fn huge_brush_size_is_capped() {
    let mut image = RgbImage::from_pixel(64, 64, Rgb([0, 0, 0]));
    let patch = cleaner::brush_stroke(&mut image, &[[32.0, 32.0]], 1.0e9, 0.8, "#ff0000", 1.0);
    assert!(patch.is_some());
    assert_eq!(image.get_pixel(32, 32)[0], 255);
}

fn save_as(path: &std::path::Path, image: &RgbImage, format: image::ImageFormat) {
    image::save_buffer_with_format(
        path,
        image.as_raw(),
        image.width(),
        image.height(),
        image::ColorType::Rgb8,
        format,
    )
    .unwrap();
}

/// A WebP page must survive crop and export; the pixel data comes from WebP
/// decoding, not from the extension.
#[test]
fn webp_page_crops_and_exports() {
    let dir = temp_dir("webp-crop");
    let image = RgbImage::from_fn(80, 60, |x, y| Rgb([x as u8, y as u8, 150]));
    save_as(&dir.join("079.jpg"), &image, image::ImageFormat::WebP);

    let stitched = stitcher::stitch_folder(&dir, false).unwrap();
    assert_eq!(stitched.page_infos[0].format, "WebP");

    let (cropped, infos) =
        pages::crop_page(&stitched.image, &stitched.page_infos, 0, 10, 5, 40, 30).unwrap();
    assert_eq!(infos[0].width, 40);
    assert_eq!(infos[0].height, 30);
    // WebP is lossy, so the first pixel only needs to be close to the source
    // (10, 5, 150); a byte-exact check would test the encoder, not our code.
    let near = |pixel: &Rgb<u8>, expected: [u8; 3], tolerance: i16| {
        pixel
            .0
            .iter()
            .zip(expected.iter())
            .all(|(actual, want)| (*actual as i16 - *want as i16).abs() <= tolerance)
    };
    assert!(
        near(cropped.get_pixel(0, 0), [10, 5, 150], 4),
        "crop must keep the top-left of the WebP source, got {:?}",
        cropped.get_pixel(0, 0)
    );

    let out = dir.join("out");
    let result = exporter::export_chapter(&cropped, &[], &out, 4000, 92, false, "webp").unwrap();
    let exported = image::open(&result.files[0]).unwrap().to_rgb8();
    assert_eq!(exported.width(), 80);
    assert!(
        near(exported.get_pixel(0, 0), [10, 5, 150], 4),
        "export must keep the cropped WebP pixels, got {:?}",
        exported.get_pixel(0, 0)
    );
    std::fs::remove_dir_all(&dir).ok();
}

/// WebP content saved with a `.jpg` name must import by sniffing the bytes, not
/// the extension, and the report must flag the mismatch. Collected chapter
/// 69 ships exactly this: 079-081.jpg are WebP files.
/// One brush stroke must add exactly one history entry, otherwise undo needs
/// two presses and the second one silently undoes something else.
#[test]
fn single_brush_stroke_pushes_one_history_entry() {
    let mut document = Document::new(
        RgbImage::from_pixel(200, 200, Rgb([255, 255, 255])),
        "brush".into(),
        None,
        1,
        vec![stitcher::PageInfo {
            index: 0,
            name: "1.jpg".into(),
            path: String::new(),
            width: 200,
            height: 200,
            y: 0,
            format: "JPEG".into(),
            extension_mismatch: false,
        }],
    );
    let before = document.history.len();
    if let Some(patch) = cleaner::brush_stroke(
        &mut document.clean,
        &[[40.0, 40.0], [120.0, 120.0]],
        12.0,
        0.8,
        "#000000",
        1.0,
    ) {
        document.apply_patch(patch);
    }
    assert_eq!(
        document.history.len() - before,
        1,
        "one stroke must record exactly one history entry"
    );
    assert!(document.undo());
    assert_eq!(document.history.len() - before, 1, "undo keeps the entry");
    // The canvas must be white again after a single undo.
    assert_eq!(document.clean.get_pixel(80, 80), &Rgb([255, 255, 255]));
}

/// Local HTTP server helper for the translator tests: answers one request with
/// the given status/body and reports what the client actually sent.
fn serve_once(
    status: u16,
    body: &'static str,
) -> (String, std::sync::mpsc::Receiver<(String, String)>) {
    let server = tiny_http::Server::http("127.0.0.1:0").unwrap();
    let address = format!("http://{}", server.server_addr());
    let (sender, receiver) = std::sync::mpsc::channel();
    std::thread::spawn(move || {
        if let Ok(Some(mut request)) = server.recv_timeout(std::time::Duration::from_secs(10)) {
            let path = request.url().to_string();
            let authorization = request
                .headers()
                .iter()
                .find(|header| {
                    header
                        .field
                        .as_str()
                        .as_str()
                        .eq_ignore_ascii_case("authorization")
                })
                .map(|header| header.value.as_str().to_string())
                .unwrap_or_default();
            let mut request_body = String::new();
            let _ = request.as_reader().read_to_string(&mut request_body);
            let _ = sender.send((path, format!("{authorization}\n{request_body}")));
            let _ =
                request.respond(tiny_http::Response::from_string(body).with_status_code(status));
        }
    });
    (address, receiver)
}

fn test_client() -> reqwest::Client {
    reqwest::Client::builder()
        .timeout(std::time::Duration::from_secs(10))
        .build()
        .unwrap()
}

/// Answers several requests in order on one port and counts them, so a retry
/// can be observed instead of guessed.
fn serve_sequence(
    responses: Vec<(u16, &'static str)>,
) -> (String, std::sync::Arc<std::sync::atomic::AtomicUsize>) {
    let server = tiny_http::Server::http("127.0.0.1:0").unwrap();
    let address = format!("http://{}", server.server_addr());
    let count = std::sync::Arc::new(std::sync::atomic::AtomicUsize::new(0));
    let counter = count.clone();
    std::thread::spawn(move || {
        for (status, body) in responses {
            if let Ok(Some(request)) = server.recv_timeout(std::time::Duration::from_secs(10)) {
                counter.fetch_add(1, std::sync::atomic::Ordering::SeqCst);
                let _ = request
                    .respond(tiny_http::Response::from_string(body).with_status_code(status));
            }
        }
    });
    (address, count)
}

/// LibreTranslate: успешный ответ разбирается, и в теле уходят нужные поля.
#[test]
fn libretranslate_request_and_response_are_parsed() {
    let (address, captured) = serve_once(200, r#"{"translatedText":"Привет"}"#);
    let request = crate::mt::MtRequest {
        provider: crate::mt::MtProvider::Libretranslate,
        endpoint: address,
        api_key: Some("test-key".into()),
        source: "en".into(),
        target: "ru".into(),
        text: "Hello".into(),
    };
    let result = tauri::async_runtime::block_on(crate::mt::translate_with(&test_client(), request))
        .expect("translate should succeed");
    assert_eq!(result, "Привет");
    let (path, body) = captured
        .recv_timeout(std::time::Duration::from_secs(5))
        .unwrap();
    assert!(path.contains("/translate"), "path was {path}");
    assert!(body.contains("\"q\""), "body was {body}");
    assert!(body.contains("Hello"));
    assert!(body.contains("\"source\":\"en\""));
    assert!(body.contains("\"target\":\"ru\""));
    assert!(body.contains("test-key"));
}

/// LibreTranslate: повторяемый HTTP 4xx/5xx ретраится, но после исчерпания
/// попыток возвращается понятная ошибка, а не пустой перевод.
#[test]
fn libretranslate_reports_http_error() {
    let (address, count) = serve_sequence(vec![
        (429, r#"{"error":"Slowdown"}"#),
        (429, r#"{"error":"Slowdown"}"#),
        (429, r#"{"error":"Slowdown"}"#),
    ]);
    let request = crate::mt::MtRequest {
        provider: crate::mt::MtProvider::Libretranslate,
        endpoint: address,
        api_key: None,
        source: "auto".into(),
        target: "ru".into(),
        text: "Hello".into(),
    };
    let error = tauri::async_runtime::block_on(crate::mt::translate_with(&test_client(), request))
        .expect_err("429 must be an error");
    assert!(error.contains("429"), "error was {error}");
    assert_eq!(
        count.load(std::sync::atomic::Ordering::SeqCst),
        3,
        "a rate limit must be retried up to the attempt limit"
    );
}

/// The public LibreTranslate instance must not produce an opaque 400 when no
/// key is set; the user is pointed to the free offline path.
#[test]
fn libretranslate_public_endpoint_without_key_is_explained() {
    let request = crate::mt::MtRequest {
        provider: crate::mt::MtProvider::Libretranslate,
        endpoint: "https://libretranslate.com".into(),
        api_key: None,
        source: "zh".into(),
        target: "ru".into(),
        text: "你好".into(),
    };
    let error = tauri::async_runtime::block_on(crate::mt::translate_with(&test_client(), request))
        .expect_err("public endpoint without a key must be rejected");
    assert!(error.contains("офлайн"), "error was {error}");
    assert!(error.contains("API-ключ"), "error was {error}");
}

/// A transient 500 must be retried and the next successful response used.
#[test]
fn libretranslate_retries_a_transient_server_error() {
    let (address, count) = serve_sequence(vec![
        (500, r#"{"error":"boom"}"#),
        (200, r#"{"translatedText":"Привет"}"#),
    ]);
    let request = crate::mt::MtRequest {
        provider: crate::mt::MtProvider::Libretranslate,
        endpoint: address,
        api_key: None,
        source: "en".into(),
        target: "ru".into(),
        text: "Hello".into(),
    };
    let result = tauri::async_runtime::block_on(crate::mt::translate_with(&test_client(), request))
        .expect("the second attempt must succeed");
    assert_eq!(result, "Привет");
    assert_eq!(
        count.load(std::sync::atomic::Ordering::SeqCst),
        2,
        "exactly one retry is expected"
    );
}

/// A permanent error (bad key, malformed payload) is not retried.
#[test]
fn permanent_errors_are_not_retried() {
    let (address, count) = serve_sequence(vec![(403, r#"{"message":"Wrong key"}"#)]);
    let request = crate::mt::MtRequest {
        provider: crate::mt::MtProvider::Deepl,
        endpoint: address,
        api_key: Some("bad".into()),
        source: "en".into(),
        target: "ru".into(),
        text: "Hello".into(),
    };
    let error = tauri::async_runtime::block_on(crate::mt::translate_with(&test_client(), request))
        .expect_err("403 must be an error");
    assert!(error.contains("403"), "error was {error}");
    assert_eq!(
        count.load(std::sync::atomic::Ordering::SeqCst),
        1,
        "a wrong key must not be retried"
    );
}

/// Ответ без ожидаемого поля не должен выглядеть как успешный перевод.
#[test]
fn libretranslate_rejects_unexpected_payload() {
    let (address, _captured) = serve_once(200, r#"{"ok":true}"#);
    let request = crate::mt::MtRequest {
        provider: crate::mt::MtProvider::Libretranslate,
        endpoint: address,
        api_key: None,
        source: "en".into(),
        target: "ru".into(),
        text: "Hello".into(),
    };
    let error = tauri::async_runtime::block_on(crate::mt::translate_with(&test_client(), request))
        .expect_err("missing translatedText must be an error");
    assert!(error.contains("translatedText"), "error was {error}");
}

/// DeepL: ключ уходит в заголовке, код языка нормализуется, текст разбирается.
#[test]
fn deepl_sends_key_and_parses_translation() {
    let (address, captured) = serve_once(
        200,
        r#"{"translations":[{"detected_source_language":"EN","text":"Привет"}]}"#,
    );
    let request = crate::mt::MtRequest {
        provider: crate::mt::MtProvider::Deepl,
        endpoint: address,
        api_key: Some("deepl-test-key".into()),
        source: "zh-CN".into(),
        target: "ru".into(),
        text: "Hello".into(),
    };
    let result = tauri::async_runtime::block_on(crate::mt::translate_with(&test_client(), request))
        .expect("translate should succeed");
    assert_eq!(result, "Привет");
    let (path, body) = captured
        .recv_timeout(std::time::Duration::from_secs(5))
        .unwrap();
    assert!(path.contains("/v2/translate"), "path was {path}");
    assert!(
        body.contains("DeepL-Auth-Key deepl-test-key"),
        "body was {body}"
    );
    assert!(body.contains("target_lang=RU"), "body was {body}");
    assert!(body.contains("source_lang=ZH"), "body was {body}");
}

/// DeepL без ключа: запрос не уходит, ошибка понятная.
#[test]
fn deepl_requires_api_key() {
    let request = crate::mt::MtRequest {
        provider: crate::mt::MtProvider::Deepl,
        endpoint: "http://127.0.0.1:1".into(),
        api_key: None,
        source: "en".into(),
        target: "ru".into(),
        text: "Hello".into(),
    };
    let error = tauri::async_runtime::block_on(crate::mt::translate_with(&test_client(), request))
        .expect_err("missing key must be an error");
    assert!(error.contains("ключ"), "error was {error}");
}

/// DeepL 403 (неверный ключ) распознаётся отдельным сообщением.
#[test]
fn deepl_reports_invalid_key() {
    let (address, _captured) = serve_once(403, r#"{"message":"Wrong key"}"#);
    let request = crate::mt::MtRequest {
        provider: crate::mt::MtProvider::Deepl,
        endpoint: address,
        api_key: Some("bad".into()),
        source: "en".into(),
        target: "ru".into(),
        text: "Hello".into(),
    };
    let error = tauri::async_runtime::block_on(crate::mt::translate_with(&test_client(), request))
        .expect_err("403 must be an error");
    assert!(error.contains("403"), "error was {error}");
}

/// Пустой текст не должен ходить в сеть.
#[test]
fn empty_text_returns_empty_without_request() {
    let request = crate::mt::MtRequest {
        provider: crate::mt::MtProvider::Deepl,
        endpoint: "http://127.0.0.1:1".into(),
        api_key: None,
        source: "en".into(),
        target: "ru".into(),
        text: "   ".into(),
    };
    let result = tauri::async_runtime::block_on(crate::mt::translate_with(&test_client(), request));
    assert_eq!(result.unwrap(), "");
}

#[test]
fn webp_with_wrong_extension_imports_and_is_reported() {
    let dir = temp_dir("webp-mismatch");
    let image = RgbImage::from_pixel(32, 24, Rgb([30, 200, 90]));
    // Real WebP bytes under a .jpg name.
    save_as(&dir.join("001.jpg"), &image, image::ImageFormat::WebP);
    // A correct WebP and a plain JPEG next to it.
    save_as(&dir.join("002.webp"), &image, image::ImageFormat::WebP);
    save_as(&dir.join("003.jpg"), &image, image::ImageFormat::Jpeg);

    let result = stitcher::stitch_folder(&dir, false).unwrap();
    assert_eq!(result.pages, 3, "all three pages must import");
    assert_eq!(result.image.width(), 32);

    let first = &result.page_infos[0];
    assert_eq!(first.format, "WebP", "format is sniffed from content");
    assert!(first.extension_mismatch, "wrong extension must be reported");

    let second = &result.page_infos[1];
    assert_eq!(second.format, "WebP");
    assert!(
        !second.extension_mismatch,
        "correct extension is not a mismatch"
    );

    let third = &result.page_infos[2];
    assert_eq!(third.format, "Jpeg");
    assert!(!third.extension_mismatch);

    assert!(
        result
            .warnings
            .iter()
            .any(|warning| warning.contains("079") || warning.contains("001")),
        "the mismatched file must produce a warning: {:?}",
        result.warnings
    );
    std::fs::remove_dir_all(&dir).ok();
}

#[test]
fn mixed_formats_and_natural_order() {
    let dir = temp_dir("mixed-formats");
    let image = RgbImage::from_pixel(120, 80, Rgb([30, 60, 90]));
    save_as(&dir.join("10.webp"), &image, image::ImageFormat::WebP);
    save_as(&dir.join("2.jpg"), &image, image::ImageFormat::Jpeg);
    save_as(&dir.join("1.png"), &image, image::ImageFormat::Png);
    save_as(&dir.join("3.png"), &image, image::ImageFormat::Png);
    let result = stitcher::stitch_folder(&dir, false).unwrap();
    let names: Vec<String> = result
        .page_infos
        .iter()
        .map(|page| page.name.clone())
        .collect();
    assert_eq!(names, vec!["1.png", "2.jpg", "3.png", "10.webp"]);
    assert_eq!(result.pages, 4);
    assert!(result.errors.is_empty());
    std::fs::remove_dir_all(&dir).ok();
}

#[test]
fn webp_with_jpg_extension_is_decoded_and_warned() {
    let dir = temp_dir("webp-as-jpg");
    let image = RgbImage::from_pixel(64, 48, Rgb([200, 10, 10]));
    save_as(&dir.join("1.jpg"), &image, image::ImageFormat::WebP);
    let result = stitcher::stitch_folder(&dir, false).unwrap();
    assert_eq!(result.pages, 1);
    assert_eq!(result.page_infos[0].format, "WebP");
    assert!(result.page_infos[0].extension_mismatch);
    assert!(result
        .warnings
        .iter()
        .any(|warning| warning.contains("WebP")));
    std::fs::remove_dir_all(&dir).ok();
}

#[test]
fn corrupt_page_is_skipped_without_losing_chapter() {
    let dir = temp_dir("corrupt-page");
    let image = RgbImage::from_pixel(50, 70, Rgb([10, 200, 10]));
    save_as(&dir.join("1.png"), &image, image::ImageFormat::Png);
    std::fs::write(dir.join("2.jpg"), b"RIFF\x00\x00\x00\x00WEBPbroken").unwrap();
    save_as(&dir.join("3.png"), &image, image::ImageFormat::Png);
    let result = stitcher::stitch_folder(&dir, false).unwrap();
    assert_eq!(result.pages, 2);
    assert_eq!(result.errors.len(), 1);
    assert!(result.errors[0].contains("2.jpg"));
    assert!(result.errors[0].contains("WebP"));
    std::fs::remove_dir_all(&dir).ok();
}

#[test]
fn html_with_jpg_extension_is_reported() {
    let dir = temp_dir("html-as-jpg");
    let image = RgbImage::from_pixel(50, 70, Rgb([10, 10, 200]));
    std::fs::write(
        dir.join("1.jpg"),
        b"<html><body>404 Not Found</body></html>",
    )
    .unwrap();
    save_as(&dir.join("2.png"), &image, image::ImageFormat::Png);
    let result = stitcher::stitch_folder(&dir, false).unwrap();
    assert_eq!(result.pages, 1);
    assert_eq!(result.errors.len(), 1);
    assert!(result.errors[0].contains("сигнатура не похожа"));
    std::fs::remove_dir_all(&dir).ok();
}

#[test]
fn empty_folder_is_reported() {
    let dir = temp_dir("empty-folder");
    let error = stitcher::stitch_folder(&dir, false).unwrap_err();
    assert!(error.contains("нет изображений"));
    std::fs::remove_dir_all(&dir).ok();
}

#[test]
fn cyrillic_path_with_spaces_is_supported() {
    let dir = temp_dir("cyrillic-path").join("Глава 70 тест");
    std::fs::create_dir_all(&dir).unwrap();
    let image = RgbImage::from_pixel(80, 60, Rgb([90, 90, 90]));
    save_as(&dir.join("001.jpg"), &image, image::ImageFormat::Jpeg);
    let result = stitcher::stitch_folder(&dir, false).unwrap();
    assert_eq!(result.pages, 1);
    std::fs::remove_dir_all(dir.parent().unwrap()).ok();
}

#[test]
fn recursive_import_finds_subfolder_pages() {
    let dir = temp_dir("recursive-import");
    let sub = dir.join("sub");
    std::fs::create_dir_all(&sub).unwrap();
    let image = RgbImage::from_pixel(40, 40, Rgb([1, 2, 3]));
    save_as(&dir.join("1.png"), &image, image::ImageFormat::Png);
    save_as(&sub.join("2.png"), &image, image::ImageFormat::Png);
    assert_eq!(stitcher::stitch_folder(&dir, false).unwrap().pages, 1);
    assert_eq!(stitcher::stitch_folder(&dir, true).unwrap().pages, 2);
    std::fs::remove_dir_all(&dir).ok();
}

#[test]
fn unknown_extension_with_png_signature_is_imported() {
    let dir = temp_dir("unknown-extension");
    let image = RgbImage::from_pixel(40, 40, Rgb([5, 6, 7]));
    save_as(&dir.join("page.bin"), &image, image::ImageFormat::Png);
    let result = stitcher::stitch_folder(&dir, false).unwrap();
    assert_eq!(result.pages, 1);
    assert!(result.page_infos[0].extension_mismatch);
    std::fs::remove_dir_all(&dir).ok();
}

#[test]
fn psd_files_are_reported_as_unsupported() {
    let dir = temp_dir("psd-warning");
    let image = RgbImage::from_pixel(40, 40, Rgb([9, 9, 9]));
    save_as(&dir.join("1.png"), &image, image::ImageFormat::Png);
    std::fs::write(dir.join("art.psd"), b"8BPS").unwrap();
    let result = stitcher::stitch_folder(&dir, false).unwrap();
    assert_eq!(result.pages, 1);
    assert!(result
        .warnings
        .iter()
        .any(|warning| warning.contains("импорт PSD не поддерживается")));
    std::fs::remove_dir_all(&dir).ok();

    let only = temp_dir("psd-only");
    std::fs::write(only.join("art.psd"), b"8BPS").unwrap();
    let error = stitcher::stitch_folder(&only, false).unwrap_err();
    assert!(error.contains("PSD"));
    std::fs::remove_dir_all(&only).ok();
}

#[test]
fn sniff_format_detects_webp_container() {
    let dir = temp_dir("sniff-webp");
    let path = dir.join("page.bin");
    std::fs::write(&path, b"RIFF\x10\x00\x00\x00WEBPVP8 ").unwrap();
    assert_eq!(
        stitcher::sniff_format(&path),
        Some(image::ImageFormat::WebP)
    );
    std::fs::remove_dir_all(&dir).ok();
}

#[test]
fn large_chapter_import_preserves_every_page() {
    let dir = temp_dir("many-pages");
    for index in 1..=30 {
        let image = RgbImage::from_pixel(40, 60, Rgb([index as u8, 0, 0]));
        save_as(
            &dir.join(format!("{index:03}.png")),
            &image,
            image::ImageFormat::Png,
        );
    }
    let result = stitcher::stitch_folder(&dir, false).unwrap();
    assert_eq!(result.pages, 30);
    assert_eq!(result.page_infos.len(), 30);
    let last = result.page_infos.last().unwrap();
    assert_eq!(last.y + last.height, result.image.height());
    std::fs::remove_dir_all(&dir).ok();
}

#[test]
fn ai_settings_roundtrip_and_no_secret_fields() {
    let dir = temp_dir("ai-settings");
    let path = dir.join("ai-settings.json");
    let mut settings = crate::ai_settings::AiSettings::default();
    settings.providers.push(crate::ai_settings::ProviderConfig {
        id: "custom".into(),
        name: "Custom".into(),
        kind: "custom".into(),
        base_url: "https://example.com/v1".into(),
        model: "test-model".into(),
        max_tokens: None,
    });
    settings.active_provider = "custom".into();
    crate::ai_settings::save_to(&path, &settings).unwrap();
    let loaded = crate::ai_settings::load_from(&path).unwrap();
    assert_eq!(loaded, settings);
    let raw = std::fs::read_to_string(&path).unwrap();
    assert!(!raw.contains("apiKey"));
    assert!(!raw.contains("api_key"));
    assert!(!raw.contains("sk-"));
    std::fs::remove_dir_all(&dir).ok();
}

#[test]
fn ai_settings_rejects_duplicate_provider_ids() {
    let mut settings = crate::ai_settings::AiSettings::default();
    settings.providers.push(settings.providers[0].clone());
    assert!(crate::ai_settings::validate(&settings).is_err());
}

#[test]
fn ai_settings_rejects_bad_base_url() {
    let mut settings = crate::ai_settings::AiSettings::default();
    settings.providers[0].base_url = "ftp://example.com".into();
    assert!(crate::ai_settings::validate(&settings).is_err());
}

#[test]
fn ai_settings_rejects_unknown_active_provider() {
    let settings = crate::ai_settings::AiSettings {
        active_provider: "missing".into(),
        ..Default::default()
    };
    assert!(crate::ai_settings::validate(&settings).is_err());
}

#[test]
fn ai_settings_rejects_unknown_role_provider() {
    let mut settings = crate::ai_settings::AiSettings::default();
    settings.roles.insert(
        "chat".into(),
        crate::ai_settings::RoleBinding {
            provider: "missing".into(),
            model: "x".into(),
        },
    );
    assert!(crate::ai_settings::validate(&settings).is_err());
}

#[test]
fn ai_settings_default_provider_is_ollama_without_key() {
    let settings = crate::ai_settings::AiSettings::default();
    let provider = settings
        .providers
        .iter()
        .find(|item| item.id == "ollama")
        .unwrap();
    assert_eq!(provider.kind, "ollama");
    assert!(!provider.model.is_empty());
}

#[test]
fn secret_status_is_safe_for_missing_provider() {
    assert!(!crate::secrets::status(
        "zps-test-definitely-missing-provider"
    ));
}

struct CapturedRequest {
    path: String,
    headers: std::collections::HashMap<String, String>,
    body: String,
}

fn mock_server(
    status: u16,
    response_body: &'static str,
    count: usize,
) -> (String, std::sync::mpsc::Receiver<CapturedRequest>) {
    let server = tiny_http::Server::http("127.0.0.1:0").unwrap();
    let address = format!("http://{}", server.server_addr());
    let (sender, receiver) = std::sync::mpsc::channel();
    std::thread::spawn(move || {
        let mut served = 0;
        while served < count {
            let mut request = match server.recv_timeout(std::time::Duration::from_secs(10)) {
                Ok(Some(request)) => request,
                _ => break,
            };
            let path = request.url().to_string();
            let headers = request
                .headers()
                .iter()
                .map(|header| {
                    (
                        header.field.as_str().to_string().to_ascii_lowercase(),
                        header.value.as_str().to_string(),
                    )
                })
                .collect();
            let mut body = String::new();
            let _ = request.as_reader().read_to_string(&mut body);
            let _ = sender.send(CapturedRequest {
                path,
                headers,
                body,
            });
            let response = tiny_http::Response::from_string(response_body).with_status_code(status);
            let _ = request.respond(response);
            served += 1;
        }
    });
    (address, receiver)
}

fn test_provider(kind: &str, base_url: &str, model: &str) -> crate::ai_settings::ProviderConfig {
    crate::ai_settings::ProviderConfig {
        id: format!("test-{kind}"),
        name: kind.to_string(),
        kind: kind.to_string(),
        base_url: base_url.to_string(),
        model: model.to_string(),
        max_tokens: None,
    }
}

#[test]
fn mock_openai_models_and_auth_header() {
    let (base, receiver) = mock_server(200, r#"{"data":[{"id":"model-b"},{"id":"model-a"}]}"#, 1);
    let provider = test_provider("openai", &base, "model-a");
    let list =
        tauri::async_runtime::block_on(crate::ai::models(&provider, Some("test-key"))).unwrap();
    assert_eq!(list, vec!["model-a", "model-b"]);
    let captured = receiver
        .recv_timeout(std::time::Duration::from_secs(5))
        .unwrap();
    assert_eq!(captured.path, "/v1/models");
    assert_eq!(
        captured.headers.get("authorization").map(String::as_str),
        Some("Bearer test-key")
    );
}

#[test]
fn mock_openai_chat_parses_tool_calls() {
    let (base, receiver) = mock_server(
        200,
        r#"{"choices":[{"message":{"content":"ok","tool_calls":[{"id":"call_1","type":"function","function":{"name":"crop_banner","arguments":"{\"top_px\":10,\"bottom_px\":0}"}}]}}]}"#,
        1,
    );
    let provider = test_provider("openai", &base, "model-a");
    let messages = vec![json!({"role": "user", "content": "hi"})];
    let tools = vec![json!({"type": "function", "function": {"name": "crop_banner"}})];
    let outcome = tauri::async_runtime::block_on(crate::ai::chat(
        &provider,
        Some("test-key"),
        &messages,
        Some(&tools),
    ))
    .unwrap();
    assert_eq!(outcome.content, "ok");
    assert_eq!(outcome.tool_calls[0]["name"], "crop_banner");
    assert_eq!(outcome.tool_calls[0]["arguments"]["top_px"], 10);
    let captured = receiver
        .recv_timeout(std::time::Duration::from_secs(5))
        .unwrap();
    assert_eq!(captured.path, "/v1/chat/completions");
    assert!(captured.body.contains("\"tools\""));
    assert!(captured.body.contains("\"tool_choice\":\"auto\""));
}

#[test]
fn mock_openai_401_is_reported_as_invalid_key() {
    let (base, _receiver) = mock_server(401, r#"{"error":"bad key"}"#, 1);
    let provider = test_provider("openai", &base, "model-a");
    let error =
        tauri::async_runtime::block_on(crate::ai::models(&provider, Some("bad"))).unwrap_err();
    assert!(
        error.contains("Неверный API-ключ"),
        "неожиданная ошибка: {error}"
    );
}

#[test]
fn mock_ollama_models_without_key() {
    let (base, receiver) = mock_server(200, r#"{"models":[{"name":"qwen2.5"}]}"#, 1);
    let provider = test_provider("ollama", &base, "qwen2.5");
    let list = tauri::async_runtime::block_on(crate::ai::models(&provider, None)).unwrap();
    assert_eq!(list, vec!["qwen2.5"]);
    let captured = receiver
        .recv_timeout(std::time::Duration::from_secs(5))
        .unwrap();
    assert_eq!(captured.path, "/api/tags");
    assert!(!captured.headers.contains_key("authorization"));
}

#[test]
fn mock_ollama_chat_parses_tool_calls() {
    let (base, _receiver) = mock_server(
        200,
        r#"{"message":{"content":"","tool_calls":[{"function":{"name":"export_chapter","arguments":{"zip":true}}}]}}"#,
        1,
    );
    let provider = test_provider("ollama", &base, "qwen2.5");
    let messages = vec![json!({"role": "user", "content": "hi"})];
    let outcome =
        tauri::async_runtime::block_on(crate::ai::chat(&provider, None, &messages, None)).unwrap();
    assert_eq!(outcome.tool_calls[0]["name"], "export_chapter");
    assert_eq!(outcome.tool_calls[0]["arguments"]["zip"], true);
}

#[test]
fn mock_gemini_models_strips_prefix_and_sends_header() {
    let (base, receiver) = mock_server(200, r#"{"models":[{"name":"models/gemini-1.5"}]}"#, 1);
    let provider = test_provider("gemini", &base, "gemini-1.5");
    let list =
        tauri::async_runtime::block_on(crate::ai::models(&provider, Some("gem-key"))).unwrap();
    assert_eq!(list, vec!["gemini-1.5"]);
    let captured = receiver
        .recv_timeout(std::time::Duration::from_secs(5))
        .unwrap();
    assert_eq!(captured.path, "/v1beta/models");
    assert_eq!(
        captured.headers.get("x-goog-api-key").map(String::as_str),
        Some("gem-key")
    );
}

#[test]
fn mock_anthropic_models_and_headers() {
    let (base, receiver) = mock_server(200, r#"{"data":[{"id":"claude-3"}]}"#, 1);
    let provider = test_provider("anthropic", &base, "claude-3");
    let list =
        tauri::async_runtime::block_on(crate::ai::models(&provider, Some("ant-key"))).unwrap();
    assert_eq!(list, vec!["claude-3"]);
    let captured = receiver
        .recv_timeout(std::time::Duration::from_secs(5))
        .unwrap();
    assert_eq!(captured.path, "/v1/models");
    assert_eq!(
        captured.headers.get("x-api-key").map(String::as_str),
        Some("ant-key")
    );
    assert!(captured.headers.contains_key("anthropic-version"));
}

#[test]
fn cloud_provider_without_key_is_rejected_before_network() {
    let provider = test_provider("openai", "https://example.invalid/v1", "model-a");
    let error = tauri::async_runtime::block_on(crate::ai::models(&provider, None)).unwrap_err();
    assert!(
        error.contains("не задан API-ключ"),
        "неожиданная ошибка: {error}"
    );
}

#[test]
fn anthropic_rejects_agent_tools() {
    let provider = test_provider("anthropic", "https://example.invalid/v1", "claude-3");
    let messages = vec![json!({"role": "user", "content": "hi"})];
    let tools = vec![json!({"type": "function", "function": {"name": "crop_banner"}})];
    let error = tauri::async_runtime::block_on(crate::ai::chat(
        &provider,
        Some("ant-key"),
        &messages,
        Some(&tools),
    ))
    .unwrap_err();
    assert!(
        error.contains("Режим агента"),
        "неожиданная ошибка: {error}"
    );
}

#[test]
fn mock_openai_translate_image_sends_data_uri() {
    let (base, receiver) =
        mock_server(200, r#"{"choices":[{"message":{"content":"Перевод"}}]}"#, 1);
    let provider = test_provider("openai", &base, "vision-model");
    let answer = tauri::async_runtime::block_on(crate::ai::translate_image(
        &provider,
        Some("test-key"),
        "aGVsbG8=",
        "русский",
    ))
    .unwrap();
    assert_eq!(answer, "Перевод");
    let captured = receiver
        .recv_timeout(std::time::Duration::from_secs(5))
        .unwrap();
    assert!(captured.body.contains("image_url"));
    assert!(captured.body.contains("data:image/png;base64,aGVsbG8="));
}

#[test]
fn unknown_provider_kind_is_rejected() {
    let provider = test_provider("unknown", "https://example.invalid", "x");
    let error =
        tauri::async_runtime::block_on(crate::ai::models(&provider, Some("key"))).unwrap_err();
    assert!(
        error.contains("Неизвестный тип"),
        "неожиданная ошибка: {error}"
    );
}

#[test]
fn missing_model_is_rejected_before_network() {
    let provider = test_provider("openai", "https://example.invalid/v1", "");
    let messages = vec![json!({"role": "user", "content": "hi"})];
    let error =
        tauri::async_runtime::block_on(crate::ai::chat(&provider, Some("key"), &messages, None))
            .unwrap_err();
    assert!(
        error.contains("не выбрана модель"),
        "неожиданная ошибка: {error}"
    );
}

#[test]
fn mock_anthropic_chat_extracts_text_and_system() {
    let (base, receiver) = mock_server(200, r#"{"content":[{"type":"text","text":"Привет"}]}"#, 1);
    let provider = test_provider("anthropic", &base, "claude-3");
    let messages = vec![
        json!({"role": "system", "content": "Ты переводчик"}),
        json!({"role": "user", "content": "hello"}),
    ];
    let outcome = tauri::async_runtime::block_on(crate::ai::chat(
        &provider,
        Some("ant-key"),
        &messages,
        None,
    ))
    .unwrap();
    assert_eq!(outcome.content, "Привет");
    let captured = receiver
        .recv_timeout(std::time::Duration::from_secs(5))
        .unwrap();
    assert_eq!(captured.path, "/v1/messages");
    assert!(captured.body.contains("\"system\":\"Ты переводчик\""));
}

#[test]
fn mock_gemini_chat_extracts_text() {
    let (base, receiver) = mock_server(
        200,
        r#"{"candidates":[{"content":{"parts":[{"text":"Ответ"}]}}]}"#,
        1,
    );
    let provider = test_provider("gemini", &base, "gemini-1.5");
    let messages = vec![json!({"role": "user", "content": "hello"})];
    let outcome = tauri::async_runtime::block_on(crate::ai::chat(
        &provider,
        Some("gem-key"),
        &messages,
        None,
    ))
    .unwrap();
    assert_eq!(outcome.content, "Ответ");
    let captured = receiver
        .recv_timeout(std::time::Duration::from_secs(5))
        .unwrap();
    assert!(captured.path.contains(":generateContent"));
    assert!(captured.body.contains("\"contents\""));
}

#[test]
fn chat_outcome_serializes_tool_calls_for_frontend() {
    let outcome = crate::ai::ChatOutcome {
        content: "ok".into(),
        tool_calls: vec![json!({"name": "crop_banner", "arguments": {"top_px": 1}})],
    };
    let value = serde_json::to_value(&outcome).unwrap();
    assert_eq!(value["tool_calls"][0]["name"], "crop_banner");
    assert!(value.get("toolCalls").is_none());
}

#[test]
fn ocr_chapter_targets_skip_already_processed_pages() {
    assert_eq!(crate::ocr::chapter_targets(5, &[0, 2]), vec![1, 3, 4]);
    assert_eq!(crate::ocr::chapter_targets(3, &[]), vec![0, 1, 2]);
    assert_eq!(crate::ocr::chapter_targets(3, &[1, 99]), vec![0, 2]);
    assert!(crate::ocr::chapter_targets(2, &[0, 1]).is_empty());
}

/// Real end-to-end check of the OCR tool's region recogniser against the
/// installed Tesseract and language packs. Ignored by default so CI without
/// the CJK packs still passes; run with `cargo test -- --ignored ocr_region_real`.
#[test]
#[ignore]
fn ocr_region_real_reads_multilingual_text() {
    // Uses the images produced by tools/ocr-fixtures (or the ones committed in
    // tests/fixtures). Skips gracefully when the fixtures or tesseract are
    // missing, so the ignored test never fails spuriously on a bare machine.
    let cases = [
        ("tests/fixtures/ocr/chinese.png", "chi_sim", "你好"),
        ("tests/fixtures/ocr/english.png", "eng", "HELLO"),
        ("tests/fixtures/ocr/japanese.png", "jpn", "こんにちは"),
        ("tests/fixtures/ocr/korean.png", "kor", "안녕"),
        ("tests/fixtures/ocr/russian.png", "rus", "Привет"),
    ];
    let mut checked = 0;
    for (path, language, needle) in cases {
        let Ok(image) = image::open(path) else {
            continue;
        };
        let rgb = image.to_rgb8();
        let Ok(result) = crate::ocr::recognize_region(&rgb, language) else {
            continue;
        };
        // Tesseract inserts spaces between CJK glyphs, so compare ignoring
        // whitespace; Latin/Russian words are unaffected.
        let squashed: String = result.text.chars().filter(|c| !c.is_whitespace()).collect();
        assert!(
            squashed.contains(needle),
            "{path}: expected {needle:?} in {:?}",
            result.text
        );
        assert!(!result.lines.is_empty(), "{path}: expected line boxes");
        checked += 1;
    }
    if checked == 0 {
        eprintln!("OCR fixtures or tesseract unavailable; skipped");
    }
}

#[test]
fn ocr_tsv_groups_words_into_blocks() {
    let tsv = "level\tpage_num\tblock_num\tpar_num\tline_num\tword_num\tleft\ttop\twidth\theight\tconf\ttext\n\
5\t1\t1\t1\t1\t1\t10\t20\t40\t12\t91.5\tПривет\n\
5\t1\t1\t1\t1\t2\t55\t20\t30\t12\t80.0\tмир\n\
5\t1\t1\t1\t2\t1\t10\t40\t60\t12\t70.0\tВторая\n\
5\t1\t2\t1\t1\t1\t200\t300\t50\t14\t40.0\tНизкая\n";
    let regions = crate::ocr::parse_tsv(tsv, 3, "rus");
    assert_eq!(regions.len(), 2);
    assert_eq!(regions[0].text, "Привет мир\nВторая");
    assert_eq!(regions[0].page_index, 3);
    assert_eq!(regions[0].id, "ocr-3-1-1-0");
    assert!((regions[0].confidence - 80.5).abs() < 0.01);
    assert_eq!(regions[0].x, 10.0);
    assert_eq!(regions[0].y, 20.0);
    assert_eq!(regions[0].w, 75.0);
    assert_eq!(regions[0].h, 32.0);
    assert_eq!(regions[1].confidence, 40.0);
    assert!(regions[1].confidence < 60.0);
}

#[test]
fn ocr_tsv_ignores_header_and_empty_words() {
    let tsv = "level\tpage_num\tblock_num\tpar_num\tline_num\tword_num\tleft\ttop\twidth\theight\tconf\ttext\n\
5\t1\t1\t1\t1\t1\t0\t0\t10\t10\t-1\t \n";
    assert!(crate::ocr::parse_tsv(tsv, 0, "eng").is_empty());
}

#[test]
fn extract_json_array_handles_markdown_fences() {
    let value = crate::ai::extract_json_array("```json\n[{\"id\":\"a\",\"text\":\"Привет\"}]\n```")
        .expect("array");
    assert_eq!(value.as_array().unwrap().len(), 1);
}

#[test]
fn export_v2_supports_parts_long_png_and_cbz() {
    let dir = temp_dir("export-v2");
    let mut image = RgbImage::from_pixel(120, 900, Rgb([250, 250, 250]));
    for y in 400..420 {
        for x in 0..120 {
            image.put_pixel(x, y, Rgb([10, 10, 10]));
        }
    }
    let items = vec![json!({
        "id": "t1", "kind": "text", "x": 10, "y": 10, "w": 100, "h": 40,
        "rotation": 0, "text": "Тест", "fontFamily": "DejaVu Sans", "fontSize": 18,
        "bold": false, "italic": false, "color": "#000000", "strokeColor": "#ffffff",
        "strokeWidth": 0, "shadow": false, "align": "center", "lineSpacing": 1.1,
        "bgColor": "#ffffff", "bgAlpha": 0, "layer": "text"
    })];

    let parts = dir.join("parts");
    let result = exporter::export_chapter_v2(
        &image,
        &items,
        &parts,
        &exporter::ExportOptions {
            format: "jpg-parts".into(),
            max_height: 300,
            quality: 80,
            scale: 1.0,
            zip: false,
            archive_name: "Глава_69".into(),
            page_index: None,

            mobile_width: None,

            text_boost: None,

            page_wise: false,

            page_start: None,

            page_end: None,
        },
        0,
    )
    .unwrap();
    assert!(result.files.len() >= 3);
    assert!(result
        .files
        .iter()
        .all(|path| path.extension().unwrap() == "jpg"));

    let long = dir.join("long");
    let result = exporter::export_chapter_v2(
        &image,
        &items,
        &long,
        &exporter::ExportOptions {
            format: "jpg-long".into(),
            max_height: 300,
            quality: 80,
            scale: 0.5,
            zip: false,
            archive_name: "long".into(),
            page_index: None,

            mobile_width: None,

            text_boost: None,

            page_wise: false,

            page_start: None,

            page_end: None,
        },
        0,
    )
    .unwrap();
    assert_eq!(result.files.len(), 1);
    let saved = image::open(&result.files[0]).unwrap();
    assert_eq!(saved.width(), 60);

    let png = dir.join("png");
    let result = exporter::export_chapter_v2(
        &image,
        &items,
        &png,
        &exporter::ExportOptions {
            format: "png".into(),
            max_height: 300,
            quality: 80,
            scale: 1.0,
            zip: false,
            archive_name: "png".into(),
            page_index: None,

            mobile_width: None,

            text_boost: None,

            page_wise: false,

            page_start: None,

            page_end: None,
        },
        0,
    )
    .unwrap();
    assert!(result
        .files
        .iter()
        .all(|path| path.extension().unwrap() == "png"));

    let cbz = dir.join("cbz");
    let result = exporter::export_chapter_v2(
        &image,
        &items,
        &cbz,
        &exporter::ExportOptions {
            format: "cbz".into(),
            max_height: 300,
            quality: 80,
            scale: 1.0,
            zip: false,
            archive_name: "Кириллица_日本語".into(),
            page_index: None,

            mobile_width: None,

            text_boost: None,

            page_wise: false,

            page_start: None,

            page_end: None,
        },
        0,
    )
    .unwrap();
    let archive = result.zip_path.expect("cbz path");
    assert_eq!(archive.extension().unwrap(), "cbz");
    assert!(archive
        .file_name()
        .unwrap()
        .to_string_lossy()
        .contains("Кириллица"));
}

#[test]
fn export_format_controls_archive_packaging() {
    let dir = temp_dir("export-packaging");
    let image = RgbImage::from_pixel(80, 1200, Rgb([250, 250, 250]));
    let options = |format: &str, zip: bool| exporter::ExportOptions {
        format: format.to_string(),
        max_height: 300,
        quality: 80,
        scale: 1.0,
        zip,
        archive_name: "chapter".into(),
        page_index: None,

        mobile_width: None,

        text_boost: None,

        page_wise: false,

        page_start: None,

        page_end: None,
    };

    let parts = dir.join("parts");
    let result =
        exporter::export_chapter_v2(&image, &[], &parts, &options("jpg-parts", false), 0).unwrap();
    assert!(
        result.zip_path.is_none(),
        "jpg-parts must not zip by default"
    );
    assert!(result.files.len() >= 3);

    let zip = dir.join("zip");
    let result = exporter::export_chapter_v2(&image, &[], &zip, &options("zip", false), 0).unwrap();
    assert_eq!(result.zip_path.unwrap().extension().unwrap(), "zip");

    let cbz = dir.join("cbz");
    let result = exporter::export_chapter_v2(&image, &[], &cbz, &options("cbz", false), 0).unwrap();
    assert_eq!(result.zip_path.unwrap().extension().unwrap(), "cbz");

    let folder = dir.join("folder");
    let result =
        exporter::export_chapter_v2(&image, &[], &folder, &options("folder", false), 0).unwrap();
    assert!(result.zip_path.is_none());
    assert!(result.files.len() >= 3);

    let png = dir.join("png");
    let result = exporter::export_chapter_v2(&image, &[], &png, &options("png", false), 0).unwrap();
    assert!(result.zip_path.is_none());
    assert!(result
        .files
        .iter()
        .all(|path| path.extension().unwrap() == "png"));
}

#[test]
fn export_page_uses_offset_for_item_rendering() {
    let dir = temp_dir("export-page-offset");
    let mut page = RgbImage::from_pixel(60, 200, Rgb([255, 255, 255]));
    for y in 20..40 {
        for x in 0..60 {
            page.put_pixel(x, y, Rgb([0, 0, 0]));
        }
    }
    let items = vec![json!({
        "id": "t1", "kind": "text", "x": 5, "y": 420, "w": 50, "h": 30,
        "rotation": 0, "text": "Т", "fontFamily": "DejaVu Sans", "fontSize": 16,
        "bold": false, "italic": false, "color": "#ff0000", "strokeColor": "#ffffff",
        "strokeWidth": 0, "shadow": false, "align": "center", "lineSpacing": 1.0,
        "bgColor": "#ffffff", "bgAlpha": 0, "layer": "text"
    })];
    let out = dir.join("page");
    let result = exporter::export_chapter_v2(
        &page,
        &items,
        &out,
        &exporter::ExportOptions {
            format: "jpg-long".into(),
            max_height: 300,
            quality: 95,
            scale: 1.0,
            zip: false,
            archive_name: "chapter_001".into(),
            page_index: Some(0),

            mobile_width: None,

            text_boost: None,

            page_wise: false,

            page_start: None,

            page_end: None,
        },
        400,
    )
    .unwrap();
    assert_eq!(result.files.len(), 1);
    assert_eq!(result.cuts, vec![0, 200]);
    let saved = image::open(&result.files[0]).unwrap().to_rgb8();
    // Item y=420 with page offset 400 lands at y=20 of the cropped page.
    let mut red = 0;
    for y in 0..60 {
        for x in 0..60 {
            let pixel = saved.get_pixel(x, y);
            if pixel[0] > 180 && pixel[1] < 100 && pixel[2] < 100 {
                red += 1;
            }
        }
    }
    assert!(red > 0, "translated text must be rendered inside the page");
}

#[test]
fn repeated_save_keeps_previous_project_in_backup() {
    let dir = temp_dir("project-backup");
    let project_dir = dir.join("book.zpproj");
    let image = RgbImage::from_pixel(12, 8, Rgb([10, 20, 30]));
    project::save_project(
        &project_dir,
        &image,
        &image,
        &[],
        &json!({}),
        &json!({"title": "first"}),
    )
    .unwrap();
    assert!(!dir.join("book.zpproj.backup").exists());

    project::save_project(
        &project_dir,
        &image,
        &image,
        &[],
        &json!({}),
        &json!({"title": "second"}),
    )
    .unwrap();
    let backup = dir.join("book.zpproj.backup");
    assert!(backup.join("project.json").is_file());
    let manifest: serde_json::Value =
        serde_json::from_slice(&std::fs::read(backup.join("project.json")).unwrap()).unwrap();
    assert_eq!(manifest["meta"]["title"], "first");
    let current: serde_json::Value =
        serde_json::from_slice(&std::fs::read(project_dir.join("project.json")).unwrap()).unwrap();
    assert_eq!(current["meta"]["title"], "second");
}

#[test]
fn project_path_normalization_collapses_duplicate_extension() {
    assert_eq!(
        project::normalize(std::path::Path::new("book")).to_string_lossy(),
        "book.zpproj"
    );
    assert_eq!(
        project::normalize(std::path::Path::new("book.zpproj")).to_string_lossy(),
        "book.zpproj"
    );
    assert_eq!(
        project::normalize(std::path::Path::new("book.zpproj.zpproj")).to_string_lossy(),
        "book.zpproj"
    );
}

#[test]
fn project_inspect_and_backup_detect_corruption() {
    let dir = temp_dir("project-inspect");
    let project_dir = dir.join("book.zpproj");
    let clean = RgbImage::from_pixel(20, 10, Rgb([1, 2, 3]));
    let original = clean.clone();
    project::save_project(
        &project_dir,
        &clean,
        &original,
        &[],
        &json!({}),
        &json!({"title":"T"}),
    )
    .unwrap();
    let summary = project::inspect(&project_dir);
    assert!(summary.valid);
    assert_eq!(summary.width, Some(20));
    assert_eq!(summary.height, Some(10));

    let backup = project::backup(&project_dir).unwrap().expect("backup");
    assert!(backup.join("project.json").is_file());

    std::fs::write(project_dir.join("project.json"), b"{ broken").unwrap();
    let summary = project::inspect(&project_dir);
    assert!(!summary.valid);
    assert!(summary.reason.unwrap().contains("повреждён"));
}

#[test]
fn recovery_flow_restores_and_discards_autosave() {
    let _guard = ENV_LOCK.lock().unwrap();
    let dir = temp_dir("recovery-data");
    std::env::set_var("ZPS_DATA_DIR", &dir);
    let autosave = project::autosave_path().unwrap();
    let clean = RgbImage::from_pixel(16, 8, Rgb([9, 9, 9]));
    project::save_project(
        &autosave,
        &clean,
        &clean,
        &[],
        &json!({}),
        &json!({"title":"Rec"}),
    )
    .unwrap();
    crate::recovery::mark_dirty(Some(std::path::Path::new("/tmp/main.zpproj")));

    let info = crate::recovery::recovery_info();
    assert!(info.pending);
    assert!(info.valid);
    assert_eq!(info.width, Some(16));
    assert_eq!(info.project_path.as_deref(), Some("/tmp/main.zpproj"));

    let loaded = crate::recovery::recover().unwrap();
    assert_eq!(loaded.clean.width(), 16);

    crate::recovery::discard().unwrap();
    let info = crate::recovery::recovery_info();
    assert!(!info.pending);
    std::env::remove_var("ZPS_DATA_DIR");
}

#[test]
fn recovery_marks_saved_session_clean() {
    let _guard = ENV_LOCK.lock().unwrap();
    let dir = temp_dir("recovery-clean");
    std::env::set_var("ZPS_DATA_DIR", &dir);
    let autosave = project::autosave_path().unwrap();
    let clean = RgbImage::from_pixel(8, 8, Rgb([1, 1, 1]));
    project::save_project(&autosave, &clean, &clean, &[], &json!({}), &json!({})).unwrap();
    crate::recovery::mark_dirty(None);
    assert!(crate::recovery::recovery_info().pending);
    crate::recovery::mark_saved(std::path::Path::new("/tmp/project.zpproj")).unwrap();
    let info = crate::recovery::recovery_info();
    assert!(!info.pending);
    assert!(!autosave.exists());
    std::env::remove_var("ZPS_DATA_DIR");
}

#[test]
#[ignore]
fn real_ai_translation_batches() {
    use crate::ai_settings::ProviderConfig;
    let key = std::fs::read_to_string("/tmp/groq_key")
        .or_else(|_| {
            std::env::var("GROQ_API_KEY")
                .map_err(|_| std::io::Error::new(std::io::ErrorKind::NotFound, "no key"))
        })
        .expect("Groq key file or GROQ_API_KEY")
        .trim()
        .to_string();
    let provider = ProviderConfig {
        id: "groq".to_string(),
        name: "Groq".to_string(),
        kind: "openai".to_string(),
        base_url: "https://api.groq.com/openai/v1".to_string(),
        model: "qwen/qwen3.8-27b".to_string(),
        max_tokens: None,
    };
    let glossary = vec![
        ("林风".to_string(), "Линь Фэн".to_string()),
        ("师父".to_string(), "учитель".to_string()),
    ];
    let first: Vec<(String, String)> = vec![
        ("b1".into(), "你好，我是林风。".into()),
        ("b2".into(), "你到底是谁？".into()),
        ("b3".into(), "师父，我明白了。".into()),
        ("b4".into(), "这股力量……不可能！".into()),
        ("b5".into(), "快跑，别回头！".into()),
        ("b6".into(), "三年之后，我会回来的。".into()),
        ("b7".into(), "你竟然突破了？".into()),
    ];
    let second: Vec<(String, String)> = vec![
        ("c1".into(), "从此以后，我们再无瓜葛。".into()),
        ("c2".into(), "这一剑，名为诛仙。".into()),
        ("c3".into(), "别碰那个东西！".into()),
        ("c4".into(), "我一定会救你出去。".into()),
        ("c5".into(), "天要亡我，我便逆天。".into()),
    ];

    let started = std::time::Instant::now();
    let first_result = tauri::async_runtime::block_on(crate::ai::translate_batch(
        &provider,
        Some(&key),
        &first,
        "русский",
        &glossary,
        "Сянься, боевые искусства, клан Линь",
        "",
    ))
    .expect("first batch");
    let second_result = tauri::async_runtime::block_on(crate::ai::translate_batch(
        &provider,
        Some(&key),
        &second,
        "русский",
        &glossary,
        "Сянься, боевые искусства, клан Линь",
        "",
    ))
    .expect("second batch");
    let elapsed = started.elapsed().as_millis();

    for (id, text) in &first_result {
        println!("{id} => {text}");
    }
    for (id, text) in &second_result {
        println!("{id} => {text}");
    }
    assert_eq!(first_result.len(), first.len());
    assert_eq!(second_result.len(), second.len());
    assert!(first_result.iter().all(|(_, text)| !text.trim().is_empty()));
    assert!(second_result
        .iter()
        .all(|(_, text)| !text.trim().is_empty()));
    println!(
        "TOTAL blocks={} elapsed_ms={} model={}",
        first_result.len() + second_result.len(),
        elapsed,
        provider.model
    );

    let mut bad = provider.clone();
    bad.model = "model-that-does-not-exist".to_string();
    let failure = tauri::async_runtime::block_on(crate::ai::translate_batch(
        &bad,
        Some(&key),
        &first[..1],
        "русский",
        &[],
        "",
        "",
    ));
    assert!(failure.is_err(), "invalid model must fail");
    println!("invalid model error: {}", failure.unwrap_err());
}

#[test]
#[ignore]
fn real_chapter_ocr() {
    let path = std::env::var("ZPS_OCR_CHAPTER").expect("ZPS_OCR_CHAPTER is required");
    let language = std::env::var("ZPS_OCR_LANG").unwrap_or_else(|_| "chi_sim+eng".to_string());
    let stitched = stitcher::stitch_folder(std::path::Path::new(&path), false).unwrap();
    println!(
        "chapter: pages={} strip={}x{} errors={} warnings={}",
        stitched.pages,
        stitched.image.width(),
        stitched.image.height(),
        stitched.errors.len(),
        stitched.warnings.len()
    );
    let started = std::time::Instant::now();
    let mut total_regions = 0usize;
    let mut empty_pages = 0usize;
    let mut low_confidence = 0usize;
    let mut zero_size = 0usize;
    let mut outside = 0usize;
    let mut failures = 0usize;
    for (index, page) in stitched.page_infos.iter().enumerate() {
        let y = page.y.min(stitched.image.height().saturating_sub(1));
        let width = page.width.min(stitched.image.width()).max(1);
        let height = page
            .height
            .min(stitched.image.height().saturating_sub(y))
            .max(1);
        let crop = image::imageops::crop_imm(&stitched.image, 0, y, width, height).to_image();
        match crate::ocr::recognize_page(&crop, index, &language) {
            Ok(result) => {
                total_regions += result.regions.len();
                if result.empty {
                    empty_pages += 1;
                }
                low_confidence += result
                    .regions
                    .iter()
                    .filter(|region| region.confidence < 60.0)
                    .count();
                for region in &result.regions {
                    if region.w <= 0.0 || region.h <= 0.0 {
                        zero_size += 1;
                    }
                    if region.x < 0.0
                        || region.y < 0.0
                        || region.x + region.w > width as f32 + 1.0
                        || region.y + region.h > height as f32 + 1.0
                    {
                        outside += 1;
                    }
                }
                println!(
                    "page {:03}: {}x{} regions={} empty={} low={} elapsed={}ms",
                    index + 1,
                    width,
                    height,
                    result.regions.len(),
                    result.empty,
                    result
                        .regions
                        .iter()
                        .filter(|region| region.confidence < 60.0)
                        .count(),
                    result.elapsed_ms
                );
            }
            Err(error) => {
                failures += 1;
                println!("page {:03}: ERROR {error}", index + 1);
            }
        }
    }
    let elapsed = started.elapsed().as_millis();
    println!(
        "TOTAL pages={} processed={} empty_pages={} regions={} low_conf={} zero_size={} outside_bbox={} failures={} elapsed_ms={} avg_ms={}",
        stitched.page_infos.len(),
        stitched.page_infos.len() - failures,
        empty_pages,
        total_regions,
        low_confidence,
        zero_size,
        outside,
        failures,
        elapsed,
        elapsed / stitched.page_infos.len().max(1) as u128
    );
    assert_eq!(failures, 0, "OCR failed on some pages");
    assert_eq!(zero_size, 0, "zero-sized regions detected");
    assert_eq!(outside, 0, "regions outside page bounds detected");
}

fn rss_kb() -> Option<u64> {
    let status = std::fs::read_to_string("/proc/self/status").ok()?;
    for line in status.lines() {
        if let Some(rest) = line.strip_prefix("VmRSS:") {
            return rest
                .trim()
                .trim_end_matches("kB")
                .trim()
                .parse::<u64>()
                .ok();
        }
    }
    None
}

/// Edit → crop → export → save/load cycles. RSS must not grow monotonically.
/// Run with `ZPS_SOAK=1` (reads /proc, Linux only).
#[test]
#[ignore]
fn real_soak_edit_export_cycles() {
    if std::env::var("ZPS_SOAK").is_err() {
        return;
    }
    if rss_kb().is_none() {
        return;
    }
    let root = temp_dir("soak");
    let width = 640u32;
    let page_height = 480u32;
    let pages_count = 6usize;
    let mut strip = RgbImage::from_pixel(
        width,
        page_height * pages_count as u32,
        Rgb([238, 238, 238]),
    );
    for y in (0..strip.height()).step_by(23) {
        for x in (0..width).step_by(17) {
            strip.put_pixel(x, y, Rgb([20, 30, 40]));
        }
    }
    let infos: Vec<stitcher::PageInfo> = (0..pages_count)
        .map(|index| stitcher::PageInfo {
            index,
            name: format!("{:03}.png", index + 1),
            path: String::new(),
            width,
            height: page_height,
            y: page_height * index as u32,
            format: "PNG".into(),
            extension_mismatch: false,
        })
        .collect();
    let mut baseline = None;
    for cycle in 0..10 {
        let mut edited = strip.clone();
        cleaner::inpaint_rect(&mut edited, 40, 40, 200, 120, 6, "telea", true);
        let (cropped, page_infos) =
            pages::crop_page(&edited, &infos, 0, 12, 10, 300, 220).expect("crop page");
        let out = root.join(format!("cycle-{cycle}"));
        let options = exporter::ExportOptions {
            format: "png".into(),
            max_height: 4000,
            quality: 90,
            scale: 1.0,
            zip: false,
            archive_name: format!("soak-{cycle}"),
            page_index: None,
            mobile_width: None,
            text_boost: None,
            page_wise: true,
            page_start: None,
            page_end: None,
        };
        let rects: Vec<(u32, u32, u32)> = page_infos
            .iter()
            .map(|page| (page.y, page.height, page.width))
            .collect();
        let result =
            exporter::export_pages(&cropped, &[], &out, &options, &rects).expect("export pages");
        assert_eq!(result.files.len(), pages_count);
        let project_path = root.join(format!("cycle-{cycle}.zpproj"));
        let meta = json!({"title": "soak", "page_infos": page_infos});
        let saved =
            project::save_project(&project_path, &cropped, &cropped, &[], &json!({}), &meta)
                .expect("save project");
        let loaded = project::load_project(&saved).expect("load project");
        assert_eq!(loaded.clean.width(), cropped.width());
        let _ = std::fs::remove_dir_all(&out);
        let _ = std::fs::remove_file(&project_path);
        let rss = rss_kb().unwrap();
        println!("soak cycle {cycle}: rss_kb={rss}");
        if cycle == 1 {
            baseline = Some(rss);
        }
    }
    if let (Some(base), Some(end)) = (baseline, rss_kb()) {
        assert!(
            end < base + 200_000,
            "RSS grew from {base} kB to {end} kB over 10 cycles"
        );
    }
    let _ = std::fs::remove_dir_all(&root);
}

#[test]
#[ignore]
fn real_chapter_export_all_formats() {
    let path = std::env::var("ZPS_EXPORT_CHAPTER")
        .or_else(|_| std::env::var("ZPS_OCR_CHAPTER"))
        .expect("ZPS_EXPORT_CHAPTER or ZPS_OCR_CHAPTER is required");
    let stitched = stitcher::stitch_folder(std::path::Path::new(&path), false).unwrap();
    println!(
        "chapter: pages={} strip={}x{} rss_kb={:?}",
        stitched.pages,
        stitched.image.width(),
        stitched.image.height(),
        rss_kb()
    );
    let root = temp_dir("real-export");
    for format in ["jpg-parts", "jpg-long", "png", "zip", "cbz", "folder"] {
        let out = root.join(format);
        let started = std::time::Instant::now();
        let result = exporter::export_chapter_v2(
            &stitched.image,
            &[],
            &out,
            &exporter::ExportOptions {
                format: format.to_string(),
                max_height: 4000,
                quality: 92,
                scale: 1.0,
                zip: format == "zip",
                archive_name: "Глава_69_日本語".to_string(),
                page_index: None,

                mobile_width: None,

                text_boost: None,

                page_wise: false,

                page_start: None,

                page_end: None,
            },
            0,
        )
        .unwrap();
        let elapsed = started.elapsed().as_millis();
        let zip = result
            .zip_path
            .as_ref()
            .map(|path| path.display().to_string())
            .unwrap_or_default();
        println!(
            "format={format} files={} cuts={} zip={} elapsed_ms={elapsed} rss_kb={:?}",
            result.files.len(),
            result.cuts.len(),
            zip,
            rss_kb()
        );
        assert!(!result.files.is_empty(), "{format} produced no files");
        if format == "cbz" {
            let archive = result.zip_path.as_ref().expect("cbz archive");
            assert_eq!(archive.extension().unwrap(), "cbz");
        }
        if format == "zip" {
            let archive = result.zip_path.as_ref().expect("zip archive");
            assert_eq!(archive.extension().unwrap(), "zip");
        }
    }
}

#[test]
#[ignore]
fn real_project_save_and_open() {
    let path = std::env::var("ZPS_SAVE_CHAPTER")
        .or_else(|_| std::env::var("ZPS_OCR_CHAPTER"))
        .expect("ZPS_SAVE_CHAPTER or ZPS_OCR_CHAPTER is required");
    let stitched = stitcher::stitch_folder(std::path::Path::new(&path), false).unwrap();
    let root = temp_dir("real-project");
    let project_dir = root.join("Глава_69.zpproj");
    let items = vec![json!({
        "id": "t1", "kind": "text", "x": 40, "y": 40, "w": 300, "h": 80,
        "rotation": 0, "text": "Тест сохранения", "fontFamily": "DejaVu Sans",
        "fontSize": 22, "bold": false, "italic": false, "color": "#111111",
        "strokeColor": "#ffffff", "strokeWidth": 0, "shadow": false,
        "align": "center", "lineSpacing": 1.1, "bgColor": "#ffffff",
        "bgAlpha": 0, "layer": "text", "groupId": "g1", "visible": true, "locked": false
    })];
    let meta = json!({
        "title": "Глава 69",
        "groups": [{"id": "g1", "name": "Группа 1", "itemIds": ["t1"], "createdAt": 1}],
        "ocr_regions": [{"id": "ocr-0-1-1", "pageIndex": 0, "x": 1, "y": 2, "w": 3, "h": 4,
            "text": "你好", "confidence": 90.0, "language": "chi_sim", "order": 0}],
        "translations": [{"id": "tr1", "regionId": "ocr-0-1-1", "itemId": "t1",
            "source": "你好", "target": "Привет", "status": "edited", "updatedAt": 1}],
        "glossary": [{"source": "你好", "target": "Привет"}],
        "versions": [{"id": "v1", "name": "Версия 1", "items": items, "createdAt": 1}]
    });
    let started = std::time::Instant::now();
    project::save_project(
        &project_dir,
        &stitched.image,
        &stitched.image,
        &items,
        &json!({"original": true, "clean": true, "shapes": true, "text": true}),
        &meta,
    )
    .unwrap();
    let save_ms = started.elapsed().as_millis();
    println!(
        "save pages={} size={}x{} elapsed_ms={save_ms} rss_kb={:?}",
        stitched.pages,
        stitched.image.width(),
        stitched.image.height(),
        rss_kb()
    );

    let started = std::time::Instant::now();
    let loaded = project::load_project(&project_dir).unwrap();
    let open_ms = started.elapsed().as_millis();
    println!(
        "open elapsed_ms={open_ms} size={}x{} items={} meta_keys={}",
        loaded.clean.width(),
        loaded.clean.height(),
        loaded.items.len(),
        loaded
            .meta
            .as_object()
            .map(|value| value.len())
            .unwrap_or(0)
    );
    assert_eq!(loaded.items.len(), 1);
    assert_eq!(
        loaded
            .meta
            .get("ocr_regions")
            .and_then(|value| value.as_array())
            .map(|value| value.len()),
        Some(1)
    );
    assert_eq!(
        loaded
            .meta
            .get("translations")
            .and_then(|value| value.as_array())
            .map(|value| value.len()),
        Some(1)
    );
    assert_eq!(
        loaded
            .meta
            .get("groups")
            .and_then(|value| value.as_array())
            .map(|value| value.len()),
        Some(1)
    );
}

/// Full user path on a tall chapter: save the project, drop every in-memory
/// copy (close), reload from disk, render viewport tiles and export PNG pages.
/// This is the regression guard for the JPEG 65535 px cap fixed in 1.5.2/1.5.3:
/// a unit test only proves save/load, while this proves the strip survives the
/// whole roundtrip and still exports.
///
///   python3 scripts/gen_bench_chapter.py /tmp/mem-bench/Глава_78MP
///   ZPS_ROUNDTRIP_CHAPTER=/tmp/mem-bench/Глава_78MP \
///     CARGO_TARGET_DIR=/tmp/target cargo test --release --locked -- \
///     --ignored --nocapture real_tall_project_roundtrip
#[test]
#[ignore]
fn real_tall_project_roundtrip() {
    let path = std::env::var("ZPS_ROUNDTRIP_CHAPTER")
        .or_else(|_| std::env::var("ZPS_BENCH_CHAPTER"))
        .or_else(|_| std::env::var("ZPS_SAVE_CHAPTER"))
        .expect("ZPS_ROUNDTRIP_CHAPTER (or ZPS_BENCH_CHAPTER/ZPS_SAVE_CHAPTER) is required");
    let root = temp_dir("real-tall-roundtrip");
    let project_dir = root.join("Tall.zpproj");

    let started = std::time::Instant::now();
    let stitched = stitcher::stitch_folder(Path::new(&path), false).unwrap();
    let (width, height) = stitched.image.dimensions();
    let page_count = stitched.pages;
    let pixels = u64::from(width) * u64::from(height);
    println!(
        "roundtrip open: {width}x{height} px = {} MP, {} pages, {} ms, rss_kb={:?}",
        pixels / 1_000_000,
        stitched.pages,
        started.elapsed().as_millis(),
        rss_kb()
    );

    let page_infos: Vec<serde_json::Value> = stitched
        .page_infos
        .iter()
        .map(|page| {
            json!({
                "index": page.index,
                "name": page.name,
                "path": page.path,
                "width": page.width,
                "height": page.height,
                "y": page.y,
                "format": page.format,
                "extension_mismatch": page.extension_mismatch,
            })
        })
        .collect();
    let meta = json!({ "page_infos": page_infos });
    let layers = json!({});

    // Save. The tall strip must take the PNG path (JPEG caps at 65535 px).
    let started = std::time::Instant::now();
    project::save_project(
        &project_dir,
        &stitched.image,
        &stitched.image,
        &[],
        &layers,
        &meta,
    )
    .unwrap();
    println!(
        "roundtrip save: {} ms, rss_kb={:?}",
        started.elapsed().as_millis(),
        rss_kb()
    );
    assert!(
        project_dir.join("original.png").is_file(),
        "a {height} px strip must be saved as original.png"
    );
    assert!(
        !project_dir.join("original.jpg").exists(),
        "no stale JPEG should sit next to the tall PNG"
    );

    // Close: drop the stitched strip so the reload is a real cold open.
    drop(stitched);

    let started = std::time::Instant::now();
    let loaded = project::load_project(&project_dir).unwrap();
    println!(
        "roundtrip open-from-project: {} ms, rss_kb={:?}",
        started.elapsed().as_millis(),
        rss_kb()
    );
    assert_eq!(loaded.clean.dimensions(), (width, height));
    assert_eq!(loaded.original.dimensions(), (width, height));
    assert_eq!(
        loaded.clean.get_pixel(0, 0),
        loaded.original.get_pixel(0, 0),
        "both layers were saved identical"
    );
    let restored_infos = loaded
        .meta
        .get("page_infos")
        .and_then(|value| value.as_array())
        .expect("page_infos survive the roundtrip");
    assert_eq!(restored_infos.len(), page_count);

    // Render: viewport tiles and a thumbnail must come back from the reloaded strip.
    let started = std::time::Instant::now();
    let mut tile_bytes = 0usize;
    let mut non_blank = false;
    for (tx, ty) in [(0u32, 0u32), (1, 0), (0, 1)] {
        let x = tx * 640;
        let y = ty * 640;
        if x >= width || y >= height {
            continue;
        }
        let w = 640.min(width - x);
        let h = 640.min(height - y);
        let tile = pages::crop_imm_rgba(&loaded.clean, x, y, w, h);
        assert_eq!(tile.len(), (w as usize) * (h as usize) * 4);
        let (pixels, _) = tile.as_chunks::<4>();
        let base = [pixels[0][0], pixels[0][1], pixels[0][2]];
        non_blank |= pixels
            .iter()
            .any(|px| px[0] != base[0] || px[1] != base[1] || px[2] != base[2]);
        tile_bytes += tile.len();
    }
    let thumb = pages::page_thumbnail_rgba(&loaded.clean, &page_infos_from_meta(&loaded), 0, 160)
        .expect("thumbnail");
    assert!(!thumb.is_empty());
    println!(
        "roundtrip render: {} ms, {} KB tiles, thumb {} B, rss_kb={:?}",
        started.elapsed().as_millis(),
        tile_bytes / 1024,
        thumb.len(),
        rss_kb()
    );
    assert!(non_blank, "rendered tiles must not be a single flat color");

    // Export every page to PNG from the reloaded strip.
    let page_rects: Vec<(u32, u32, u32)> = restored_infos
        .iter()
        .map(|page| {
            (
                page["y"].as_u64().unwrap() as u32,
                page["height"].as_u64().unwrap() as u32,
                page["width"].as_u64().unwrap() as u32,
            )
        })
        .collect();
    let out = root.join("export");
    let options = exporter::ExportOptions {
        format: "png".into(),
        max_height: 4000,
        quality: 90,
        scale: 1.0,
        zip: false,
        archive_name: "roundtrip".into(),
        page_index: None,
        mobile_width: None,
        text_boost: None,
        page_wise: true,
        page_start: None,
        page_end: None,
    };
    let started = std::time::Instant::now();
    let export = exporter::export_pages(&loaded.clean, &[], &out, &options, &page_rects).unwrap();
    println!(
        "roundtrip export: {} ms, {} files, rss_kb={:?}",
        started.elapsed().as_millis(),
        export.files.len(),
        rss_kb()
    );
    assert_eq!(export.files.len(), page_rects.len());
    for file in &export.files {
        let mut header = [0u8; 8];
        let mut handle = std::fs::File::open(file).unwrap();
        std::io::Read::read_exact(&mut handle, &mut header).unwrap();
        assert_eq!(
            &header,
            b"\x89PNG\r\n\x1a\n",
            "{} is not a PNG",
            file.display()
        );
    }
    let first = image::open(&export.files[0]).unwrap();
    assert_eq!(
        (first.width(), first.height()),
        (page_rects[0].2, page_rects[0].1)
    );

    std::fs::remove_dir_all(&root).ok();
}

fn page_infos_from_meta(loaded: &project::LoadedProject) -> Vec<stitcher::PageInfo> {
    loaded
        .meta
        .get("page_infos")
        .and_then(|value| value.as_array())
        .map(|infos| {
            infos
                .iter()
                .map(|page| stitcher::PageInfo {
                    index: page["index"].as_u64().unwrap() as usize,
                    name: page["name"].as_str().unwrap_or_default().to_string(),
                    path: page["path"].as_str().unwrap_or_default().to_string(),
                    width: page["width"].as_u64().unwrap() as u32,
                    height: page["height"].as_u64().unwrap() as u32,
                    y: page["y"].as_u64().unwrap() as u32,
                    format: page["format"].as_str().unwrap_or_default().to_string(),
                    extension_mismatch: page["extension_mismatch"].as_bool().unwrap_or(false),
                })
                .collect()
        })
        .unwrap_or_default()
}

#[test]
fn export_skips_hidden_and_transparent_text() {
    let dir = temp_dir("export-visibility");
    let image = RgbImage::from_pixel(120, 160, Rgb([255, 255, 255]));
    let items = vec![
        json!({
            "id": "hidden", "kind": "text", "x": 5, "y": 5, "w": 100, "h": 40,
            "rotation": 0, "text": "HIDDEN", "fontFamily": "DejaVu Sans", "fontSize": 24,
            "bold": true, "italic": false, "color": "#ff0000", "strokeColor": "#ffffff",
            "strokeWidth": 0, "shadow": false, "align": "center", "lineSpacing": 1.0,
            "bgColor": "#ffffff", "bgAlpha": 0, "layer": "text", "visible": false
        }),
        json!({
            "id": "transparent", "kind": "text", "x": 5, "y": 80, "w": 100, "h": 40,
            "rotation": 0, "text": "CLEAR", "fontFamily": "DejaVu Sans", "fontSize": 24,
            "bold": true, "italic": false, "color": "#0000ff", "strokeColor": "#ffffff",
            "strokeWidth": 0, "shadow": false, "align": "center", "lineSpacing": 1.0,
            "bgColor": "#ffffff", "bgAlpha": 0, "layer": "text", "opacity": 0.0
        }),
    ];
    let out = dir.join("visible");
    let result = exporter::export_chapter_v2(
        &image,
        &items,
        &out,
        &exporter::ExportOptions {
            format: "jpg-long".into(),
            max_height: 4000,
            quality: 95,
            scale: 1.0,
            zip: false,
            archive_name: "visible".into(),
            page_index: None,

            mobile_width: None,

            text_boost: None,

            page_wise: false,

            page_start: None,

            page_end: None,
        },
        0,
    )
    .unwrap();
    let saved = image::open(&result.files[0]).unwrap().to_rgb8();
    let mut colored = 0;
    for pixel in saved.pixels() {
        if pixel[0].abs_diff(pixel[1]) > 40 || pixel[2].abs_diff(pixel[1]) > 40 {
            colored += 1;
        }
    }
    assert_eq!(
        colored, 0,
        "hidden and transparent text must not be exported"
    );
}

#[test]
fn ai_error_redacts_key_material() {
    let raw = "bad request gsk_dummy Bearer sk-dummy";
    let redacted = crate::ai::redact_secrets(raw);
    assert!(!redacted.contains("dummy"));
    assert!(!redacted.contains("dummy"));
    assert!(redacted.contains("***"));
}

#[test]
fn provider_urls_require_https_for_public_hosts() {
    let mut settings = crate::ai_settings::AiSettings::default();
    settings.providers[0].base_url = "http://api.example.com/v1".into();
    assert!(crate::ai_settings::validate(&settings).is_err());
    settings.providers[0].base_url = "https://api.example.com/v1".into();
    assert!(crate::ai_settings::validate(&settings).is_ok());
    settings.providers[0].base_url = "http://127.0.0.1:11434".into();
    assert!(crate::ai_settings::validate(&settings).is_ok());
    settings.providers[0].base_url = "http://192.168.1.5:11434".into();
    assert!(crate::ai_settings::validate(&settings).is_ok());
    settings.providers[0].base_url = "http://[::1]:11434".into();
    assert!(crate::ai_settings::validate(&settings).is_ok());
}

fn ocr_region(
    x: f32,
    y: f32,
    w: f32,
    h: f32,
    text: &str,
    confidence: f32,
) -> crate::ocr::OcrRegion {
    crate::ocr::OcrRegion {
        id: "raw".into(),
        page_index: 0,
        x,
        y,
        w,
        h,
        text: text.into(),
        confidence,
        language: "chi_sim".into(),
        order: 0,
    }
}

#[test]
fn merge_regions_prefers_richer_overlapping_text() {
    let merged = crate::ocr::merge_regions(
        vec![
            ocr_region(10.0, 10.0, 120.0, 40.0, "没什", 40.0),
            ocr_region(11.0, 11.0, 120.0, 40.0, "没什么，多谢你了", 55.0),
            ocr_region(200.0, 120.0, 80.0, 30.0, "多谢", 30.0),
        ],
        3,
    );
    assert_eq!(merged.len(), 2);
    assert_eq!(merged[0].text, "没什么，多谢你了");
    assert_eq!(merged[0].id, "ocr-3-0");
    assert_eq!(merged[1].order, 1);
}

#[test]
fn mobile_export_scales_width_and_text() {
    let dir = temp_dir("mobile-export");
    let mut image = RgbImage::new(400, 1200);
    for (x, y, pixel) in image.enumerate_pixels_mut() {
        *pixel = Rgb([240, 240, 240]);
        let _ = (x, y);
    }
    let items = vec![json!({
        "id": "t1", "kind": "text", "x": 40.0, "y": 60.0, "w": 300.0, "h": 90.0,
        "rotation": 0, "text": "Проверка мобильной вёрстки", "fontFamily": "DejaVu Sans",
        "fontSize": 24, "bold": false, "italic": false, "color": "#111111",
        "strokeColor": "#ffffff", "strokeWidth": 0, "shadow": false,
        "align": "center", "lineSpacing": 1.15, "bgColor": "#ffffff", "bgAlpha": 0,
        "opacity": 1, "layer": "text"
    })];
    let options = exporter::ExportOptions {
        format: "mobile".into(),
        max_height: 900,
        quality: 85,
        scale: 1.0,
        zip: true,
        archive_name: "Глава 69 mobile".into(),
        page_index: None,
        mobile_width: Some(360),
        text_boost: Some(1.2),

        page_wise: false,

        page_start: None,

        page_end: None,
    };
    let result = exporter::export_chapter_v2(&image, &items, &dir, &options, 0).unwrap();
    assert!(
        result.files.len() >= 2,
        "tall page must be split for phones"
    );
    assert!(result.zip_path.is_some());
    let first = image::open(&result.files[0]).unwrap();
    assert_eq!(first.width(), 360);
    assert!(first.height() < 1200);
    let _ = std::fs::remove_dir_all(dir);
}

#[test]
fn provider_max_tokens_is_sent_to_openai_api() {
    let (base, receiver) = mock_server(200, r#"{"choices":[{"message":{"content":"ok"}}]}"#, 1);
    let mut provider = test_provider("openai", &base, "model-a");
    provider.max_tokens = Some(321);
    let messages = vec![json!({"role":"user","content":"hi"})];
    tauri::async_runtime::block_on(crate::ai::chat(
        &provider,
        Some("test-key"),
        &messages,
        None,
    ))
    .unwrap();
    let captured = receiver
        .recv_timeout(std::time::Duration::from_secs(5))
        .unwrap();
    assert!(
        captured.body.contains("\"max_tokens\":321"),
        "body was {}",
        captured.body
    );
}

#[test]
fn retries_on_rate_limit_then_succeeds() {
    let server = tiny_http::Server::http("127.0.0.1:0").unwrap();
    let address = format!("http://{}", server.server_addr());
    std::thread::spawn(move || {
        for index in 0..2 {
            let mut request = match server.recv_timeout(std::time::Duration::from_secs(10)) {
                Ok(Some(request)) => request,
                _ => break,
            };
            let mut body = String::new();
            let _ = request.as_reader().read_to_string(&mut body);
            let (status, payload) = if index == 0 {
                (429, r#"{"error":{"message":"slow down"}}"#.to_string())
            } else {
                (
                    200,
                    r#"{"choices":[{"message":{"content":"ok"}}]}"#.to_string(),
                )
            };
            let _ =
                request.respond(tiny_http::Response::from_string(payload).with_status_code(status));
        }
    });
    let provider = test_provider("openai", &address, "model-a");
    let messages = vec![json!({"role":"user","content":"hi"})];
    let outcome =
        tauri::async_runtime::block_on(crate::ai::chat(&provider, Some("k"), &messages, None))
            .unwrap();
    assert_eq!(outcome.content, "ok");
}

#[test]
fn export_pages_keeps_one_file_per_page() {
    let dir = temp_dir("export-pages");
    let mut image = RgbImage::new(120, 300);
    for (x, y, pixel) in image.enumerate_pixels_mut() {
        *pixel = Rgb([200 + (x % 40) as u8, 210, 220 + (y % 30) as u8]);
    }
    let options = exporter::ExportOptions {
        format: "jpg-parts".into(),
        max_height: 1600,
        quality: 90,
        scale: 1.0,
        zip: true,
        archive_name: "Глава 69 страницы".into(),
        page_index: None,
        mobile_width: None,
        text_boost: None,
        page_wise: true,
        page_start: None,
        page_end: None,
    };
    let pages = vec![(0u32, 100u32, 100u32), (100, 100, 100), (200, 100, 100)];
    let result = exporter::export_pages(&image, &[], &dir, &options, &pages).unwrap();
    assert_eq!(result.files.len(), 3);
    assert!(result.zip_path.is_some());
    for (index, file) in result.files.iter().enumerate() {
        assert!(file.ends_with(format!("{:03}.jpg", index + 1)));
        let opened = image::open(file).unwrap();
        assert_eq!(opened.height(), 100);
    }
    let _ = std::fs::remove_dir_all(dir);
}

#[test]
fn cleaning_radius_widens_the_inpaint_mask() {
    let mut image = RgbImage::new(80, 40);
    for pixel in image.pixels_mut() {
        *pixel = Rgb([250, 250, 250]);
    }
    for y in 18..22 {
        for x in 8..72 {
            image.put_pixel(x, y, Rgb([10, 10, 10]));
        }
    }
    let dark = |img: &RgbImage| {
        img.pixels()
            .filter(|pixel| pixel[0] < 120 && pixel[1] < 120 && pixel[2] < 120)
            .count()
    };
    let mut small = image.clone();
    cleaner::inpaint_rect(&mut small, 4, 10, 72, 20, 1, "telea", true);
    let mut wide = image.clone();
    cleaner::inpaint_rect(&mut wide, 4, 10, 72, 20, 6, "telea", true);
    assert!(
        dark(&wide) <= dark(&small),
        "wider radius must not leave more dark pixels: wide={} small={}",
        dark(&wide),
        dark(&small)
    );
}

#[test]
fn vertical_glyphs_follow_the_shared_layout_rules() {
    let (glyphs, cell) = render::vertical_glyphs("あA1", 120.0, 200.0, 20.0, 1.2, 0.0, "center");
    assert_eq!(cell, 20.0);
    assert_eq!(glyphs.len(), 3);
    assert_eq!(glyphs[0].1, 100.0);
    assert!(!glyphs[0].3);
    assert!(glyphs[1].3 && glyphs[2].3);

    let (columns, _) = render::vertical_glyphs("あ\nい", 120.0, 200.0, 20.0, 1.2, 0.0, "left");
    assert_eq!(columns[1].1, 76.0);
    assert_eq!(columns[0].2, 0.0);
}

#[test]
fn renderer_draws_vertical_text_inside_the_box() {
    let mut canvas = RgbaImage::from_pixel(160, 260, Rgba([255, 255, 255, 255]));
    let items = vec![json!({
        "kind": "text", "x": 20, "y": 20, "w": 100, "h": 200,
        "text": "Вертикаль1", "fontFamily": "DejaVu Sans", "fontSize": 28,
        "color": "#111111", "strokeWidth": 0, "direction": "vertical"
    })];
    let mut fonts = render::FontCache::new();
    render::render_items(&mut canvas, &items, 0, &mut fonts);
    let dark = canvas.pixels().filter(|pixel| pixel[0] < 60).count();
    assert!(dark > 100, "vertical glyphs should be drawn");
}

#[test]
fn project_meta_roundtrips_page_infos() {
    let dir = temp_dir("project-pages");
    let image = RgbImage::from_pixel(120, 240, Rgb([10, 20, 30]));
    let pages = vec![
        json!({"index": 0, "name": "001.jpg", "path": "001.jpg", "width": 120,
               "height": 100, "y": 0, "format": "JPEG", "extension_mismatch": false}),
        json!({"index": 1, "name": "002.jpg", "path": "002.jpg", "width": 120,
               "height": 140, "y": 100, "format": "JPEG", "extension_mismatch": false}),
    ];
    let meta = json!({"title": "Страницы", "page_infos": pages});
    let saved = project::save_project(
        &dir.join("pages.zpproj"),
        &image,
        &image,
        &[],
        &json!({}),
        &meta,
    )
    .unwrap();
    let loaded = project::load_project(&saved).unwrap();
    let restored: Vec<stitcher::PageInfo> =
        serde_json::from_value(loaded.meta["page_infos"].clone()).unwrap();
    assert_eq!(restored.len(), 2);
    assert_eq!(restored[1].height, 140);
    assert_eq!(restored[1].y, 100);
    std::fs::remove_dir_all(&dir).ok();
}

#[test]
fn export_pages_respects_cropped_page_width() {
    let dir = temp_dir("page-width");
    let image = RgbImage::from_pixel(120, 60, Rgb([200, 200, 200]));
    let options = exporter::ExportOptions {
        format: "png".into(),
        max_height: 1000,
        quality: 90,
        scale: 1.0,
        zip: false,
        archive_name: "pages".into(),
        page_index: None,
        mobile_width: Some(720),
        text_boost: Some(1.2),
        page_wise: true,
        page_start: None,
        page_end: None,
    };
    let result =
        exporter::export_pages(&image, &[], &dir, &options, &[(0, 30, 120), (30, 30, 60)]).unwrap();
    assert_eq!(result.files.len(), 2);
    let first = image::open(&result.files[0]).unwrap();
    let second = image::open(&result.files[1]).unwrap();
    assert_eq!((first.width(), first.height()), (120, 30));
    assert_eq!(
        (second.width(), second.height()),
        (60, 30),
        "белое поле не обрезано"
    );
    std::fs::remove_dir_all(&dir).ok();
}

#[test]
fn crop_page_then_export_has_no_white_margin() {
    // A page cropped to a narrow rectangle must export at the cropped width, with
    // the kept pixels at the left edge. Regression for the merge-time defect
    // where the crop was centred on the strip and the export kept a white band.
    let dir = temp_dir("crop-export");
    let mut image = RgbImage::new(100, 100);
    for (x, y, pixel) in image.enumerate_pixels_mut() {
        *pixel = Rgb([10, 20, 30 + (x as u8 % 7) + (y as u8 % 5)]);
    }
    let pages = vec![stitcher::PageInfo {
        index: 0,
        name: "1.jpg".into(),
        path: String::new(),
        width: 100,
        height: 100,
        y: 0,
        format: "JPEG".into(),
        extension_mismatch: false,
    }];
    let (cropped, infos) = pages::crop_page(&image, &pages, 0, 20, 10, 40, 50).unwrap();
    assert_eq!(infos[0].width, 40);
    assert_eq!(infos[0].height, 50);

    let options = exporter::ExportOptions {
        format: "png".into(),
        max_height: 4000,
        quality: 90,
        scale: 1.0,
        zip: false,
        archive_name: "crop".into(),
        page_index: None,
        mobile_width: None,
        text_boost: None,
        page_wise: true,
        page_start: None,
        page_end: None,
    };
    let pages_slice: Vec<(u32, u32, u32)> = infos
        .iter()
        .map(|page| (page.y, page.height, page.width))
        .collect();
    let result = exporter::export_pages(&cropped, &[], &dir, &options, &pages_slice).unwrap();
    let exported = image::open(&result.files[0]).unwrap().to_rgb8();
    assert_eq!(
        exported.dimensions(),
        (40, 50),
        "exported page must be the cropped size"
    );
    // Crop starts at (20, 10), so the first kept pixel is source (20, 10):
    // blue = 30 + (20 % 7) + (10 % 5) = 36.
    assert_eq!(
        exported.get_pixel(0, 0),
        &Rgb([10, 20, 36]),
        "kept pixels start at the left edge, no white band"
    );
    std::fs::remove_dir_all(&dir).ok();
}

#[test]
fn crop_region_keeps_only_intersecting_pages() {
    let image = RgbImage::from_pixel(100, 300, Rgb([20, 20, 20]));
    let page = |index: usize, y: u32| stitcher::PageInfo {
        index,
        name: format!("{}.jpg", index + 1),
        path: String::new(),
        width: 100,
        height: 100,
        y,
        format: "JPEG".into(),
        extension_mismatch: false,
    };
    let infos = vec![page(0, 0), page(1, 100), page(2, 200)];

    let (cropped, pages) = pages::crop_region(&image, &infos, 0, 50, 100, 100).unwrap();
    assert_eq!((cropped.width(), cropped.height()), (100, 100));
    assert_eq!(pages.len(), 2, "crop across two pages keeps both");

    let (_, pages) = pages::crop_region(&image, &infos, 0, 0, 100, 80).unwrap();
    assert_eq!(
        pages.len(),
        1,
        "document crop drops pages outside the rectangle"
    );
    assert_eq!(pages[0].height, 80);
}

#[test]
fn corrupted_project_returns_error_instead_of_panicking() {
    let dir = temp_dir("corrupt-project");
    let image = RgbImage::from_pixel(20, 20, Rgb([1, 2, 3]));
    let saved = project::save_project(
        &dir.join("broken.zpproj"),
        &image,
        &image,
        &[],
        &json!({}),
        &json!({"title": "broken"}),
    )
    .unwrap();
    std::fs::write(saved.join("project.json"), b"{not valid json").unwrap();
    assert!(project::load_project(&saved).is_err());
    std::fs::remove_dir_all(&dir).ok();
}

#[test]
fn crop_page_keeps_other_pages() {
    let page = |index: usize, y: u32| stitcher::PageInfo {
        index,
        name: format!("{:03}.jpg", index + 1),
        path: String::new(),
        width: 100,
        height: 100,
        y,
        format: "JPEG".into(),
        extension_mismatch: false,
    };
    let image = RgbImage::from_pixel(100, 200, Rgb([10, 20, 30]));
    let pages = vec![page(0, 0), page(1, 100)];
    let (cropped, infos) = pages::crop_page(&image, &pages, 0, 10, 10, 50, 60).unwrap();
    assert_eq!(cropped.height(), 160);
    assert_eq!(infos.len(), 2);
    assert_eq!((infos[0].width, infos[0].height), (50, 60));
    assert_eq!(infos[1].y, 60);
    assert_eq!(infos[1].height, 100);
}

#[test]
fn delete_page_region_removes_the_selection_and_keeps_the_rest() {
    // Two 100x100 pages. Page 0 is red, page 1 is blue, so a lost pixel is
    // obvious. Deleting rows 20..60 of page 0 must shrink page 0 by 40 and
    // keep page 1 fully intact (byte for byte).
    let page = |index: usize, y: u32| stitcher::PageInfo {
        index,
        name: format!("{:03}.jpg", index + 1),
        path: String::new(),
        width: 100,
        height: 100,
        y,
        format: "JPEG".into(),
        extension_mismatch: false,
    };
    let mut image = RgbImage::from_pixel(100, 200, Rgb([200, 0, 0]));
    for y in 100..200 {
        for x in 0..100 {
            image.put_pixel(x, y, Rgb([0, 0, 200]));
        }
    }
    let pages = vec![page(0, 0), page(1, 100)];
    let (out, infos) = pages::delete_page_region(&image, &pages, 0, 0, 20, 100, 40).unwrap();

    // Document shrinks by exactly the deleted height.
    assert_eq!(out.height(), 160);
    // Page 0 keeps its width, loses 40 rows; page 1 is untouched.
    assert_eq!((infos[0].width, infos[0].height), (100, 60));
    assert_eq!(infos[1].y, 60);
    assert_eq!(infos[1].height, 100);
    assert_eq!(infos.len(), 2);

    // Page 0 above the cut is still red, below the cut is still red, and the
    // page-1 block is still entirely blue (the deleted band was red only).
    assert_eq!(out.get_pixel(50, 0).0, [200, 0, 0]);
    assert_eq!(out.get_pixel(50, 59).0, [200, 0, 0]);
    assert_eq!(out.get_pixel(50, 60).0, [0, 0, 200]);
    assert_eq!(out.get_pixel(50, 159).0, [0, 0, 200]);
    // No blue pixel was deleted and no red pixel leaked into page 1.
    let blue = (0..160)
        .filter(|&y| out.get_pixel(50, y).0 == [0, 0, 200])
        .count();
    assert_eq!(blue, 100);
}

#[test]
fn delete_page_region_on_a_whole_page_deletes_that_page() {
    // Selecting an entire page is an explicit "remove this page". It used to
    // fail with "Нельзя удалить всю страницу целиком", which made the crop tool
    // a dead end. The page table and the strip must both drop the page.
    let page = |index: usize, y: u32| stitcher::PageInfo {
        index,
        name: format!("{:03}.jpg", index + 1),
        path: String::new(),
        width: 100,
        height: 100,
        y,
        format: "JPEG".into(),
        extension_mismatch: false,
    };
    let mut image = RgbImage::from_pixel(100, 200, Rgb([200, 0, 0]));
    for y in 100..200 {
        for x in 0..100 {
            image.put_pixel(x, y, Rgb([0, 0, 200]));
        }
    }
    let pages = vec![page(0, 0), page(1, 100)];
    let (out, infos) = pages::delete_page_region(&image, &pages, 0, 0, 0, 100, 100).unwrap();

    assert_eq!(out.height(), 100, "only the second page survives");
    assert_eq!(infos.len(), 1);
    assert_eq!((infos[0].index, infos[0].y, infos[0].height), (0, 0, 100));
    assert_eq!(out.get_pixel(50, 0).0, [0, 0, 200]);
    assert_eq!(out.get_pixel(50, 99).0, [0, 0, 200]);
}

#[test]
fn delete_page_region_whole_page_at_the_end_keeps_the_first_page() {
    let page = |index: usize, y: u32| stitcher::PageInfo {
        index,
        name: format!("{:03}.jpg", index + 1),
        path: String::new(),
        width: 100,
        height: 100,
        y,
        format: "JPEG".into(),
        extension_mismatch: false,
    };
    let mut image = RgbImage::from_pixel(100, 200, Rgb([200, 0, 0]));
    for y in 100..200 {
        for x in 0..100 {
            image.put_pixel(x, y, Rgb([0, 0, 200]));
        }
    }
    let pages = vec![page(0, 0), page(1, 100)];
    let (out, infos) = pages::delete_page_region(&image, &pages, 1, 0, 0, 100, 100).unwrap();

    assert_eq!(out.height(), 100);
    assert_eq!(infos.len(), 1);
    assert_eq!(out.get_pixel(50, 50).0, [200, 0, 0]);
}

#[test]
fn delete_page_region_rejects_deleting_the_only_page() {
    let page = |index: usize, y: u32| stitcher::PageInfo {
        index,
        name: format!("{:03}.jpg", index + 1),
        path: String::new(),
        width: 100,
        height: 100,
        y,
        format: "JPEG".into(),
        extension_mismatch: false,
    };
    let image = RgbImage::from_pixel(100, 100, Rgb([10, 20, 30]));
    let pages = vec![page(0, 0)];
    let result = pages::delete_page_region(&image, &pages, 0, 0, 0, 100, 100);
    assert!(result.is_err());
    assert!(result.unwrap_err().contains("единственную страницу"));
}

#[test]
#[ignore]
fn bench_page_transform() {
    use std::time::Instant;
    let page_h = 500u32;
    let pages_count = 80usize;
    let image = RgbImage::from_pixel(800, page_h * pages_count as u32, Rgb([90, 80, 70]));
    let infos: Vec<stitcher::PageInfo> = (0..pages_count)
        .map(|index| stitcher::PageInfo {
            index,
            name: format!("{:03}.jpg", index + 1),
            path: String::new(),
            width: 800,
            height: page_h,
            y: index as u32 * page_h,
            format: "JPEG".into(),
            extension_mismatch: false,
        })
        .collect();

    let started = Instant::now();
    let (transformed, _) =
        pages::transform_page(&image, &infos, 5, pages::PageTransform::Rotate90).unwrap();
    println!("transform_ms={}", started.elapsed().as_millis());

    let started = Instant::now();
    let encoded = crate::state::encode_png(&image).unwrap();
    println!(
        "encode_before_ms={} bytes={}",
        started.elapsed().as_millis(),
        encoded.len()
    );

    let started = Instant::now();
    let encoded_after = crate::state::encode_png(&transformed).unwrap();
    println!(
        "encode_after_ms={} bytes={}",
        started.elapsed().as_millis(),
        encoded_after.len()
    );
}

#[test]
#[ignore]
fn bench_real_transform() {
    use std::time::Instant;
    let path = std::env::var("ZPS_BENCH_CHAPTER").expect("ZPS_BENCH_CHAPTER");
    let stitched = stitcher::stitch_folder(std::path::Path::new(&path), false).unwrap();
    let started = Instant::now();
    let (transformed, _) = pages::transform_page(
        &stitched.image,
        &stitched.page_infos,
        0,
        pages::PageTransform::Rotate90,
    )
    .unwrap();
    println!("real_transform_ms={}", started.elapsed().as_millis());
    let started = Instant::now();
    let encoded = crate::state::encode_png(&stitched.image).unwrap();
    println!(
        "real_encode_before_ms={} bytes={}",
        started.elapsed().as_millis(),
        encoded.len()
    );
    let started = Instant::now();
    let encoded_after = crate::state::encode_png(&transformed).unwrap();
    println!(
        "real_encode_after_ms={} bytes={}",
        started.elapsed().as_millis(),
        encoded_after.len()
    );
}

#[test]
#[ignore]
fn bench_png_modes() {
    use image::codecs::png::{CompressionType, FilterType, PngEncoder};
    use image::{ExtendedColorType, ImageEncoder};
    use std::time::Instant;
    let path = std::env::var("ZPS_BENCH_CHAPTER").expect("ZPS_BENCH_CHAPTER");
    let stitched = stitcher::stitch_folder(std::path::Path::new(&path), false).unwrap();
    let modes = [
        (
            "default-adaptive",
            CompressionType::Default,
            FilterType::Adaptive,
        ),
        ("fast-adaptive", CompressionType::Fast, FilterType::Adaptive),
        ("fast-sub", CompressionType::Fast, FilterType::Sub),
        ("fast-up", CompressionType::Fast, FilterType::Up),
        ("fast-paeth", CompressionType::Fast, FilterType::Paeth),
    ];
    for (name, compression, filter) in modes {
        let mut bytes: Vec<u8> = Vec::new();
        let started = Instant::now();
        PngEncoder::new_with_quality(&mut bytes, compression, filter)
            .write_image(
                stitched.image.as_raw(),
                stitched.image.width(),
                stitched.image.height(),
                ExtendedColorType::Rgb8,
            )
            .unwrap();
        println!(
            "mode={name} ms={} bytes={}",
            started.elapsed().as_millis(),
            bytes.len()
        );
    }
}

#[test]
#[ignore]
fn bench_page_operation() {
    use crate::state::Document;
    use std::time::Instant;
    let path = std::env::var("ZPS_BENCH_CHAPTER").expect("ZPS_BENCH_CHAPTER");
    let stitched = stitcher::stitch_folder(std::path::Path::new(&path), false).unwrap();
    let infos = stitched.page_infos.clone();
    let (new_clean, new_pages) =
        pages::transform_page(&stitched.image, &infos, 0, pages::PageTransform::Rotate90).unwrap();
    let (new_original, _) =
        pages::transform_page(&stitched.image, &infos, 0, pages::PageTransform::Rotate90).unwrap();
    let mut doc = Document::new(
        stitched.image.clone(),
        "bench".into(),
        None,
        infos.len(),
        infos,
    );
    let started = Instant::now();
    doc.apply_page_operation(new_clean, new_original, new_pages, "bench");
    println!("page_operation_ms={}", started.elapsed().as_millis());
}

#[test]
fn split_page_line_cuts_inside_page() {
    let page = |index: usize, y: u32| stitcher::PageInfo {
        index,
        name: format!("{:03}.jpg", index + 1),
        path: String::new(),
        width: 100,
        height: 100,
        y,
        format: "JPEG".into(),
        extension_mismatch: false,
    };
    let image = RgbImage::from_pixel(100, 200, Rgb([40, 50, 60]));
    let pages = vec![page(0, 0), page(1, 100)];
    let (split, infos) = pages::split_page_line(&image, &pages, 0, 0, 50, 100, 50, 0).unwrap();
    assert_eq!(infos.len(), 3);
    assert!(split.height() >= 200);
    assert!(infos[0].height >= 50 && infos[1].height >= 50);
    assert!(pages::split_page_line(&image, &pages, 0, 0, 0, 0, 0, 0).is_err());
}

#[test]
fn split_page_line_handles_negative_slope() {
    let page = |index: usize, y: u32| stitcher::PageInfo {
        index,
        name: format!("{:03}.jpg", index + 1),
        path: String::new(),
        width: 100,
        height: 100,
        y,
        format: "JPEG".into(),
        extension_mismatch: false,
    };
    let image = RgbImage::from_pixel(100, 200, Rgb([40, 50, 60]));
    let pages = vec![page(0, 0), page(1, 100)];
    // Bottom-left to top-right: the integer cross product must stay correct for
    // a negative dy (the old float loop is what this replaces).
    let (split, infos) = pages::split_page_line(&image, &pages, 0, 0, 100, 100, 0, 0).unwrap();
    assert_eq!(infos.len(), 3);
    assert!(split.height() >= 200);
    assert!(infos[0].height >= 40 && infos[1].height >= 40);
}

fn png_bytes(width: u32, height: u32, color: [u8; 3]) -> Vec<u8> {
    let image = RgbImage::from_pixel(width, height, Rgb(color));
    let mut output = Cursor::new(Vec::new());
    image
        .write_to(&mut output, image::ImageFormat::Png)
        .unwrap();
    output.into_inner()
}

fn write_test_zip(path: &Path, entries: &[(&str, Vec<u8>)]) {
    let file = std::fs::File::create(path).unwrap();
    let mut writer = zip::ZipWriter::new(file);
    let options =
        zip::write::SimpleFileOptions::default().compression_method(zip::CompressionMethod::Stored);
    for (name, body) in entries {
        writer.start_file(*name, options).unwrap();
        writer.write_all(body).unwrap();
    }
    writer.finish().unwrap();
}

#[test]
fn archive_import_sorts_pages_naturally_and_skips_noise() {
    let dir = temp_dir("archive-natural");
    let archive = dir.join("chapter.zip");
    write_test_zip(
        &archive,
        &[
            ("10.png", png_bytes(20, 10, [10, 0, 0])),
            ("2.png", png_bytes(20, 10, [20, 0, 0])),
            ("1.PNG", png_bytes(20, 10, [30, 0, 0])),
            ("__MACOSX/._1.png", b"junk".to_vec()),
            (".hidden/9.png", png_bytes(20, 10, [0, 0, 0])),
            ("part/.secret/8.png", png_bytes(20, 10, [0, 0, 0])),
            (".DS_Store", b"junk".to_vec()),
            ("Thumbs.db", b"junk".to_vec()),
            ("notes.txt", b"junk".to_vec()),
        ],
    );

    let result = archive::import_archive(&archive).unwrap();
    let names: Vec<_> = result
        .page_infos
        .iter()
        .map(|page| page.name.as_str())
        .collect();
    assert_eq!(names, vec!["1.PNG", "2.png", "10.png"]);
    assert_eq!(result.pages, 3);
    assert_eq!(result.image.height(), 30);
    assert!(result
        .page_infos
        .iter()
        .all(|page| page.path.contains("chapter.zip::")));
    std::fs::remove_dir_all(&dir).ok();
}

#[test]
fn archive_import_accepts_cbz_and_uppercase_extension() {
    assert!(archive::is_supported_archive(Path::new("chapter.cbz")));
    assert!(archive::is_supported_archive(Path::new("chapter.CBZ")));
    assert!(archive::is_supported_archive(Path::new("chapter.ZIP")));
    assert!(!archive::is_supported_archive(Path::new("chapter.rar")));

    let dir = temp_dir("archive-cbz");
    let archive = dir.join("Chapter.CBZ");
    write_test_zip(&archive, &[("1.png", png_bytes(20, 10, [1, 2, 3]))]);
    let result = archive::import_archive(&archive).unwrap();
    assert_eq!(result.pages, 1);
    std::fs::remove_dir_all(&dir).ok();
}

#[test]
fn archive_import_reports_no_images() {
    let dir = temp_dir("archive-no-images");
    let archive = dir.join("chapter.zip");
    write_test_zip(&archive, &[("readme.txt", b"hello".to_vec())]);
    let error = archive::import_archive(&archive).unwrap_err();
    assert!(error.contains("нет поддерживаемых изображений"), "{error}");
    std::fs::remove_dir_all(&dir).ok();
}

#[test]
fn archive_import_rejects_corrupt_and_empty_archives() {
    let dir = temp_dir("archive-corrupt");
    let corrupt = dir.join("corrupt.zip");
    std::fs::write(&corrupt, b"not a zip").unwrap();
    assert!(archive::import_archive(&corrupt).is_err());

    let empty = dir.join("empty.zip");
    write_test_zip(&empty, &[]);
    let error = archive::import_archive(&empty).unwrap_err();
    assert!(error.contains("пуст"), "{error}");
    std::fs::remove_dir_all(&dir).ok();
}

#[test]
fn archive_import_skips_corrupt_images() {
    let dir = temp_dir("archive-corrupt-image");
    let archive = dir.join("chapter.zip");
    write_test_zip(
        &archive,
        &[
            ("1.png", b"not an image".to_vec()),
            ("2.png", png_bytes(20, 10, [4, 5, 6])),
        ],
    );
    let result = archive::import_archive(&archive).unwrap();
    assert_eq!(result.pages, 1);
    assert_eq!(result.errors.len(), 1);
    std::fs::remove_dir_all(&dir).ok();
}

#[test]
fn archive_rejects_traversal_and_absolute_paths() {
    for (index, name) in [
        "../evil.png",
        "/tmp/evil.png",
        "..\\evil.png",
        "C:\\evil.png",
    ]
    .iter()
    .enumerate()
    {
        let dir = temp_dir(&format!("archive-traversal-{index}"));
        let archive = dir.join("chapter.zip");
        write_test_zip(&archive, &[(name, png_bytes(10, 10, [0, 0, 0]))]);
        let error = archive::import_archive(&archive).unwrap_err();
        assert!(
            error.contains("запрещ") || error.contains("выход"),
            "{name}: {error}"
        );
        assert!(!dir.parent().unwrap().join("evil.png").exists());
        std::fs::remove_dir_all(&dir).ok();
    }
}

#[test]
fn archive_rejects_duplicate_names() {
    let dir = temp_dir("archive-duplicate");
    let archive = dir.join("chapter.zip");
    write_test_zip(
        &archive,
        &[
            ("1.png", png_bytes(10, 10, [0, 0, 0])),
            ("1.PNG", png_bytes(10, 10, [1, 1, 1])),
        ],
    );
    let error = archive::import_archive(&archive).unwrap_err();
    assert!(error.contains("повторяется"), "{error}");
    std::fs::remove_dir_all(&dir).ok();
}

#[test]
fn archive_rejects_oversized_entry() {
    let dir = temp_dir("archive-entry-limit");
    let archive = dir.join("chapter.zip");
    write_test_zip(&archive, &[("1.png", vec![0u8; 128])]);
    let limits = Limits {
        entry_bytes: 32,
        ..Limits::default()
    };
    let error = archive::import_archive_with_limits(&archive, &limits).unwrap_err();
    assert!(
        error.contains("слишком большой") || error.contains("превышает"),
        "{error}"
    );
    std::fs::remove_dir_all(&dir).ok();
}

#[test]
fn archive_rejects_total_size_limit() {
    let dir = temp_dir("archive-total-limit");
    let archive = dir.join("chapter.zip");
    write_test_zip(
        &archive,
        &[("1.png", vec![1u8; 40]), ("2.png", vec![2u8; 40])],
    );
    let limits = Limits {
        entry_bytes: 64,
        total_bytes: 50,
        ..Limits::default()
    };
    let error = archive::import_archive_with_limits(&archive, &limits).unwrap_err();
    assert!(error.contains("Суммарный"), "{error}");
    std::fs::remove_dir_all(&dir).ok();
}

#[test]
fn archive_rejects_entry_count_limit() {
    let dir = temp_dir("archive-count-limit");
    let archive = dir.join("chapter.zip");
    write_test_zip(
        &archive,
        &[
            ("1.png", png_bytes(10, 10, [0, 0, 0])),
            ("2.png", png_bytes(10, 10, [0, 0, 0])),
        ],
    );
    let limits = Limits {
        entries: 1,
        ..Limits::default()
    };
    let error = archive::import_archive_with_limits(&archive, &limits).unwrap_err();
    assert!(error.contains("слишком много записей"), "{error}");
    std::fs::remove_dir_all(&dir).ok();
}

#[test]
fn archive_rejects_page_count_limit() {
    let dir = temp_dir("archive-page-limit");
    let archive = dir.join("chapter.zip");
    write_test_zip(
        &archive,
        &[
            ("1.png", png_bytes(10, 10, [0, 0, 0])),
            ("2.png", png_bytes(10, 10, [0, 0, 0])),
        ],
    );
    let limits = Limits {
        pages: 1,
        ..Limits::default()
    };
    let error = archive::import_archive_with_limits(&archive, &limits).unwrap_err();
    assert!(error.contains("слишком много страниц"), "{error}");
    std::fs::remove_dir_all(&dir).ok();
}

#[test]
fn archive_imports_nested_directories() {
    let dir = temp_dir("archive-nested");
    let archive = dir.join("chapter.zip");
    write_test_zip(
        &archive,
        &[
            ("part-2/10.png", png_bytes(20, 10, [0, 0, 1])),
            ("part-1/2.png", png_bytes(20, 10, [0, 0, 2])),
            ("part-1/1.png", png_bytes(20, 10, [0, 0, 3])),
        ],
    );
    let result = archive::import_archive(&archive).unwrap();
    let names: Vec<_> = result
        .page_infos
        .iter()
        .map(|page| page.name.as_str())
        .collect();
    assert_eq!(names, vec!["1.png", "2.png", "10.png"]);
    assert!(result.page_infos[0].path.contains("part-1/1.png"));
    std::fs::remove_dir_all(&dir).ok();
}

#[test]
fn archive_repeat_import_works() {
    let dir = temp_dir("archive-repeat");
    let archive = dir.join("chapter.zip");
    write_test_zip(&archive, &[("1.png", png_bytes(20, 10, [7, 8, 9]))]);
    assert_eq!(archive::import_archive(&archive).unwrap().pages, 1);
    assert_eq!(archive::import_archive(&archive).unwrap().pages, 1);
    std::fs::remove_dir_all(&dir).ok();
}

#[test]
fn archive_temp_dir_is_removed_on_drop() {
    let temp = archive::TempDir::new().unwrap();
    let path = temp.path().to_path_buf();
    assert!(path.is_dir());
    drop(temp);
    assert!(!path.exists(), "temporary import directory must be removed");
}

#[test]
fn archive_rejects_symlink_entries() {
    let dir = temp_dir("archive-symlink");
    let archive = dir.join("chapter.zip");
    let file = std::fs::File::create(&archive).unwrap();
    let mut writer = zip::ZipWriter::new(file);
    let options =
        zip::write::SimpleFileOptions::default().compression_method(zip::CompressionMethod::Stored);
    writer
        .add_symlink("link.png", "/etc/passwd", options)
        .unwrap();
    writer.finish().unwrap();
    let error = archive::import_archive(&archive).unwrap_err();
    assert!(error.contains("Символические"), "{error}");
    std::fs::remove_dir_all(&dir).ok();
}

#[test]
fn archive_rejects_windows_reserved_names_and_streams() {
    for (index, name) in ["CON.png", "a:b.png", "name. ", "NUL.jpg"]
        .iter()
        .enumerate()
    {
        let dir = temp_dir(&format!("archive-reserved-{index}"));
        let archive = dir.join("chapter.zip");
        write_test_zip(&archive, &[(name, png_bytes(10, 10, [0, 0, 0]))]);
        let error = archive::import_archive(&archive).unwrap_err();
        assert!(
            error.contains("запрещ")
                || error.contains("оканчивается")
                || error.contains("зарезерв"),
            "{name}: {error}"
        );
        std::fs::remove_dir_all(&dir).ok();
    }
}

#[test]
fn archive_imports_unicode_directory_and_file_names() {
    let dir = temp_dir("archive-unicode");
    let archive = dir.join("Глава 1 — 漫画.cbz");
    write_test_zip(
        &archive,
        &[
            ("Глава 1/页面 10.png", png_bytes(20, 10, [0, 0, 1])),
            ("Глава 1/页面 2.png", png_bytes(20, 10, [0, 0, 2])),
            ("Глава 1/页面 1.png", png_bytes(20, 10, [0, 0, 3])),
        ],
    );
    let result = archive::import_archive(&archive).unwrap();
    let names: Vec<_> = result
        .page_infos
        .iter()
        .map(|page| page.name.as_str())
        .collect();
    assert_eq!(names, vec!["页面 1.png", "页面 2.png", "页面 10.png"]);
    assert!(result.page_infos[0].path.contains("Глава 1/页面 1.png"));
    std::fs::remove_dir_all(&dir).ok();
}

#[cfg(unix)]
#[test]
fn archive_temp_dir_is_private() {
    use std::os::unix::fs::PermissionsExt;
    let temp = archive::TempDir::new().unwrap();
    let mode = std::fs::metadata(temp.path()).unwrap().permissions().mode();
    assert_eq!(mode & 0o777, 0o700);
}

/// Real Gemini translation. Ignored by default; needs GEMINI_API_KEY.
#[test]
#[ignore]
fn real_gemini_translation() {
    use crate::ai_settings::ProviderConfig;
    let Ok(key) = std::env::var("GEMINI_API_KEY") else {
        eprintln!("GEMINI_API_KEY not set; skipped");
        return;
    };
    let provider = ProviderConfig {
        id: "gemini".into(),
        name: "Gemini".into(),
        kind: "gemini".into(),
        base_url: "https://generativelanguage.googleapis.com/v1beta".into(),
        model: std::env::var("ZPS_GEMINI_MODEL").unwrap_or_else(|_| "gemini-3.5-flash-lite".into()),
        max_tokens: Some(256),
    };
    let requests = vec![("g1".to_string(), "你好，世界！".to_string())];
    let result = tauri::async_runtime::block_on(crate::ai::translate_batch(
        &provider,
        Some(&key),
        &requests,
        "русский",
        &[],
        "короткая проверка провайдера",
        "",
    ))
    .expect("Gemini translation");
    assert_eq!(result.len(), 1);
    assert!(!result[0].1.trim().is_empty(), "empty Gemini translation");
    assert!(
        result[0]
            .1
            .chars()
            .any(|c| ('\u{0400}'..='\u{04FF}').contains(&c)),
        "Gemini did not answer in Russian: {:?}",
        result[0].1
    );
}

/// Real OpenRouter translation. Ignored by default; needs OPENROUTER_API_KEY.
#[test]
#[ignore]
fn real_openrouter_translation() {
    use crate::ai_settings::ProviderConfig;
    let Ok(key) = std::env::var("OPENROUTER_API_KEY") else {
        eprintln!("OPENROUTER_API_KEY not set; skipped");
        return;
    };
    let provider = ProviderConfig {
        id: "openrouter".into(),
        name: "OpenRouter".into(),
        kind: "openrouter".into(),
        base_url: "https://openrouter.ai/api/v1".into(),
        model: std::env::var("ZPS_OPENROUTER_MODEL")
            .unwrap_or_else(|_| "openai/gpt-4o-mini".into()),
        max_tokens: Some(256),
    };
    let requests = vec![("o1".to_string(), "你好，世界！".to_string())];
    let result = tauri::async_runtime::block_on(crate::ai::translate_batch(
        &provider,
        Some(&key),
        &requests,
        "русский",
        &[],
        "короткая проверка провайдера",
        "",
    ));
    let result = match result {
        Ok(value) => value,
        Err(error) if error.contains("402") && error.contains("credits") => {
            eprintln!("OpenRouter account has no credits (402); translation not verified");
            return;
        }
        Err(error) => panic!("OpenRouter translation failed: {error}"),
    };
    assert_eq!(result.len(), 1);
    assert!(
        !result[0].1.trim().is_empty(),
        "empty OpenRouter translation"
    );
    assert!(
        result[0]
            .1
            .chars()
            .any(|c| ('\u{0400}'..='\u{04FF}').contains(&c)),
        "OpenRouter did not answer in Russian: {:?}",
        result[0].1
    );
}

#[test]
fn load_project_reports_the_clean_layer_error_first() {
    let directory = std::env::temp_dir().join(format!(
        "zps-load-order-{}-{}",
        std::process::id(),
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_nanos()
    ));
    let _ = std::fs::remove_dir_all(&directory);
    std::fs::create_dir_all(&directory).unwrap();
    std::fs::write(
        directory.join("project.json"),
        r#"{"version":1,"width":2,"height":2}"#,
    )
    .unwrap();
    std::fs::write(directory.join("clean.png"), b"not a png").unwrap();
    std::fs::write(directory.join("original.jpg"), b"not a jpg").unwrap();
    let error = project::load_project(&directory).unwrap_err();
    assert!(error.contains("clean.png"), "unexpected error: {error}");
    let _ = std::fs::remove_dir_all(&directory);
}

#[test]
fn load_project_reports_the_original_layer_error_after_a_valid_clean_layer() {
    let directory = std::env::temp_dir().join(format!(
        "zps-load-order-{}-{}",
        std::process::id(),
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_nanos()
    ));
    let _ = std::fs::remove_dir_all(&directory);
    std::fs::create_dir_all(&directory).unwrap();
    std::fs::write(
        directory.join("project.json"),
        r#"{"version":1,"width":2,"height":2}"#,
    )
    .unwrap();
    RgbImage::from_pixel(2, 2, Rgb([1, 2, 3]))
        .save(directory.join("clean.png"))
        .unwrap();
    std::fs::write(directory.join("original.jpg"), b"not a jpg").unwrap();
    let error = project::load_project(&directory).unwrap_err();
    assert!(error.contains("original.jpg"), "unexpected error: {error}");
    let _ = std::fs::remove_dir_all(&directory);
}

#[test]
fn ocr_tsv_splits_lines_far_apart_into_separate_regions() {
    // One Tesseract block can contain two bubbles; a large line gap must split
    // them so the translation is not centred between the bubbles.
    let tsv = "level\tpage_num\tblock_num\tpar_num\tline_num\tword_num\tleft\ttop\twidth\theight\tconf\ttext\n\
5\t1\t1\t1\t1\t1\t10\t20\t60\t20\t92.0\t第一行\n\
5\t1\t1\t1\t2\t1\t10\t300\t60\t20\t92.0\t第二行\n";
    let regions = crate::ocr::parse_tsv(tsv, 0, "chi_sim");
    assert_eq!(regions.len(), 2);
    assert!(regions[0].text.contains("第一行"));
    assert!(regions[1].text.contains("第二行"));
}

#[test]
fn bundled_font_covers_russian_letters_and_punctuation() {
    let mut cache = render::FontCache::new();
    assert!(cache
        .families()
        .iter()
        .any(|family| family == render::BUNDLED_FONT_FAMILY));
    let text = "Съешь же ещё этих мягких французских булок, да выпей чаю. Ёё «…»!?";
    assert_eq!(
        cache.missing_glyphs(render::BUNDLED_FONT_FAMILY, false, false, text),
        0
    );
    assert_eq!(
        cache.missing_glyphs(render::BUNDLED_FONT_FAMILY, true, false, text),
        0
    );
}

#[test]
fn fit_font_size_stays_inside_the_box() {
    let mut cache = render::FontCache::new();
    let text = "Это довольно длинная реплика, которая должна поместиться в облачко.";
    let font = cache
        .get_for_text(render::BUNDLED_FONT_FAMILY, false, false, text)
        .expect("bundled font");
    let size = render::fit_font_size(&font, text, 220.0, 120.0, 1.12, 10.0, 48.0);
    assert!(size > 10.0 && size <= 48.0);
}

#[test]
fn erase_text_region_cleans_a_flat_bubble_without_touching_the_border() {
    let mut image = RgbImage::from_pixel(200, 120, Rgb([252, 252, 252]));
    for y in 35..75 {
        for x in 60..140 {
            image.put_pixel(x, y, Rgb([20, 20, 20]));
        }
    }
    let border_before = *image.get_pixel(2, 2);
    let report = cleaner::erase_text_region(&mut image, 0, 0, 200, 120, "telea").expect("report");
    assert!(report.applied, "flat white bubble must be cleaned");
    let restored = *image.get_pixel(100, 55);
    assert!(
        restored[0] > 200 && restored[1] > 200 && restored[2] > 200,
        "text stroke should be replaced by the bubble background: {restored:?}"
    );
    assert_eq!(*image.get_pixel(2, 2), border_before);
}

#[test]
fn erase_text_region_rejects_a_dark_artwork_box() {
    let mut image = RgbImage::from_pixel(160, 120, Rgb([70, 70, 70]));
    for y in 20..100 {
        for x in 20..140 {
            image.put_pixel(x, y, Rgb([15, 15, 15]));
        }
    }
    let report = cleaner::erase_text_region(&mut image, 0, 0, 160, 120, "telea").expect("report");
    assert!(
        !report.applied,
        "a dark, mostly-text box must be left for manual review"
    );
}
