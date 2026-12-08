//! Timing harness for page operations and IPC payload builders.
//!
//!   ZPS_BENCH_CHAPTER=/tmp/mts-data/Глава_69 \
//!     CARGO_TARGET_DIR=/tmp/target cargo run --release --locked --example page_ops_bench
//!
//! Every stage is timed with `Instant`; the output is meant to be copied into
//! docs/PERFORMANCE_AND_CROP_REWORK.md.

use image::RgbImage;
use std::path::PathBuf;
use std::time::{Duration, Instant};
use zato_pereveli_studio_lib::pages::{self, PageTransform};
use zato_pereveli_studio_lib::state::Document;
use zato_pereveli_studio_lib::stitcher;

/// The pre-rework `get_tile` body: bounds-checked `get_pixel` per pixel.
fn legacy_tile_bytes(image: &RgbImage, x: i32, y: i32, w: u32, h: u32) -> Vec<u8> {
    let x0 = x.clamp(0, image.width() as i32) as u32;
    let y0 = y.clamp(0, image.height() as i32) as u32;
    let width = w.min(4096).min(image.width().saturating_sub(x0)).max(1);
    let height = h.min(4096).min(image.height().saturating_sub(y0)).max(1);
    let mut bytes = Vec::with_capacity((width as u64 * height as u64 * 4) as usize);
    for row in 0..height {
        for column in 0..width {
            let pixel = image.get_pixel(x0 + column, y0 + row);
            bytes.extend_from_slice(&[pixel[0], pixel[1], pixel[2], 255]);
        }
    }
    bytes
}

/// The pre-rework `page_thumbnail` body: full page crop, then `thumbnail`.
fn legacy_thumbnail_bytes(image: &RgbImage, infos: &[stitcher::PageInfo], index: usize) -> Vec<u8> {
    let page = &infos[index];
    let max_width = 160u32;
    let width = page.width.max(1);
    let height = page.height.max(1);
    let y = page.y.min(image.height().saturating_sub(1));
    let crop_height = height.min(image.height() - y).max(1);
    let crop = image::imageops::crop_imm(image, 0, y, width, crop_height).to_image();
    let thumb_height =
        ((crop_height as f64 * max_width as f64 / width as f64).round() as u32).max(1);
    let thumb = image::imageops::thumbnail(&crop, max_width, thumb_height);
    let mut bytes = Vec::with_capacity(8 + thumb.width() as usize * thumb.height() as usize * 4);
    bytes.extend_from_slice(&thumb.width().to_le_bytes());
    bytes.extend_from_slice(&thumb.height().to_le_bytes());
    for pixel in thumb.pixels() {
        bytes.extend_from_slice(&[pixel[0], pixel[1], pixel[2], 255]);
    }
    bytes
}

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

fn best_of(runs: usize, mut task: impl FnMut()) -> Duration {
    let mut best = Duration::from_secs(u64::MAX);
    for _ in 0..runs {
        let start = Instant::now();
        task();
        best = best.min(start.elapsed());
    }
    best
}

fn main() {
    let folder = env_path();
    println!("chapter: {}", folder.display());

    let start = Instant::now();
    let stitched = stitcher::stitch_folder(&folder, false).expect("stitch");
    let stitch_time = start.elapsed();
    println!(
        "strip: {}x{} px, {} pages, {} MP",
        stitched.image.width(),
        stitched.image.height(),
        stitched.pages,
        stitched.image.width() as u64 * stitched.image.height() as u64 / 1_000_000
    );
    report("open chapter (decode + stitch)", stitch_time, "cold");

    let image = stitched.image;
    let infos = stitched.page_infos;
    let width = image.width();
    let height = image.height();

    // Document-level crop of the middle of the strip (the current behaviour of
    // "Обрезать по выделению").
    let crop_rect = (0u32, height / 3, width, height / 3);
    let crop_time = best_of(1, || {
        let _ = pages::crop_region(
            &image,
            &infos,
            crop_rect.0,
            crop_rect.1,
            crop_rect.2,
            crop_rect.3,
        )
        .expect("crop_region");
    });
    report("crop_region (whole strip)", crop_time, "1 run");

    // Rotate one page: the strip is rebuilt around it.
    let rotate_time = best_of(1, || {
        let _ = pages::transform_page(&image, &infos, 0, PageTransform::Rotate90).expect("rotate");
    });
    report("transform_page rotate90", rotate_time, "1 run");

    let trim_time = best_of(1, || {
        let _ = pages::transform_page(&image, &infos, 0, PageTransform::Trim(8)).expect("trim");
    });
    report("transform_page trim", trim_time, "1 run");

    let split_time = best_of(1, || {
        let _ = pages::split_page(
            &image,
            &infos,
            0,
            pages::SplitAxis::Horizontal,
            infos[0].height / 2,
            0,
        )
        .expect("split");
    });
    report("split_page horizontal", split_time, "1 run");

    // Crop one page: the editor path for "Обрезать по выделению".
    let page_crop_time = best_of(1, || {
        let _ = pages::crop_page(&image, &infos, 10, 40, 60, 700, 400).expect("crop_page");
    });
    report("crop_page (single page)", page_crop_time, "1 run");

    // Undo snapshot: what a single page operation costs in history encoding.
    // `clean == original` is the common case (nothing cleaned yet) and is
    // deduplicated; the second case forces four distinct encodes.
    let mut doc = Document::new(
        image.clone(),
        "bench".into(),
        None,
        infos.len(),
        infos.clone(),
    );
    let snapshot_start = Instant::now();
    doc.apply_page_operation(image.clone(), image.clone(), infos.clone(), "bench");
    let snapshot_time = snapshot_start.elapsed();
    report(
        "apply_page_operation (identical layers)",
        snapshot_time,
        "2 PNG encodes after dedupe",
    );

    let mut doc = Document::new(
        image.clone(),
        "bench".into(),
        None,
        infos.len(),
        infos.clone(),
    );
    let mut edited = image.clone();
    edited.put_pixel(0, 0, image::Rgb([1, 2, 3]));
    let snapshot_start = Instant::now();
    doc.apply_page_operation(edited.clone(), image.clone(), infos.clone(), "bench");
    let snapshot_time = snapshot_start.elapsed();
    report(
        "apply_page_operation (distinct layers)",
        snapshot_time,
        "4 PNG encodes, parallel",
    );

    let undo_start = Instant::now();
    let ok = doc.undo();
    report(
        "undo page operation (PNG decode)",
        undo_start.elapsed(),
        if ok { "2 full PNG decodes" } else { "failed" },
    );

    // End-to-end editor path: both layers rebuilt in parallel, then the undo
    // snapshot written. This is what the user waits for on "Обрезать".
    let mut doc = Document::new(
        image.clone(),
        "bench".into(),
        None,
        infos.len(),
        infos.clone(),
    );
    let e2e_start = Instant::now();
    let (clean_layer, original_layer) = std::thread::scope(|scope| {
        let worker =
            scope.spawn(|| pages::crop_page(&doc.clean, &doc.page_infos, 10, 40, 60, 700, 400));
        let original = pages::crop_page(&doc.original, &doc.page_infos, 10, 40, 60, 700, 400);
        (worker.join().unwrap(), original)
    });
    let (new_clean, new_pages) = clean_layer.unwrap();
    let (new_original, _) = original_layer.unwrap();
    doc.apply_page_operation(new_clean, new_original, new_pages, "crop_page");
    report(
        "END-TO-END crop_page (both layers + undo)",
        e2e_start.elapsed(),
        "what the UI blocks on",
    );

    // Tile payloads for the visible viewport at 100% zoom in a 1400x900 window.
    let legacy_tile_time = best_of(3, || {
        let mut bytes = 0usize;
        for ty in 0..2u32 {
            for tx in 0..2u32 {
                let x = tx * 640;
                let y = ty * 640;
                if x >= width || y >= height {
                    continue;
                }
                let w = 640.min(width - x);
                let h = 640.min(height - y);
                bytes += legacy_tile_bytes(&image, x as i32, y as i32, w, h).len();
            }
        }
        std::hint::black_box(bytes);
    });
    report(
        "6 viewport tiles (legacy get_pixel)",
        legacy_tile_time,
        "before",
    );

    let tile_time = best_of(3, || {
        let mut bytes = 0usize;
        for ty in 0..2u32 {
            for tx in 0..2u32 {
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
        std::hint::black_box(bytes);
    });
    report(
        "6 viewport tiles (row copy)",
        tile_time,
        &format!(
            "{}x faster",
            legacy_tile_time.as_secs_f64() / tile_time.as_secs_f64()
        ),
    );

    let legacy_thumb_time = best_of(1, || {
        let mut bytes = 0usize;
        for index in 0..infos.len() {
            bytes += legacy_thumbnail_bytes(&image, &infos, index).len();
        }
        std::hint::black_box(bytes);
    });
    report(
        "page thumbnails (legacy full crop)",
        legacy_thumb_time,
        "before",
    );

    let thumb_time = best_of(1, || {
        let mut bytes = 0usize;
        for index in 0..infos.len() {
            bytes += pages::page_thumbnail_rgba(&image, &infos, index, 160)
                .expect("thumb")
                .len();
        }
        std::hint::black_box(bytes);
    });
    report(
        "page thumbnails (cropped source)",
        thumb_time,
        &format!("{} pages", infos.len()),
    );

    let _ = (width, height);
}
