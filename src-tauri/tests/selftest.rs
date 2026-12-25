//! Headless self-verification for the parts of the app that do not need a GUI:
//! the export matrix, project save/load roundtrip, and the per-document
//! autosave/recovery pipeline. Runs in the normal `cargo test` suite (not
//! ignored) so `scripts/verify_all.sh` can rely on it.

use image::{Rgb, RgbImage};
use serde_json::json;
use std::path::{Path, PathBuf};

use zato_pereveli_studio_lib::{exporter, project, recovery};

fn temp_dir(name: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("zps-selftest-{}-{name}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    dir
}

fn options(format: &str) -> exporter::ExportOptions {
    exporter::ExportOptions {
        format: format.to_string(),
        max_height: 4000,
        quality: 90,
        scale: 1.0,
        zip: false,
        archive_name: "selftest".to_string(),
        page_index: None,
        mobile_width: None,
        text_boost: None,
        page_wise: false,
        page_start: None,
        page_end: None,
    }
}

fn magic(path: &Path) -> Vec<u8> {
    let bytes = std::fs::read(path).expect("read file");
    assert!(!bytes.is_empty(), "empty export: {}", path.display());
    bytes[..bytes.len().min(4)].to_vec()
}

fn strip() -> (RgbImage, Vec<(u32, u32, u32)>) {
    // 200x600 = three 200x200 pages with distinct solid colours.
    let mut image = RgbImage::new(200, 600);
    let colours = [[200, 10, 10], [10, 200, 10], [10, 10, 200]];
    for (_x, y, pixel) in image.enumerate_pixels_mut() {
        let page = (y / 200) as usize;
        let c = colours[page.min(2)];
        *pixel = Rgb([c[0], c[1], c[2]]);
    }
    (image, vec![(0, 200, 200), (200, 200, 200), (400, 200, 200)])
}

#[test]
fn export_matrix_writes_valid_files() {
    let (image, pages) = strip();
    let items: Vec<serde_json::Value> = Vec::new();

    let cases: [(&str, &[u8], bool); 6] = [
        ("jpg-parts", &[0xFF, 0xD8], false),
        ("png", &[0x89, 0x50, 0x4E, 0x47], false),
        ("zip", &[0xFF, 0xD8], true),
        ("cbz", &[0xFF, 0xD8], true),
        ("jpg-long", &[0xFF, 0xD8], false),
        ("mobile", &[0xFF, 0xD8], false),
    ];
    for (format, expected_magic, expect_zip) in cases {
        let dir = temp_dir(format);
        let result = exporter::export_chapter_v2(&image, &items, &dir, &options(format), 0)
            .unwrap_or_else(|error| panic!("{format}: {error}"));
        assert!(!result.files.is_empty(), "{format}: no files");
        for file in &result.files {
            assert_eq!(
                &magic(file)[..expected_magic.len()],
                expected_magic,
                "{format}: bad magic"
            );
        }
        if format == "jpg-long" {
            assert_eq!(result.files.len(), 1, "jpg-long should be one file");
        }
        if expect_zip {
            let zip = result.zip_path.expect("zip path");
            assert_eq!(
                &magic(&zip)[..4],
                &[0x50, 0x4B, 0x03, 0x04],
                "{format}: bad zip"
            );
        }
        let _ = std::fs::remove_dir_all(&dir);
    }

    // PSD is page-wise.
    let dir = temp_dir("psd");
    let mut opts = options("psd");
    opts.page_wise = true;
    let result = exporter::export_pages(&image, &items, &dir, &opts, &pages).expect("psd export");
    assert_eq!(result.files.len(), 3, "psd: one file per page");
    for file in &result.files {
        assert_eq!(&magic(file)[..4], b"8BPS", "psd: bad magic");
    }
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn project_save_load_roundtrip_preserves_content() {
    let dir = temp_dir("project");
    let clean = RgbImage::from_pixel(40, 30, Rgb([12, 34, 56]));
    let original = RgbImage::from_pixel(40, 30, Rgb([1, 2, 3]));
    let items = vec![json!({"id":"t1","kind":"text","text":"привет","x":1,"y":2,"w":10,"h":5})];
    let layers = json!({"original": true, "clean": true});
    let meta = json!({"title":"SelfTest","translations":[{"id":"x","target":"hi"}]});
    let saved =
        project::save_project(&dir, &clean, &original, &items, &layers, &meta).expect("save");
    let loaded = project::load_project(&saved).expect("load");
    assert_eq!(loaded.clean.dimensions(), (40, 30));
    assert_eq!(loaded.items.len(), 1);
    assert_eq!(
        loaded.meta.get("title").and_then(|v| v.as_str()),
        Some("SelfTest")
    );
    assert_eq!(
        loaded
            .meta
            .get("translations")
            .and_then(|v| v.as_array())
            .map(|a| a.len()),
        Some(1)
    );
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn per_document_autosave_and_recovery_roundtrip() {
    let data = temp_dir("data");
    std::fs::create_dir_all(&data).unwrap();
    // This integration test is a separate process from the lib unit tests, so
    // setting the data dir here is isolated.
    std::env::set_var("ZPS_DATA_DIR", &data);

    let clean = RgbImage::from_pixel(20, 20, Rgb([5, 6, 7]));
    let items = vec![json!({"id":"a1","kind":"text","text":"ocr-src"})];
    let layers = json!({});
    let meta = json!({"title":"RecoverMe"});
    let autosave = project::autosave_path_for("doc-selftest").expect("autosave path");
    project::save_project(&autosave, &clean, &clean, &items, &layers, &meta).expect("autosave");

    recovery::save_session(vec![recovery::SessionDoc {
        doc_id: "doc-selftest".to_string(),
        title: "RecoverMe".to_string(),
        kind: "project".to_string(),
        project_path: None,
        source_path: None,
        active: true,
        order: 0,
        clean: false,
        updated_at: 0,
        workspace: None,
    }])
    .expect("session");

    let list = recovery::recovery_list();
    let entry = list
        .iter()
        .find(|entry| entry.doc_id == "doc-selftest")
        .expect("recovery entry");
    assert!(entry.valid, "recovery entry should be valid");
    assert_eq!(entry.title, "RecoverMe");

    let loaded = recovery::recover_doc("doc-selftest").expect("recover");
    assert_eq!(
        loaded.meta.get("title").and_then(|v| v.as_str()),
        Some("RecoverMe")
    );
    assert_eq!(loaded.items.len(), 1);

    recovery::discard_doc("doc-selftest").expect("discard");
    assert!(!recovery::recovery_list()
        .iter()
        .any(|e| e.doc_id == "doc-selftest"));
    std::env::remove_var("ZPS_DATA_DIR");
    let _ = std::fs::remove_dir_all(&data);
}
