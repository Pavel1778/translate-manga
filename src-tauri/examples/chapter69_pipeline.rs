//! Headless end-to-end run of the real scanlation pipeline.
//!
//! Uses the same library code as the Tauri commands: stitcher, ocr, ai, cleaner,
//! render and exporter. Configure it with environment variables:
//!
//!   CH69_CHAPTER      folder with the extracted pages (default /tmp/ch69/Глава_69)
//!   CH69_OUT          output folder (default /tmp/ch69/out)
//!   CH69_STAGE        all | ocr | translate | clean | export | post (default all)
//!   CH69_LANG         tesseract language (default chi_auto)
//!   CH69_BASE         provider base url (default https://generativelanguage.googleapis.com)
//!   CH69_KIND         provider kind (default gemini)
//!   CH69_MODEL        provider model (default gemini-3.5-flash-lite)
//!   CH69_API_KEY      provider key (falls back to GEMINI_API_KEY / OPENROUTER_API_KEY)
//!   CH69_BATCH        regions per translation request (default 6)
//!   CH69_PAGES        limit to the first N pages (default 0 = all)
//!   CH69_PAGES_LIST   comma separated 1-based page numbers (control run)
//!   CH69_FONT         font family for items (default "Balsamiq Sans")
//!
//! The pipeline is deliberately bubble-first: OCR regions are validated against
//! the page (a light, uniform bubble with dark strokes), split when one Tesseract
//! block spans two bubbles, unioned across page boundaries, re-read from an
//! upscaled crop when the first pass was partial, and only then translated. The
//! cleaner erases text strokes instead of diffusing a rectangle, and every item
//! is fitted with the real font metrics of a bundled Cyrillic-capable face.

use rayon::prelude::*;
use serde_json::{json, Value};
use std::collections::{BTreeMap, HashMap, HashSet};
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};
use zato_pereveli_studio_lib::ai_settings::ProviderConfig;
use zato_pereveli_studio_lib::{ai, cleaner, exporter, ocr, project, render, stitcher, util};

fn env_or(key: &str, default: &str) -> String {
    std::env::var(key)
        .ok()
        .filter(|value| !value.trim().is_empty())
        .unwrap_or_else(|| default.to_string())
}

fn is_cjk(ch: char) -> bool {
    matches!(
        ch as u32,
        0x3400..=0x4DBF | 0x4E00..=0x9FFF | 0x3040..=0x30FF | 0xAC00..=0xD7AF | 0xF900..=0xFAFF
    )
}

fn is_cjk_like(ch: char) -> bool {
    is_cjk(ch) || matches!(ch as u32, 0x3000..=0x303F | 0xFF00..=0xFF65)
}

fn cjk_count(text: &str) -> usize {
    text.chars().filter(|ch| is_cjk(*ch)).count()
}

fn has_cjk(text: &str) -> bool {
    text.chars().any(is_cjk)
}

fn is_watermark(text: &str) -> bool {
    const MARKERS: [&str; 35] = [
        "包子",
        "漫畫",
        "漫画",
        "漫云",
        "雲數據",
        "ACloud",
        "aclou",
        "http",
        "www",
        ".com",
        "工作室",
        "汉化",
        "漢化",
        "原著",
        "改编",
        "改編",
        "畅销",
        "暢銷",
        "作者",
        "出品",
        "版权",
        "版權",
        "爱奇艺",
        "iQIYI",
        "CULTURE",
        "BIANYUE",
        "变月",
        "變月",
        "翻译",
        "翻譯",
        "著作权",
        "著作權",
        "剧本",
        "主笔",
        "平台编辑",
    ];
    MARKERS.iter().any(|marker| text.contains(marker))
}

/// Drops strokes Tesseract reports on artwork and collapses spaces between CJK.
fn clean_text(text: &str) -> String {
    let mut filtered = String::new();
    for ch in text.chars() {
        let noise = matches!(
            ch,
            '|' | '\\' | '/' | '+' | '=' | '<' | '>' | '~' | '_' | '^' | '`'
        ) || matches!(
            ch as u32,
            0x2500..=0x257F | 0x25A0..=0x25FF | 0x2600..=0x26FF | 0x2190..=0x21FF
        ) || ch == '\u{FFFD}';
        if noise {
            continue;
        }
        filtered.push(ch);
    }
    let mut out = String::new();
    let mut pending_space = false;
    for ch in filtered.chars() {
        if ch.is_whitespace() {
            pending_space = true;
            continue;
        }
        if pending_space && !out.is_empty() {
            let prev = out.chars().last().unwrap_or(' ');
            if !(is_cjk_like(prev) && is_cjk_like(ch)) {
                out.push(' ');
            }
        }
        pending_space = false;
        out.push(ch);
    }
    out.split_whitespace()
        .filter(|token| token.chars().any(|ch| ch.is_alphanumeric() || is_cjk(ch)))
        .filter(|token| {
            // In a CJK line, a short Latin/digit token is almost always artwork
            // noise (`7`, `11`, `Nm`), not dialogue.
            let has_cjk = token.chars().any(is_cjk);
            has_cjk || token.chars().filter(|ch| ch.is_alphanumeric()).count() > 3
        })
        .collect::<Vec<_>>()
        .join(" ")
        .trim()
        .to_string()
}

#[derive(Clone, Debug)]
struct Region {
    page: usize,
    x: f32,
    y: f32,
    w: f32,
    h: f32,
    text: String,
    conf: f32,
}

#[derive(Clone, Debug)]
struct BoxStats {
    x: f32,
    y: f32,
    w: f32,
    h: f32,
    light_frac: f32,
    mask_frac: f32,
    text_is_dark: bool,
}

#[derive(Clone, Debug)]
struct Bubble {
    id: String,
    page: usize,
    x: f32,
    y: f32,
    w: f32,
    h: f32,
    text: String,
    conf: f32,
    place: (f32, f32, f32, f32),
    text_page: usize,
    cross_page: bool,
    reocr: bool,
    translation: String,
    status: String,
}

fn region_gap(a: &Region, b: &Region) -> (f32, f32) {
    let ax2 = a.x + a.w;
    let ay2 = a.y + a.h;
    let bx2 = b.x + b.w;
    let by2 = b.y + b.h;
    let gap_x = if ax2 < b.x {
        b.x - ax2
    } else if bx2 < a.x {
        a.x - bx2
    } else {
        0.0
    };
    let gap_y = if ay2 < b.y {
        b.y - ay2
    } else if by2 < a.y {
        a.y - by2
    } else {
        0.0
    };
    (gap_x, gap_y)
}

fn overlap_ratio(a: &Region, b: &Region) -> f32 {
    let left = a.x.max(b.x);
    let top = a.y.max(b.y);
    let right = (a.x + a.w).min(b.x + b.w);
    let bottom = (a.y + a.h).min(b.y + b.h);
    if right <= left || bottom <= top {
        return 0.0;
    }
    ((right - left) * (bottom - top)) / (a.w * a.h).min(b.w * b.h).max(1.0)
}

fn horizontal_overlap(a: &Region, b: &Region) -> f32 {
    let left = a.x.max(b.x);
    let right = (a.x + a.w).min(b.x + b.w);
    (right - left).max(0.0) / a.w.min(b.w).max(1.0)
}

fn merge_text(parts: &[Region]) -> String {
    let mut ordered = parts.to_vec();
    ordered.sort_by(|a, b| (a.y as i32, a.x as i32).cmp(&(b.y as i32, b.x as i32)));
    let mut text = String::new();
    let mut previous: Option<&Region> = None;
    for region in &ordered {
        if let Some(prev) = previous {
            let gap = region.y - (prev.y + prev.h);
            if gap > prev.h * 0.4 {
                text.push('\n');
            } else {
                text.push(' ');
            }
        }
        text.push_str(region.text.trim());
        previous = Some(region);
    }
    clean_text(&text)
}

/// Finds the densest run of non-empty bins, tolerating small gaps. Isolated
/// artwork strokes beside a bubble produce sparse columns; trimming them keeps
/// the box on the dialogue and stops the cleaner from widening into the art.
fn trim_density(counts: &[u32], threshold: u32, gap_tol: usize) -> (usize, usize) {
    let mut best = (0usize, counts.len().saturating_sub(1));
    let mut best_sum = 0u64;
    let mut start: Option<usize> = None;
    let mut last_dense = 0usize;
    let mut sum = 0u64;
    for (index, count) in counts.iter().enumerate() {
        if *count >= threshold {
            if start.is_none() {
                start = Some(index);
                sum = 0;
            }
            last_dense = index;
            sum += *count as u64;
        } else if let Some(begin) = start {
            if index - last_dense > gap_tol {
                if sum > best_sum {
                    best_sum = sum;
                    best = (begin, last_dense);
                }
                start = None;
            }
        }
    }
    if let Some(begin) = start {
        if sum > best_sum {
            best = (begin, last_dense);
        }
    }
    best
}

fn analyze_box(image: &image::RgbImage, x: f32, y: f32, w: f32, h: f32) -> Option<BoxStats> {
    let x0 = x.round().max(0.0) as u32;
    let y0 = y.round().max(0.0) as u32;
    let x1 = ((x + w).round() as i64).clamp(0, image.width() as i64) as u32;
    let y1 = ((y + h).round() as i64).clamp(0, image.height() as i64) as u32;
    if x1 <= x0 + 2 || y1 <= y0 + 2 {
        return None;
    }
    let width = x1 - x0;
    let height = y1 - y0;
    let mut histogram = [0u32; 256];
    for py in y0..y1 {
        for px in x0..x1 {
            let pixel = image.get_pixel(px, py);
            let luma = (0.299 * pixel[0] as f32 + 0.587 * pixel[1] as f32 + 0.114 * pixel[2] as f32)
                .round() as usize;
            histogram[luma.min(255)] += 1;
        }
    }
    let total = (width * height) as u32;
    let mut running = 0u32;
    let mut median = 128u8;
    for (value, count) in histogram.iter().enumerate() {
        running += count;
        if running * 2 >= total {
            median = value as u8;
            break;
        }
    }
    let mut dark = 0u32;
    for py in y0..y1 {
        for px in x0..x1 {
            let pixel = image.get_pixel(px, py);
            let luma = 0.299 * pixel[0] as f32 + 0.587 * pixel[1] as f32 + 0.114 * pixel[2] as f32;
            if luma <= 110.0 {
                dark += 1;
            }
        }
    }
    let dark_frac = dark as f32 / total.max(1) as f32;
    let text_is_dark = dark_frac <= 0.5;
    let threshold = if text_is_dark {
        (median as i32 - 25).clamp(40, 170) as f32
    } else {
        (median as i32 + 25).clamp(120, 240) as f32
    };
    let mut min_x = width;
    let mut min_y = height;
    let mut max_x = 0u32;
    let mut max_y = 0u32;
    let mut count = 0u32;
    for py in 0..height {
        for px in 0..width {
            let pixel = image.get_pixel(x0 + px, y0 + py);
            let luma = 0.299 * pixel[0] as f32 + 0.587 * pixel[1] as f32 + 0.114 * pixel[2] as f32;
            let is_text = if text_is_dark {
                luma <= threshold
            } else {
                luma >= threshold
            };
            if is_text {
                count += 1;
                min_x = min_x.min(px);
                min_y = min_y.min(py);
                max_x = max_x.max(px);
                max_y = max_y.max(py);
            }
        }
    }
    if count < 8 {
        return None;
    }
    // A character or a garment is a large solid blob in the same luminance
    // range as text. Keeping only glyph-sized connected components stops the
    // box from growing into the artwork (pages 20, 36, 43, 44).
    let mut mask = vec![false; (width * height) as usize];
    for py in 0..height {
        for px in 0..width {
            let pixel = image.get_pixel(x0 + px, y0 + py);
            let luma = 0.299 * pixel[0] as f32 + 0.587 * pixel[1] as f32 + 0.114 * pixel[2] as f32;
            let is_text = if text_is_dark {
                luma <= threshold
            } else {
                luma >= threshold
            };
            if is_text {
                mask[(py * width + px) as usize] = true;
            }
        }
    }
    let max_component_area = ((width * height) / 30).max(2500);
    let mut visited = vec![false; mask.len()];
    let mut kept_mask = vec![false; mask.len()];
    let mut kept_count = 0u32;
    let mut stack: Vec<(u32, u32)> = Vec::new();
    for py in 0..height {
        for px in 0..width {
            let index = (py * width + px) as usize;
            if !mask[index] || visited[index] {
                continue;
            }
            stack.clear();
            stack.push((px, py));
            visited[index] = true;
            let mut area = 0u32;
            let mut bx0 = px;
            let mut bx1 = px;
            let mut by0 = py;
            let mut by1 = py;
            let mut cells: Vec<(u32, u32)> = Vec::new();
            while let Some((cx, cy)) = stack.pop() {
                area += 1;
                bx0 = bx0.min(cx);
                bx1 = bx1.max(cx);
                by0 = by0.min(cy);
                by1 = by1.max(cy);
                cells.push((cx, cy));
                for dy in -1i32..=1 {
                    for dx in -1i32..=1 {
                        if dx == 0 && dy == 0 {
                            continue;
                        }
                        let nx = cx as i32 + dx;
                        let ny = cy as i32 + dy;
                        if nx < 0 || ny < 0 || nx >= width as i32 || ny >= height as i32 {
                            continue;
                        }
                        let ni = (ny as u32 * width + nx as u32) as usize;
                        if mask[ni] && !visited[ni] {
                            visited[ni] = true;
                            stack.push((nx as u32, ny as u32));
                        }
                    }
                }
            }
            let bw = bx1 - bx0 + 1;
            let bh = by1 - by0 + 1;
            if area >= 5
                && area <= max_component_area
                && bw <= (width as f32 * 0.6) as u32
                && bh <= (height as f32 * 0.6) as u32
            {
                for (cx, cy) in cells {
                    kept_mask[(cy * width + cx) as usize] = true;
                    kept_count += 1;
                }
            }
        }
    }
    if kept_count < 8 {
        return None;
    }
    let mut min_x = width;
    let mut min_y = height;
    let mut max_x = 0u32;
    let mut max_y = 0u32;
    for py in 0..height {
        for px in 0..width {
            if kept_mask[(py * width + px) as usize] {
                min_x = min_x.min(px);
                min_y = min_y.min(py);
                max_x = max_x.max(px);
                max_y = max_y.max(py);
            }
        }
    }
    let count = kept_count;
    let mut trimmed_min_x = min_x;
    let mut trimmed_max_x = max_x;
    let mut trimmed_min_y = min_y;
    let mut trimmed_max_y = max_y;
    // Horizontal dialogue benefits from trimming sparse artwork columns/rows.
    // Tall boxes are left intact: a vertical column has sparse rows and
    // trimming would keep only one glyph.
    if (max_x - min_x) >= (max_y - min_y) {
        let bw = (max_x - min_x + 1) as usize;
        let bh = (max_y - min_y + 1) as usize;
        let mut columns = vec![0u32; bw];
        let mut rows = vec![0u32; bh];
        for py in min_y..=max_y {
            for px in min_x..=max_x {
                let pixel = image.get_pixel(x0 + px, y0 + py);
                let luma =
                    0.299 * pixel[0] as f32 + 0.587 * pixel[1] as f32 + 0.114 * pixel[2] as f32;
                let is_text = if text_is_dark {
                    luma <= threshold
                } else {
                    luma >= threshold
                };
                if is_text {
                    columns[(px - min_x) as usize] += 1;
                    rows[(py - min_y) as usize] += 1;
                }
            }
        }
        let (col_start, col_end) =
            trim_density(&columns, (bh / 40).max(2) as u32, (bw / 20).max(6));
        let (row_start, row_end) = trim_density(&rows, (bw / 40).max(2) as u32, (bh / 20).max(6));
        if col_end > col_start {
            trimmed_min_x = min_x + col_start as u32;
            trimmed_max_x = min_x + col_end as u32;
        }
        if row_end > row_start {
            trimmed_min_y = min_y + row_start as u32;
            trimmed_max_y = min_y + row_end as u32;
        }
    }
    let pad = 5u32;
    let rx0 = (x0 + trimmed_min_x).saturating_sub(pad);
    let ry0 = (y0 + trimmed_min_y).saturating_sub(pad);
    let rx1 = (x0 + trimmed_max_x + pad).min(image.width() - 1);
    let ry1 = (y0 + trimmed_max_y + pad).min(image.height() - 1);
    if rx1 <= rx0 || ry1 <= ry0 {
        return None;
    }
    let mut light = 0u32;
    let mut samples = 0u32;
    for py in ry0..=ry1 {
        for px in rx0..=rx1 {
            let pixel = image.get_pixel(px, py);
            let luma = 0.299 * pixel[0] as f32 + 0.587 * pixel[1] as f32 + 0.114 * pixel[2] as f32;
            if luma >= 185.0 {
                light += 1;
            }
            samples += 1;
        }
    }
    let light_frac = light as f32 / samples.max(1) as f32;
    Some(BoxStats {
        x: rx0 as f32,
        y: ry0 as f32,
        w: (rx1 - rx0 + 1) as f32,
        h: (ry1 - ry0 + 1) as f32,
        light_frac,
        mask_frac: count as f32 / total.max(1) as f32,
        text_is_dark,
    })
}

fn refine_region(page_image: &image::RgbImage, page: usize, region: &Region) -> Option<Region> {
    if is_watermark(&region.text) {
        return None;
    }
    let stats = analyze_box(page_image, region.x, region.y, region.w, region.h)?;
    if stats.w < 10.0 || stats.h < 8.0 {
        return None;
    }
    // A tight box around two or three glyphs is mostly text by definition.
    // Only a large box that is mostly "text" is a pattern or clothing.
    if stats.mask_frac > 0.62 && stats.w * stats.h > 15_000.0 {
        return None;
    }
    if stats.text_is_dark {
        if stats.light_frac < 0.55 {
            return None;
        }
    } else if stats.light_frac > 0.45 {
        return None;
    }
    let cjk = cjk_count(&region.text);
    let has_punctuation = region
        .text
        .chars()
        .any(|ch| matches!(ch, '。' | '！' | '？' | '…' | '，' | ',' | '!' | '?'));
    if region.conf < 50.0 && cjk <= 4 && !has_punctuation {
        return None;
    }
    if cjk <= 2 && stats.w * stats.h > 14_000.0 && region.conf < 85.0 {
        return None;
    }
    let page_area = (page_image.width() * page_image.height()) as f32;
    if stats.w * stats.h > page_area * 0.30 && cjk < 8 {
        return None;
    }
    Some(Region {
        page,
        x: stats.x,
        y: stats.y,
        w: stats.w,
        h: stats.h,
        text: region.text.clone(),
        conf: region.conf,
    })
}

fn page_crop(
    stitched: &image::RgbImage,
    pages: &[stitcher::PageInfo],
    index: usize,
) -> image::RgbImage {
    let page = &pages[index];
    let y = page.y.min(stitched.height().saturating_sub(1));
    let height = page.height.min(stitched.height().saturating_sub(y)).max(1);
    let width = page.width.min(stitched.width()).max(1);
    image::imageops::crop_imm(stitched, 0, y, width, height).to_image()
}

fn ocr_page(
    page_image: &image::RgbImage,
    page: usize,
    y_offset: u32,
    language: &str,
) -> Vec<Region> {
    let mut regions: Vec<Region> = Vec::new();
    if let Ok(result) = ocr::recognize_page_multi(page_image, page, language) {
        for region in result.regions {
            regions.push(Region {
                page,
                x: region.x,
                y: region.y + y_offset as f32,
                w: region.w,
                h: region.h,
                text: clean_text(&region.text),
                conf: region.confidence,
            });
        }
    }
    // The best page pass can drop a cut-off bubble that a block pass still
    // sees. Add block/single-column reads and deduplicate by overlap.
    for lang in ["chi_sim", "chi_tra"] {
        for psm in ["6", "4"] {
            if let Ok(found) = ocr::recognize_raw(page_image, lang, psm) {
                for region in found {
                    let text = clean_text(&region.text);
                    if cjk_count(&text) == 0 {
                        continue;
                    }
                    regions.push(Region {
                        page,
                        x: region.x,
                        y: region.y + y_offset as f32,
                        w: region.w,
                        h: region.h,
                        text,
                        conf: region.confidence,
                    });
                }
            }
        }
    }
    regions.retain(|region| {
        cjk_count(&region.text) >= 1
            && region.conf >= 12.0
            && region.w >= 8.0
            && region.h >= 8.0
            && !is_watermark(&region.text)
    });
    // A block pass can return one box that contains two separate bubbles.
    // Drop such containers; the per-bubble reads are kept instead.
    let mut drop = vec![false; regions.len()];
    for i in 0..regions.len() {
        let outer = &regions[i];
        let mut inner_y: Vec<f32> = Vec::new();
        for j in 0..regions.len() {
            if i == j {
                continue;
            }
            let inner = &regions[j];
            if inner.x >= outer.x - 2.0
                && inner.x + inner.w <= outer.x + outer.w + 2.0
                && inner.y >= outer.y - 2.0
                && inner.y + inner.h <= outer.y + outer.h + 2.0
            {
                inner_y.push(inner.y);
            }
        }
        if inner_y.len() >= 2 {
            inner_y.sort_by(|a, b| a.partial_cmp(b).unwrap_or(std::cmp::Ordering::Equal));
            if inner_y.last().unwrap() - inner_y.first().unwrap() > 25.0 {
                drop[i] = true;
            }
        }
    }
    let regions: Vec<Region> = regions
        .into_iter()
        .enumerate()
        .filter(|(index, _)| !drop[*index])
        .map(|(_, region)| region)
        .collect();

    let score = |region: &Region| {
        let glyphs = region
            .text
            .chars()
            .filter(|ch| !ch.is_whitespace())
            .count()
            .max(1) as f32;
        let quality = cjk_count(&region.text) as f32 / glyphs;
        cjk_count(&region.text) as f32 * quality * (region.conf / 100.0 + 0.2)
    };
    let mut regions = regions;
    regions.sort_by(|a, b| {
        score(b)
            .partial_cmp(&score(a))
            .unwrap_or(std::cmp::Ordering::Equal)
    });
    let mut kept: Vec<Region> = Vec::new();
    for region in regions {
        if kept
            .iter()
            .any(|other| same_bubble(other, &region) || overlap_ratio(other, &region) > 0.72)
        {
            continue;
        }
        kept.push(region);
    }
    kept
}

fn same_bubble(a: &Region, b: &Region) -> bool {
    let (gap_x, gap_y) = region_gap(a, b);
    if gap_x > 10.0 || gap_y > 10.0 {
        return false;
    }
    let overlap = overlap_ratio(a, b);
    let h_overlap = horizontal_overlap(a, b);
    let top = a.y.max(b.y);
    let bottom = (a.y + a.h).min(b.y + b.h);
    let v_overlap = (bottom - top).max(0.0) / a.h.min(b.h).max(1.0);
    overlap > 0.05 || h_overlap > 0.25 || v_overlap > 0.25
}

fn cluster_regions(mut regions: Vec<Region>) -> Vec<Region> {
    let mut changed = true;
    while changed {
        changed = false;
        let mut merged: Vec<Region> = Vec::new();
        for region in regions.drain(..) {
            if let Some(index) = merged.iter().position(|other| same_bubble(other, &region)) {
                let other = &mut merged[index];
                let left = other.x.min(region.x);
                let top = other.y.min(region.y);
                let right = (other.x + other.w).max(region.x + region.w);
                let bottom = (other.y + other.h).max(region.y + region.h);
                let texts = [other.clone(), region.clone()];
                other.x = left;
                other.y = top;
                other.w = right - left;
                other.h = bottom - top;
                other.text = merge_text(&texts);
                other.conf = other.conf.min(region.conf);
                changed = true;
            } else {
                merged.push(region);
            }
        }
        regions = merged;
    }
    regions
}

fn otsu_binary(image: &image::RgbImage) -> image::RgbImage {
    let mut histogram = [0u32; 256];
    let mut gray = Vec::with_capacity((image.width() * image.height()) as usize);
    for pixel in image.pixels() {
        let luma = (0.299 * pixel[0] as f32 + 0.587 * pixel[1] as f32 + 0.114 * pixel[2] as f32)
            .round()
            .clamp(0.0, 255.0) as u8;
        histogram[luma as usize] += 1;
        gray.push(luma);
    }
    let total = gray.len() as f64;
    let mut sum = 0f64;
    for (value, count) in histogram.iter().enumerate() {
        sum += value as f64 * *count as f64;
    }
    let mut sum_b = 0f64;
    let mut weight_b = 0f64;
    let mut best = 0f64;
    let mut threshold = 128u8;
    for (value, count) in histogram.iter().enumerate() {
        weight_b += *count as f64;
        if weight_b == 0.0 {
            continue;
        }
        let weight_f = total - weight_b;
        if weight_f == 0.0 {
            break;
        }
        sum_b += value as f64 * *count as f64;
        let mean_b = sum_b / weight_b;
        let mean_f = (sum - sum_b) / weight_f;
        let between = weight_b * weight_f * (mean_b - mean_f).powi(2);
        if between > best {
            best = between;
            threshold = value as u8;
        }
    }
    let mut out = image::RgbImage::new(image.width(), image.height());
    for (index, luma) in gray.iter().enumerate() {
        let x = index as u32 % image.width();
        let y = index as u32 / image.width();
        let value = if *luma > threshold { 255 } else { 0 };
        out.put_pixel(x, y, image::Rgb([value, value, value]));
    }
    out
}

fn upscale(image: &image::RgbImage, factor: u32) -> image::RgbImage {
    image::imageops::resize(
        image,
        image.width() * factor,
        image.height() * factor,
        image::imageops::FilterType::Lanczos3,
    )
}

/// Re-reads a bubble from the stitched strip. Tesseract needs a larger input for
/// stylised CJK; a binary variant recovers the `只是……` line that the colour
/// pass loses on page 45/46. The best read wins by CJK count × confidence.
fn ocr_union(stitched: &image::RgbImage, x: f32, y: f32, w: f32, h: f32) -> Option<(String, f32)> {
    let pad = 10.0;
    let x0 = (x - pad).max(0.0) as u32;
    let y0 = (y - pad).max(0.0) as u32;
    let x1 = ((x + w + pad) as u32).min(stitched.width());
    let y1 = ((y + h + pad) as u32).min(stitched.height());
    if x1 <= x0 + 4 || y1 <= y0 + 4 {
        return None;
    }
    let crop = image::imageops::crop_imm(stitched, x0, y0, x1 - x0, y1 - y0).to_image();
    let factor = if (x1 - x0) * (y1 - y0) < 20_000 { 3 } else { 2 };
    let variants = [upscale(&crop, factor), upscale(&otsu_binary(&crop), factor)];
    let mut best: Option<(String, f32)> = None;
    for variant in variants {
        for lang in ["chi_sim", "chi_tra"] {
            for psm in ["6", "11"] {
                let Ok(found) = ocr::recognize_raw(&variant, lang, psm) else {
                    continue;
                };
                let mut regions: Vec<Region> = found
                    .into_iter()
                    .filter(|region| cjk_count(&region.text) >= 1)
                    .map(|region| Region {
                        page: 0,
                        x: region.x,
                        y: region.y,
                        w: region.w,
                        h: region.h,
                        text: clean_text(&region.text),
                        conf: region.confidence,
                    })
                    .filter(|region| cjk_count(&region.text) >= 1)
                    .collect();
                if regions.is_empty() {
                    continue;
                }
                regions.sort_by(|a, b| (a.y as i32, a.x as i32).cmp(&(b.y as i32, b.x as i32)));
                let text = merge_text(&regions);
                if cjk_count(&text) == 0 {
                    continue;
                }
                let conf = regions.iter().map(|r| r.conf).sum::<f32>() / regions.len() as f32;
                let glyphs = text.chars().filter(|ch| !ch.is_whitespace()).count().max(1) as f32;
                let quality = cjk_count(&text) as f32 / glyphs;
                let score = cjk_count(&text) as f32 * quality * (conf / 100.0 + 0.2);
                if best
                    .as_ref()
                    .map(|(_, best_score)| score > *best_score)
                    .unwrap_or(true)
                {
                    best = Some((text, conf));
                }
            }
        }
    }
    best
}

fn cluster_to_bubble(region: Region, index: usize) -> Bubble {
    Bubble {
        id: format!("bub-{index}"),
        page: region.page,
        x: region.x,
        y: region.y,
        w: region.w,
        h: region.h,
        text: region.text,
        conf: region.conf,
        place: (region.x, region.y, region.w, region.h),
        text_page: region.page,
        cross_page: false,
        reocr: false,
        translation: String::new(),
        status: "new".to_string(),
    }
}

fn target_has_cjk(text: &str) -> bool {
    has_cjk(text)
}

fn ends_with_ellipsis(text: &str) -> bool {
    let trimmed = text.trim_end();
    trimmed.ends_with("...") || trimmed.ends_with('…')
}

fn source_has_ellipsis(text: &str) -> bool {
    text.contains("...") || text.contains('…') || text.contains("……")
}

fn starts_lowercase(text: &str) -> bool {
    text.trim_start()
        .chars()
        .next()
        .map(|ch| ch.is_lowercase())
        .unwrap_or(false)
}

fn translation_is_bad(source: &str, target: &str) -> Option<&'static str> {
    let target = target.trim();
    if target.is_empty() {
        return Some("empty");
    }
    if target_has_cjk(target) {
        return Some("untranslated_cjk");
    }
    if ends_with_ellipsis(target) && !source_has_ellipsis(source) && source.chars().count() > 6 {
        return Some("truncated");
    }
    if starts_lowercase(target) && source.chars().count() > 4 {
        return Some("fragment");
    }
    if target.chars().count() * 5 < source.chars().count() && source.chars().count() > 10 {
        return Some("too_short");
    }
    None
}

fn translate_call(
    provider: &ProviderConfig,
    key: &str,
    requests: &[(String, String)],
    glossary: &[(String, String)],
    context: &str,
    instructions: &str,
) -> Result<Vec<(String, String)>, String> {
    let mut last_error = String::new();
    for attempt in 0..4 {
        match tauri::async_runtime::block_on(ai::translate_batch(
            provider,
            Some(key),
            requests,
            "русский",
            glossary,
            context,
            instructions,
        )) {
            Ok(pairs) => return Ok(pairs),
            Err(error) => {
                last_error = error;
                std::thread::sleep(Duration::from_secs(2 + attempt * 2));
            }
        }
    }
    Err(last_error)
}

fn translate_with_retry(
    provider: &ProviderConfig,
    key: &str,
    id: &str,
    source: &str,
    glossary: &[(String, String)],
    context: &str,
) -> Result<String, String> {
    let base_instructions = "Переведи реплику китайской маньхуа на естественный литературный русский. \
        Переводи реплику целиком, не обрывай предложение и не добавляй многоточие, если его нет в оригинале. \
        Не оставляй китайские иероглифы: имена собственные транслитерируй кириллицей по пиньиню. \
        Сохраняй смысл, эмоцию и краткость. Не добавляй пояснений и кавычек.";
    let requests = vec![(id.to_string(), source.to_string())];
    let first = translate_call(
        provider,
        key,
        &requests,
        glossary,
        context,
        base_instructions,
    );
    let mut text = match first {
        Ok(pairs) => pairs
            .into_iter()
            .find(|(key, _)| key == id)
            .map(|(_, value)| value)
            .unwrap_or_default(),
        Err(error) => return Err(error),
    };
    if translation_is_bad(source, &text).is_none() {
        return Ok(text);
    }
    let strict = format!(
        "{base_instructions} Предыдущий перевод был отклонён ({}). Переведи заново, полностью, без китайских символов и без обрыва.",
        translation_is_bad(source, &text).unwrap_or("quality")
    );
    let second = translate_call(provider, key, &requests, glossary, context, &strict);
    if let Ok(pairs) = second {
        if let Some((_, value)) = pairs.into_iter().find(|(key, _)| key == id) {
            if translation_is_bad(source, &value).is_none() {
                return Ok(value);
            }
            text = value;
        }
    }
    Ok(text)
}

fn main() {
    let chapter = PathBuf::from(env_or("CH69_CHAPTER", "/tmp/ch69/Глава_69"));
    let out = PathBuf::from(env_or("CH69_OUT", "/tmp/ch69/out"));
    let stage = env_or("CH69_STAGE", "all");
    let language = env_or("CH69_LANG", "chi_auto");
    let base_url = env_or("CH69_BASE", "https://generativelanguage.googleapis.com");
    let kind = env_or("CH69_KIND", "gemini");
    let model = env_or("CH69_MODEL", "gemini-3.5-flash");
    let api_key = std::env::var("CH69_API_KEY")
        .ok()
        .filter(|value| !value.trim().is_empty())
        .or_else(|| std::env::var("GEMINI_API_KEY").ok())
        .or_else(|| std::env::var("OPENROUTER_API_KEY").ok())
        .unwrap_or_default();
    let batch: usize = env_or("CH69_BATCH", "6").parse().unwrap_or(6);
    let page_limit: usize = env_or("CH69_PAGES", "0").parse().unwrap_or(0);
    let font_family = env_or("CH69_FONT", render::BUNDLED_FONT_FAMILY);
    let pages_list: HashSet<usize> = env_or("CH69_PAGES_LIST", "")
        .split(',')
        .filter_map(|value| value.trim().parse::<usize>().ok())
        .collect();

    std::fs::create_dir_all(&out).expect("create out dir");
    let mut report = json!({});
    let started = Instant::now();

    println!("== import ==");
    let t0 = Instant::now();
    let stitched = stitcher::stitch_folder(&chapter, false).expect("stitch folder");
    let import_ms = t0.elapsed().as_millis() as u64;
    println!(
        "pages={} width={} height={} errors={:?}",
        stitched.pages,
        stitched.image.width(),
        stitched.image.height(),
        stitched.errors
    );
    report["import"] = json!({
        "pages": stitched.pages,
        "width": stitched.image.width(),
        "height": stitched.image.height(),
        "elapsedMs": import_ms,
        "errors": stitched.errors,
        "warnings": stitched.warnings,
        "pagesInfo": stitched.page_infos,
    });

    let total_pages = if page_limit > 0 {
        page_limit.min(stitched.page_infos.len())
    } else {
        stitched.page_infos.len()
    };

    println!("== ocr ==");
    let t0 = Instant::now();
    let use_manifest = std::env::var("CH69_MANIFEST").is_ok();
    let page_indices: Vec<usize> = (0..total_pages)
        .filter(|index| pages_list.is_empty() || pages_list.contains(&(index + 1)))
        .collect();
    let page_results: Vec<(usize, Vec<Region>)> = if use_manifest {
        Vec::new()
    } else {
        page_indices
            .par_iter()
            .map(|index| {
                let page = &stitched.page_infos[*index];
                let crop = page_crop(&stitched.image, &stitched.page_infos, *index);
                let regions = ocr_page(&crop, *index, page.y, &language);
                (*index, regions)
            })
            .collect()
    };
    let ocr_ms = t0.elapsed().as_millis() as u64;

    let mut raw_region_count = 0usize;
    let mut per_page: Vec<Value> = Vec::new();
    let mut bubbles: Vec<Bubble> = Vec::new();
    let mut rejected = 0usize;
    for (index, regions) in page_results {
        raw_region_count += regions.len();
        let crop = page_crop(&stitched.image, &stitched.page_infos, index);
        let mut refined: Vec<Region> = Vec::new();
        for region in &regions {
            let local = Region {
                page: index,
                x: region.x,
                y: region.y - stitched.page_infos[index].y as f32,
                w: region.w,
                h: region.h,
                text: region.text.clone(),
                conf: region.conf,
            };
            match refine_region(&crop, index, &local) {
                Some(mut value) => {
                    value.y += stitched.page_infos[index].y as f32;
                    refined.push(value);
                }
                None => rejected += 1,
            }
        }
        let clustered = cluster_regions(refined);
        per_page.push(json!({
            "page": index + 1,
            "raw": regions.len(),
            "kept": clustered.len(),
            "rawList": regions.iter().map(|r| json!({
                "x": r.x, "y": r.y, "w": r.w, "h": r.h, "text": r.text, "confidence": r.conf
            })).collect::<Vec<_>>(),
            "regions": clustered.iter().map(|r| json!({
                "x": r.x, "y": r.y, "w": r.w, "h": r.h, "text": r.text, "confidence": r.conf
            })).collect::<Vec<_>>(),
        }));
        for region in clustered {
            let bubble = cluster_to_bubble(region, bubbles.len());
            bubbles.push(bubble);
        }
    }
    println!(
        "raw regions={} kept={} rejected={} in {}ms",
        raw_region_count,
        bubbles.len(),
        rejected,
        ocr_ms
    );

    // Cross-page bubbles: a cut-off bubble continues on the next page, so the
    // union is re-read from the stitched strip where the text is continuous.
    let mut cross_page = 0usize;
    let mut merged_indices: HashSet<usize> = HashSet::new();
    let mut extra_bubbles: Vec<Bubble> = Vec::new();
    for i in 0..bubbles.len() {
        if merged_indices.contains(&i) {
            continue;
        }
        let a = &bubbles[i];
        let page_a = &stitched.page_infos[a.page];
        let a_at_bottom = a.y + a.h >= (page_a.y + page_a.height) as f32 - 320.0;
        let a_at_top = a.y <= page_a.y as f32 + 70.0;
        if !a_at_bottom && !a_at_top {
            continue;
        }
        for j in 0..bubbles.len() {
            if i == j || merged_indices.contains(&j) {
                continue;
            }
            let b = &bubbles[j];
            let adjacent = if a_at_bottom {
                b.page == a.page + 1
            } else {
                b.page + 1 == a.page
            };
            if !adjacent {
                continue;
            }
            let (top, bottom) = if a.y <= b.y { (a, b) } else { (b, a) };
            let page_top = &stitched.page_infos[top.page];
            let top_at_bottom = top.y + top.h >= (page_top.y + page_top.height) as f32 - 320.0;
            let page_bottom = &stitched.page_infos[bottom.page];
            let bottom_at_top = bottom.y <= page_bottom.y as f32 + 70.0;
            if !top_at_bottom || !bottom_at_top {
                continue;
            }
            let ra = Region {
                page: top.page,
                x: top.x,
                y: top.y,
                w: top.w,
                h: top.h,
                text: String::new(),
                conf: 0.0,
            };
            let rb = Region {
                page: bottom.page,
                x: bottom.x,
                y: bottom.y,
                w: bottom.w,
                h: bottom.h,
                text: String::new(),
                conf: 0.0,
            };
            if horizontal_overlap(&ra, &rb) < 0.35 {
                continue;
            }
            let union_x = top.x.min(bottom.x);
            let union_y = top.y;
            let union_w = (top.x + top.w).max(bottom.x + bottom.w) - union_x;
            let union_h = (bottom.y + bottom.h) - union_y;
            let (text, conf) = ocr_union(&stitched.image, union_x, union_y, union_w, union_h)
                .unwrap_or_else(|| {
                    (
                        clean_text(&format!("{}\n{}", top.text, bottom.text)),
                        top.conf.min(bottom.conf),
                    )
                });
            merged_indices.insert(i);
            merged_indices.insert(j);
            extra_bubbles.push(Bubble {
                id: format!("bub-{}-{}", top.page, bottom.page),
                page: top.page,
                x: union_x,
                y: union_y,
                w: union_w,
                h: union_h,
                text,
                conf,
                place: (union_x, union_y, union_w, union_h),
                text_page: top.page,
                cross_page: true,
                reocr: true,
                translation: String::new(),
                status: "cross-page".to_string(),
            });
            cross_page += 1;
            break;
        }
    }
    let mut final_bubbles: Vec<Bubble> = bubbles
        .into_iter()
        .enumerate()
        .filter(|(index, _)| !merged_indices.contains(index))
        .map(|(_, bubble)| bubble)
        .collect();
    final_bubbles.extend(extra_bubbles);
    final_bubbles.sort_by(|a, b| (a.y as i32, a.x as i32).cmp(&(b.y as i32, b.x as i32)));
    for (index, bubble) in final_bubbles.iter_mut().enumerate() {
        bubble.id = format!("bub-{index}");
    }

    let mut reocr_count = 0usize;
    for bubble in final_bubbles.iter_mut() {
        if bubble.cross_page {
            continue;
        }
        let weak = cjk_count(&bubble.text) <= 3
            || bubble.conf < 65.0
            || bubble.text.contains(';')
            || bubble.text.chars().count() < 4;
        if !weak {
            continue;
        }
        if let Some((text, conf)) =
            ocr_union(&stitched.image, bubble.x, bubble.y, bubble.w, bubble.h)
        {
            let old_score = cjk_count(&bubble.text) as f32 * (bubble.conf / 100.0 + 0.2);
            let new_score = cjk_count(&text) as f32 * (conf / 100.0 + 0.2);
            if cjk_count(&text) > cjk_count(&bubble.text)
                || (cjk_count(&text) == cjk_count(&bubble.text) && new_score > old_score)
            {
                bubble.text = text;
                bubble.conf = conf;
                bubble.reocr = true;
                reocr_count += 1;
            }
        }
    }

    // Optional curated manifest. OCR is the ceiling on stylised/cut CJK, so a
    // reviewed manifest can supply the exact text and box for a bubble (or a
    // human translation). The rest of the pipeline is unchanged, which keeps
    // rendering, cleaning and export reproducible.
    if let Ok(path) = std::env::var("CH69_MANIFEST") {
        if let Ok(text) = std::fs::read_to_string(&path) {
            if let Ok(entries) = serde_json::from_str::<Value>(&text) {
                if let Some(list) = entries.as_array() {
                    let mut curated: Vec<Bubble> = Vec::new();
                    for entry in list {
                        let page = entry["page"].as_u64().unwrap_or(1) as usize - 1;
                        if page >= stitched.page_infos.len() {
                            continue;
                        }
                        let x = entry["x"].as_f64().unwrap_or(0.0) as f32;
                        let y = entry["y"].as_f64().unwrap_or(0.0) as f32;
                        let w = entry["w"].as_f64().unwrap_or(0.0) as f32;
                        let h = entry["h"].as_f64().unwrap_or(0.0) as f32;
                        if w <= 0.0 || h <= 0.0 {
                            continue;
                        }
                        let mut place = (x, y, w, h);
                        let mut text_page = page;
                        let mut crosses = false;
                        if page + 1 < stitched.page_infos.len() {
                            let seam = stitched.page_infos[page + 1].y as f32;
                            if y < seam && y + h > seam {
                                crosses = true;
                                let top_h = seam - y;
                                let bottom_h = y + h - seam;
                                if top_h >= bottom_h {
                                    place = (x, y, w, (top_h - 2.0).max(24.0));
                                    text_page = page;
                                } else {
                                    place = (x, seam + 2.0, w, (bottom_h - 2.0).max(24.0));
                                    text_page = page + 1;
                                }
                            }
                        }
                        curated.push(Bubble {
                            id: entry["id"].as_str().unwrap_or("bub-manifest").to_string(),
                            page,
                            x,
                            y,
                            w,
                            h,
                            text: entry["text"].as_str().unwrap_or("").to_string(),
                            conf: entry["confidence"].as_f64().unwrap_or(100.0) as f32,
                            place,
                            text_page,
                            cross_page: crosses,
                            reocr: false,
                            translation: entry["translation"].as_str().unwrap_or("").to_string(),
                            status: "manifest".to_string(),
                        });
                    }
                    if !curated.is_empty() {
                        println!("manifest: {} curated bubbles", curated.len());
                        final_bubbles = curated;
                    }
                }
            }
        }
    }

    let bubbles_json: Vec<Value> = final_bubbles
        .iter()
        .map(|bubble| {
            json!({
                "id": bubble.id,
                "page": bubble.page + 1,
                "x": bubble.x, "y": bubble.y, "w": bubble.w, "h": bubble.h,
                "text": bubble.text,
                "confidence": bubble.conf,
                "crossPage": bubble.cross_page,
                "reocr": bubble.reocr,
            })
        })
        .collect();
    std::fs::write(
        out.join("ocr.json"),
        serde_json::to_string_pretty(&json!({
            "pages": per_page,
            "bubbles": bubbles_json,
            "rawRegions": raw_region_count,
            "rejected": rejected,
        }))
        .unwrap(),
    )
    .ok();
    report["ocr"] = json!({
        "pages": if use_manifest { total_pages } else { page_indices.len() },
        "rawRegions": raw_region_count,
        "bubbles": final_bubbles.len(),
        "rejected": rejected,
        "crossPageMerged": cross_page,
        "reocrImproved": reocr_count,
        "elapsedMs": ocr_ms,
        "perPage": per_page,
    });
    println!(
        "bubbles={} cross-page={} reocr={}",
        final_bubbles.len(),
        cross_page,
        reocr_count
    );

    println!("== translate ==");
    let provider = ProviderConfig {
        id: kind.clone(),
        name: kind.clone(),
        kind,
        base_url: base_url.clone(),
        model: model.clone(),
        max_tokens: Some(4096),
    };
    let glossary: Vec<(String, String)> = vec![
        ("杨娜".into(), "Ян На".into()),
        ("穆儿".into(), "Му Эр".into()),
        ("阿成".into(), "А Чэн".into()),
        ("三小姐".into(), "третья мисс".into()),
        ("嫁给我".into(), "выйди за меня замуж".into()),
        ("门禁".into(), "комендантский час".into()),
    ];
    let t0 = Instant::now();
    let mut translation_errors: Vec<String> = Vec::new();
    let mut translated_count = 0usize;
    if stage == "post" {
        if let Ok(cached) = std::fs::read_to_string(out.join("translations.json")) {
            if let Ok(map) = serde_json::from_str::<HashMap<String, String>>(&cached) {
                for bubble in final_bubbles.iter_mut() {
                    if let Some(value) = map.get(&bubble.id) {
                        bubble.translation = value.clone();
                        bubble.status = "cached".into();
                        translated_count += 1;
                    }
                }
            }
        }
    }
    if stage == "all" || stage == "translate" {
        let mut ordered: Vec<usize> = (0..final_bubbles.len()).collect();
        ordered.sort_by_key(|index| final_bubbles[*index].page);
        for chunk in ordered.chunks(batch.max(1)) {
            let page = final_bubbles[chunk[0]].page + 1;
            let context = format!(
                "Глава 70 китайской маньхуа, страница {page}. Соседние реплики: {}",
                chunk
                    .iter()
                    .map(|index| final_bubbles[*index].text.replace('\n', " "))
                    .collect::<Vec<_>>()
                    .join(" | ")
            );
            for index in chunk {
                let bubble = &final_bubbles[*index];
                if !bubble.translation.trim().is_empty() {
                    translated_count += 1;
                    continue;
                }
                match translate_with_retry(
                    &provider,
                    &api_key,
                    &bubble.id,
                    &bubble.text,
                    &glossary,
                    &context,
                ) {
                    Ok(text) => {
                        final_bubbles[*index].translation = text;
                        final_bubbles[*index].status = "translated".into();
                        translated_count += 1;
                    }
                    Err(error) => {
                        translation_errors.push(format!("{}: {error}", bubble.id));
                        final_bubbles[*index].status = "error".into();
                    }
                }
            }
            println!("translated page {page} ({} bubbles)", chunk.len());
        }
    }
    let translate_ms = t0.elapsed().as_millis() as u64;
    if stage != "ocr" && stage != "clean" && stage != "export" {
        let map: BTreeMap<String, String> = final_bubbles
            .iter()
            .filter(|bubble| !bubble.translation.is_empty())
            .map(|bubble| (bubble.id.clone(), bubble.translation.clone()))
            .collect();
        std::fs::write(
            out.join("translations.json"),
            serde_json::to_string_pretty(&map).unwrap_or_default(),
        )
        .ok();
    }
    report["translation"] = json!({
        "provider": provider.name,
        "model": model,
        "bubbles": final_bubbles.len(),
        "translated": translated_count,
        "errors": translation_errors,
        "elapsedMs": translate_ms,
    });
    println!(
        "translated {}/{} bubbles in {}ms",
        translated_count,
        final_bubbles.len(),
        translate_ms
    );

    println!("== clean ==");
    let mut clean = stitched.image.clone();
    let mut erase_rejected: Vec<Value> = Vec::new();
    let mut erase_applied = 0usize;
    let t0 = Instant::now();
    for bubble in &final_bubbles {
        let pad = 4.0;
        let x = (bubble.x - pad).max(0.0) as i32;
        let y = (bubble.y - pad).max(0.0) as i32;
        let w = (bubble.w + pad * 2.0) as u32;
        let h = (bubble.h + pad * 2.0) as u32;
        match cleaner::erase_text_region(&mut clean, x, y, w, h, "telea") {
            Some(stats) if stats.applied => erase_applied += 1,
            Some(stats) => erase_rejected.push(json!({
                "id": bubble.id, "page": bubble.page + 1,
                "maskFraction": stats.mask_fraction,
                "backgroundLuma": stats.background_luma,
            })),
            None => erase_rejected.push(json!({"id": bubble.id, "page": bubble.page + 1})),
        }
    }
    let clean_ms = t0.elapsed().as_millis() as u64;
    report["cleaning"] = json!({
        "bubbles": final_bubbles.len(),
        "applied": erase_applied,
        "rejected": erase_rejected,
        "elapsedMs": clean_ms,
    });
    println!("erased {} / {} boxes", erase_applied, final_bubbles.len());

    let mut fonts = render::FontCache::new();
    let mut items: Vec<Value> = Vec::new();
    let mut min_font = f32::MAX;
    let mut max_font = 0f32;
    let mut overflow: Vec<Value> = Vec::new();
    let mut untranslated_cjk = 0usize;
    let mut truncated = 0usize;
    let mut fragment = 0usize;
    let mut skipped = 0usize;
    for bubble in &final_bubbles {
        let translation = bubble.translation.trim();
        if translation.is_empty() {
            skipped += 1;
            continue;
        }
        if let Some(kind) = translation_is_bad(&bubble.text, translation) {
            match kind {
                "untranslated_cjk" => untranslated_cjk += 1,
                "truncated" => truncated += 1,
                "fragment" => fragment += 1,
                _ => {}
            }
        }
        if target_has_cjk(translation) {
            untranslated_cjk += 1;
            skipped += 1;
            continue;
        }
        let Some(font) = fonts.get_for_text(&font_family, false, false, translation) else {
            skipped += 1;
            continue;
        };
        let padding = 5.0;
        let (place_x, place_y, place_w, place_h) = bubble.place;
        let text_page = &stitched.page_infos[bubble.text_page];
        let page_width = text_page.width as f32;
        let page_bottom = (text_page.y + text_page.height) as f32;
        let item_x = (place_x - 10.0).max(0.0);
        let base_w = ((place_w + 20.0).max(30.0)).min((page_width - item_x - 12.0).max(30.0));
        let mut item_y = if bubble.cross_page {
            place_y + 1.0
        } else {
            place_y - 8.0
        };
        let mut base_h = if bubble.cross_page {
            (place_h - 2.0).max(24.0)
        } else {
            (place_h + 16.0).max(24.0)
        };
        if item_y + base_h > page_bottom - 2.0 {
            base_h = (page_bottom - item_y - 2.0).max(24.0);
        }
        if item_y < text_page.y as f32 {
            item_y = text_page.y as f32 + 1.0;
        }
        let line_spacing = 1.12;
        let mut font_size = render::fit_font_size(
            &font,
            translation,
            base_w - padding * 2.0,
            base_h - padding * 2.0,
            line_spacing,
            12.0,
            48.0,
        );
        if font_size <= 12.5 {
            font_size = render::fit_font_size(
                &font,
                translation,
                base_w - padding * 2.0,
                base_h * 1.35 - padding * 2.0,
                line_spacing,
                12.0,
                48.0,
            );
            if font_size <= 12.5 {
                overflow
                    .push(json!({"id": bubble.id, "page": bubble.page + 1, "fontSize": font_size}));
            }
        }
        min_font = min_font.min(font_size);
        max_font = max_font.max(font_size);
        items.push(json!({
            "id": format!("item-{}", bubble.id),
            "kind": "text",
            "name": format!("p{}", bubble.text_page + 1),
            "x": item_x,
            "y": item_y,
            "w": base_w,
            "h": base_h,
            "rotation": 0,
            "text": translation,
            "fontFamily": font_family,
            "fontSize": font_size,
            "bold": false,
            "italic": false,
            "color": "#111111",
            "strokeColor": "#ffffff",
            "strokeWidth": 0,
            "shadow": false,
            "align": "center",
            "verticalAlign": "middle",
            "lineSpacing": line_spacing,
            "padding": padding,
            "autoFit": false,
            "bgColor": "#ffffff",
            "bgAlpha": 0,
            "opacity": 1,
            "layer": "text",
            "page": bubble.page + 1,
        }));
    }
    std::fs::write(
        out.join("items.json"),
        serde_json::to_string_pretty(&items).unwrap(),
    )
    .ok();

    let mut missing_glyphs = 0usize;
    for item in &items {
        let text = item["text"].as_str().unwrap_or("");
        missing_glyphs += fonts.missing_glyphs(&font_family, false, false, text);
    }
    report["layout"] = json!({
        "items": items.len(),
        "skipped": skipped,
        "minFontSize": if min_font.is_finite() { json!(min_font) } else { json!(0) },
        "maxFontSize": max_font,
        "overflow": overflow,
        "missingGlyphs": missing_glyphs,
        "untranslatedCjk": untranslated_cjk,
        "truncated": truncated,
        "fragment": fragment,
    });

    println!("== project ==");
    let project_path = out.join("chapter70.zpsproj");
    let layers = json!({"original": true, "clean": true, "shapes": true, "text": true});
    let meta = json!({"title": "Глава 70", "chapter": 70});
    let saved = project::save_project(
        &project_path,
        &clean,
        &stitched.image,
        &items,
        &layers,
        &meta,
    )
    .expect("save project");
    let loaded = project::load_project(&saved).expect("load project");
    report["project"] = json!({
        "path": saved.display().to_string(),
        "items": loaded.items.len(),
        "roundtripOk": loaded.items.len() == items.len()
            && loaded.clean.width() == clean.width()
            && loaded.clean.height() == clean.height(),
    });

    println!("== export ==");
    let pages_dir = out.join("pages");
    let pdf_dir = out.join("pdf");
    let pages: Vec<(u32, u32, u32)> = stitched
        .page_infos
        .iter()
        .map(|page| (page.y, page.height, page.width))
        .collect();
    let mut export_report = json!({});
    let export = |format: &str, dir: &Path| {
        let options = exporter::ExportOptions {
            format: format.to_string(),
            max_height: 1600,
            quality: 92,
            scale: 1.0,
            zip: false,
            archive_name: "Глава_70".to_string(),
            page_index: None,
            mobile_width: Some(720),
            text_boost: Some(1.2),
            page_wise: true,
            page_start: None,
            page_end: None,
        };
        let t0 = Instant::now();
        match exporter::export_pages(&clean, &items, dir, &options, &pages) {
            Ok(result) => {
                println!("export {format}: {} files", result.files.len());
                json!({
                    "files": result.files.len(),
                    "path": result.files.first().map(|p| p.display().to_string()),
                    "elapsedMs": t0.elapsed().as_millis() as u64,
                })
            }
            Err(error) => {
                println!("export {format} failed: {error}");
                json!({"error": error})
            }
        }
    };
    if stage == "all" || stage == "export" || stage == "post" {
        export_report["png"] = export("png", &pages_dir);
        export_report["pdf"] = export("pdf", &pdf_dir);
        let mut canvas = util::rgba_region(&clean, 0, 0, clean.width(), clean.height());
        render::render_items(&mut canvas, &items, 0, &mut fonts);
        let long_path = out.join("Глава_70_длинный.png");
        let long_ok = image::DynamicImage::ImageRgba8(canvas)
            .to_rgb8()
            .save(&long_path)
            .is_ok();
        export_report["long"] = json!({"path": long_path.display().to_string(), "ok": long_ok});
    }
    report["exports"] = export_report;
    report["elapsedMs"] = json!(started.elapsed().as_millis() as u64);
    std::fs::write(
        out.join("report.json"),
        serde_json::to_string_pretty(&report).unwrap(),
    )
    .ok();
    println!("done in {}ms", started.elapsed().as_millis());
}
