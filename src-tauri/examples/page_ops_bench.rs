//! Timing harness for page operations and IPC payload builders.
//!
//!   ZPS_BENCH_CHAPTER=/tmp/mts-data/Глава_69 \
//!     CARGO_TARGET_DIR=/tmp/target cargo run --release --locked --example page_ops_bench
//!
//! Every stage is timed with `Instant`; the output is meant to be copied into
//! docs/PERFORMANCE_AND_CROP_REWORK.md.
//!
//! Memory discipline: the strip is ~3 bytes per pixel (94 MB for chapter 69,
//! 892 MB for a 200-page 1200-wide chapter). `Document` needs two layers plus a
//! PNG snapshot pair, so every stage below drops its temporaries before the
//! next one starts instead of holding several copies at once.

use serde_json::json;
use std::path::PathBuf;
use std::time::{Duration, Instant};
use zato_pereveli_studio_lib::exporter;
use zato_pereveli_studio_lib::pages::{self, PageTransform};
use zato_pereveli_studio_lib::project;
use zato_pereveli_studio_lib::state::Document;
use zato_pereveli_studio_lib::stitcher;

fn env_path() -> PathBuf {
    std::env::var("ZPS_BENCH_CHAPTER")
        .unwrap_or_else(|_| "/tmp/mts-data/Глава_69".to_string())
        .into()
}

fn report(label: &str, elapsed: Duration, note: &str) {
    println!(
        "{label:<44} {:>9.2} ms   {note}",
        elapsed.as_secs_f64() * 1000.0
    );
}

fn timed<T>(label: &str, note: &str, task: impl FnOnce() -> T) -> T {
    let start = Instant::now();
    let value = task();
    report(label, start.elapsed(), note);
    value
}

fn main() {
    let folder = env_path();
    println!("chapter: {}", folder.display());

    let (image, infos) = timed("open chapter (decode + stitch)", "cold", || {
        let stitched = stitcher::stitch_folder(&folder, false).expect("stitch");
        println!(
            "strip: {}x{} px, {} pages, {} MP",
            stitched.image.width(),
            stitched.image.height(),
            stitched.pages,
            stitched.image.width() as u64 * stitched.image.height() as u64 / 1_000_000
        );
        (stitched.image, stitched.page_infos)
    });
    let width = image.width();
    let height = image.height();
    let page_count = infos.len();

    // Page-local crop: the editor path for "Обрезать по выделению".
    let page_index = page_count / 2;
    let page_crop = timed("crop_page (single page)", "1 run", || {
        pages::crop_page(&image, &infos, page_index, 40, 60, 700, 400).expect("crop_page")
    });
    drop(page_crop);

    let rotate = timed("transform_page rotate90", "1 run", || {
        pages::transform_page(&image, &infos, 0, PageTransform::Rotate90).expect("rotate")
    });
    drop(rotate);

    let trim = timed("transform_page trim", "1 run", || {
        pages::transform_page(&image, &infos, 0, PageTransform::Trim(8)).expect("trim")
    });
    drop(trim);

    let split = timed("split_page horizontal", "1 run", || {
        pages::split_page(
            &image,
            &infos,
            page_index,
            pages::SplitAxis::Horizontal,
            infos[page_index].height / 2,
            0,
        )
        .expect("split")
    });
    drop(split);

    let region = timed("crop_region (whole strip)", "1 run", || {
        pages::crop_region(&image, &infos, 0, height / 3, width, height / 3).expect("crop_region")
    });
    drop(region);

    // Undo snapshot cost, in a throwaway document that is dropped immediately.
    let undo_ms;
    {
        let mut doc = Document::new(
            image.clone(),
            "bench".into(),
            None,
            page_count,
            infos.clone(),
        );
        let start = Instant::now();
        doc.apply_page_operation(image.clone(), image.clone(), infos.clone(), "bench");
        report(
            "apply_page_operation (identical layers)",
            start.elapsed(),
            "2 zstd encodes after dedupe",
        );
        let start = Instant::now();
        let ok = doc.undo();
        let elapsed = start.elapsed();
        undo_ms = elapsed.as_secs_f64() * 1000.0;
        report(
            "undo page operation (zstd decode, in place)",
            elapsed,
            if ok { "ok" } else { "FAILED" },
        );
        drop(doc);
    }

    // End-to-end editor path on a document that owns its own layers.
    {
        let mut doc = Document::new(
            image.clone(),
            "bench".into(),
            None,
            page_count,
            infos.clone(),
        );
        let start = Instant::now();
        let (clean, original) = std::thread::scope(|scope| {
            let worker = scope.spawn(|| {
                pages::crop_page(&doc.clean, &doc.page_infos, page_index, 40, 60, 700, 400)
            });
            let original =
                pages::crop_page(&doc.original, &doc.page_infos, page_index, 40, 60, 700, 400);
            (worker.join().unwrap(), original)
        });
        let (new_clean, new_pages) = clean.expect("clean crop");
        let (new_original, _) = original.expect("original crop");
        doc.apply_page_operation(new_clean, new_original, new_pages, "crop_page");
        report(
            "END-TO-END crop_page (both layers + undo)",
            start.elapsed(),
            "what the UI blocks on",
        );
        drop(doc);
    }

    // IPC payloads.
    let tiles = timed("6 viewport tiles (RGBA payload)", "", || {
        let mut bytes = 0usize;
        for ty in 0..2u32 {
            for tx in 0..3u32 {
                let x = tx * 640;
                let y = ty * 640;
                if x >= width || y >= height {
                    continue;
                }
                let w = 640.min(width - x);
                let h = 640.min(height - y);
                bytes += pages::crop_imm_rgba(&image, x, y, w, h).len();
            }
        }
        bytes
    });
    println!("{:44} {} KB", "", tiles / 1024);

    let thumbs = timed("page thumbnails for the whole chapter", "", || {
        let mut bytes = 0usize;
        for index in 0..page_count {
            bytes += pages::page_thumbnail_rgba(&image, &infos, index, 160)
                .expect("thumb")
                .len();
        }
        bytes
    });
    println!("{:44} {} pages, {} KB", "", page_count, thumbs / 1024);

    let merged = timed("merge_pages vertical (2 pages)", "", || {
        pages::merge_pages(
            &image,
            &infos,
            &[page_index, page_index + 1],
            0,
            pages::MergeAxis::Vertical,
        )
        .expect("merge")
    });
    drop(merged);

    let export_dir = std::env::temp_dir().join("zps-bench-export");
    std::fs::remove_dir_all(&export_dir).ok();
    let page_rects: Vec<(u32, u32, u32)> = infos
        .iter()
        .map(|page| (page.y, page.height, page.width))
        .collect();
    let options = exporter::ExportOptions {
        format: "png".into(),
        max_height: 4000,
        quality: 90,
        scale: 1.0,
        zip: false,
        archive_name: "bench".into(),
        page_index: None,
        mobile_width: None,
        text_boost: None,
        page_wise: true,
        page_start: None,
        page_end: None,
    };
    let export = timed("export PNG (every page)", "", || {
        exporter::export_pages(&image, &[], &export_dir, &options, &page_rects).expect("export")
    });
    let export_bytes: u64 = export
        .files
        .iter()
        .map(|file| std::fs::metadata(file).map(|meta| meta.len()).unwrap_or(0))
        .sum();
    println!(
        "{:44} {} files, {} MB",
        "",
        export.files.len(),
        export_bytes / (1024 * 1024)
    );
    std::fs::remove_dir_all(&export_dir).ok();

    let slice_dir = std::env::temp_dir().join("zps-bench-slices");
    std::fs::remove_dir_all(&slice_dir).ok();
    let slice_options = exporter::ExportOptions {
        format: "jpg".into(),
        max_height: 4000,
        quality: 90,
        scale: 1.0,
        zip: false,
        archive_name: "bench".into(),
        page_index: None,
        mobile_width: None,
        text_boost: None,
        page_wise: true,
        page_start: None,
        page_end: None,
    };
    let slices = timed("export JPEG slices (max 4000)", "", || {
        exporter::export_chapter_v2(&image, &[], &slice_dir, &slice_options, 0)
            .expect("slice export")
    });
    println!("{:44} {} files", "", slices.files.len());
    std::fs::remove_dir_all(&slice_dir).ok();

    let mobile_dir = std::env::temp_dir().join("zps-bench-mobile");
    std::fs::remove_dir_all(&mobile_dir).ok();
    let mobile_options = exporter::ExportOptions {
        format: "mobile".into(),
        mobile_width: Some(720),
        ..slice_options.clone()
    };
    let mobile = timed("export mobile (720 px)", "", || {
        exporter::export_chapter_v2(&image, &[], &mobile_dir, &mobile_options, 0)
            .expect("mobile export")
    });
    println!("{:44} {} files", "", mobile.files.len());
    std::fs::remove_dir_all(&mobile_dir).ok();

    let psd_dir = std::env::temp_dir().join("zps-bench-psd");
    std::fs::remove_dir_all(&psd_dir).ok();
    let psd_options = exporter::ExportOptions {
        format: "psd".into(),
        ..slice_options.clone()
    };
    let psd = timed("export PSD (every page)", "", || {
        exporter::export_pages(&image, &[], &psd_dir, &psd_options, &page_rects).expect("psd")
    });
    println!("{:44} {} files", "", psd.files.len());
    std::fs::remove_dir_all(&psd_dir).ok();

    let project_dir = std::env::temp_dir().join("zps-bench-project.zpproj");
    std::fs::remove_dir_all(&project_dir).ok();
    let save = timed("save_project (both layers)", "", || {
        project::save_project(&project_dir, &image, &image, &[], &json!({}), &json!({}))
            .expect("save project")
    });
    drop(save);
    let opened = timed("load_project (both layers)", "", || {
        project::load_project(&project_dir).expect("load project")
    });
    drop(opened);
    std::fs::remove_dir_all(&project_dir).ok();

    let peak = peak_rss_mb();
    if peak > 0 {
        println!("{:44} {} MB", "peak resident memory", peak);
    }

    // Nightly CI sets these to catch memory/undo regressions with headroom.
    enforce_threshold("ZPS_BENCH_MAX_RSS_MB", peak as f64);
    enforce_threshold("ZPS_BENCH_MAX_UNDO_MS", undo_ms);
}

fn enforce_threshold(name: &str, value: f64) {
    let Ok(raw) = std::env::var(name) else {
        return;
    };
    let Ok(limit) = raw.parse::<f64>() else {
        eprintln!("FAIL: {name}='{raw}' is not a number");
        std::process::exit(2);
    };
    if value > limit {
        eprintln!("FAIL: {name}: {value:.0} > {limit:.0}");
        std::process::exit(1);
    }
    println!("{name}: {value:.0} <= {limit:.0} OK");
}

#[cfg(target_os = "linux")]
fn peak_rss_mb() -> u64 {
    // ru_maxrss is in kilobytes on Linux.
    std::fs::read_to_string("/proc/self/status")
        .ok()
        .and_then(|status| {
            status
                .lines()
                .find(|line| line.starts_with("VmHWM:"))
                .and_then(|line| line.split_whitespace().nth(1).map(str::to_string))
        })
        .and_then(|value| value.parse::<u64>().ok())
        .map(|kb| kb / 1024)
        .unwrap_or(0)
}

#[cfg(not(target_os = "linux"))]
fn peak_rss_mb() -> u64 {
    0
}
