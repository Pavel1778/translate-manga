use crate::state::Document;
use crate::{cleaner, exporter, project, render, stitcher, util};
use image::{Rgb, RgbImage, Rgba, RgbaImage};
use serde_json::json;
use std::io::Read;
use std::path::PathBuf;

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
    let mut settings = crate::ai_settings::AiSettings::default();
    settings.active_provider = "missing".into();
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
    assert!(provider.model.len() > 0);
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
