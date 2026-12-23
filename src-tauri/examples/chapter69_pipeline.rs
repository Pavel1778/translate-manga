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
use zato_pereveli_studio_lib::dialogue::{self, DialogueRegion, PageSpan};
use zato_pereveli_studio_lib::glossary::{Glossary, GlossaryEntry, GlossaryKind};
use zato_pereveli_studio_lib::page_analysis::{self, AnalyzeOptions, CropMode, CropRect};
use zato_pereveli_studio_lib::qa::{self, ChapterQa, CleaningStats, PageQa, RegionQa};
use zato_pereveli_studio_lib::translation;
use zato_pereveli_studio_lib::vision::{self, RegionKind};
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
    clean_box: (f32, f32, f32, f32),
    text_page: usize,
    cross_page: bool,
    reocr: bool,
    translation: String,
    status: String,
    kind: RegionKind,
    speaker: Option<String>,
}

fn is_rolled_back(bubble: &Bubble) -> bool {
    matches!(
        bubble.status.as_str(),
        "partial-bubble" | "outline-damaged" | "cleaning-incomplete"
    )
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

/// Cheaper bubble re-read for candidate boxes: one upscaled colour pass and a
/// binary fallback only when the colour pass finds no CJK.
fn ocr_bubble(stitched: &image::RgbImage, x: f32, y: f32, w: f32, h: f32) -> Option<(String, f32)> {
    let pad = 8.0;
    let x0 = (x - pad).max(0.0) as u32;
    let y0 = (y - pad).max(0.0) as u32;
    let x1 = ((x + w + pad) as u32).min(stitched.width());
    let y1 = ((y + h + pad) as u32).min(stitched.height());
    if x1 <= x0 + 4 || y1 <= y0 + 4 {
        return None;
    }
    let crop = image::imageops::crop_imm(stitched, x0, y0, x1 - x0, y1 - y0).to_image();
    let factor = if (x1 - x0) * (y1 - y0) < 20_000 { 3 } else { 2 };
    let read = |variant: &image::RgbImage| -> Option<(String, f32)> {
        let mut best_local: Option<(String, f32)> = None;
        for lang in ["chi_sim", "chi_tra"] {
            let Ok(found) = ocr::recognize_raw(variant, lang, "6") else {
                continue;
            };
            let regions: Vec<Region> = found
                .into_iter()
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
            let text = merge_text(&regions);
            if cjk_count(&text) == 0 {
                continue;
            }
            let conf = regions.iter().map(|r| r.conf).sum::<f32>() / regions.len() as f32;
            let score = cjk_count(&text) as f32 * (conf / 100.0 + 0.2);
            if best_local
                .as_ref()
                .map(|(_, best_score)| score > *best_score)
                .unwrap_or(true)
            {
                best_local = Some((text, conf));
            }
        }
        best_local
    };
    let best = read(&upscale(&crop, factor));
    if best.is_some() {
        return best;
    }
    read(&upscale(&otsu_binary(&crop), factor))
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
        clean_box: (region.x, region.y, region.w, region.h),
        text_page: region.page,
        cross_page: false,
        reocr: false,
        translation: String::new(),
        status: "new".to_string(),
        kind: RegionKind::Speech,
        speaker: None,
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
    let mut providers = vec![provider.clone()];
    if provider.kind == "gemini" {
        let fallback = env_or("CH69_FALLBACK_MODEL", "gemini-3.5-flash");
        if fallback != provider.model {
            let mut candidate = provider.clone();
            candidate.model = fallback;
            providers.push(candidate);
        }
    }
    for candidate in &providers {
        for attempt in 0..3 {
            match tauri::async_runtime::block_on(ai::translate_batch(
                candidate,
                Some(key),
                requests,
                "русский",
                glossary,
                context,
                instructions,
            )) {
                Ok(pairs) => return Ok(pairs),
                Err(error) => {
                    last_error = format!("{}: {error}", candidate.model);
                    std::thread::sleep(Duration::from_secs(1 + attempt as u64 * 2));
                }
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
    glossary: &Glossary,
    context: &str,
    instructions: &str,
) -> Result<String, String> {
    let pairs = glossary.prompt_pairs(source, 24);
    let requests = vec![(id.to_string(), source.to_string())];
    let first = translate_call(provider, key, &requests, &pairs, context, instructions);
    let mut text = match first {
        Ok(pairs) => pairs
            .into_iter()
            .find(|(key, _)| key == id)
            .map(|(_, value)| value)
            .unwrap_or_default(),
        Err(error) => return Err(error),
    };
    text = translation::clean_model_output(&text);
    text = glossary.apply_locked(&text);
    if !translation::blocking(&translation::quality_issues(source, &text, None)) {
        return Ok(text);
    }
    let issues = translation::quality_issues(source, &text, None);
    let strict = format!(
        "{instructions}\nПредыдущий перевод отклонён ({issues:?}). Переведи заново, полностью,          без китайских символов, без обрыва и без пояснений."
    );
    let second = translate_call(provider, key, &requests, &pairs, context, &strict);
    if let Ok(pairs) = second {
        if let Some((_, value)) = pairs.into_iter().find(|(key, _)| key == id) {
            let value = translation::clean_model_output(&value);
            let value = glossary.apply_locked(&value);
            if !translation::blocking(&translation::quality_issues(source, &value, None)) {
                return Ok(value);
            }
            text = value;
        }
    }
    Ok(text)
}

/// Independent editorial pass. It uses a different instruction and a context
/// containing the source, the draft and the scene, not the translation prompt.
fn review_translation(
    provider: &ProviderConfig,
    key: &str,
    source: &str,
    draft: &str,
    scene: &str,
    glossary: &Glossary,
) -> Result<String, String> {
    if draft.trim().is_empty() {
        return Ok(draft.to_string());
    }
    let pairs = glossary.prompt_pairs(source, 24);
    let context = translation::review_context(source, draft, scene, &pairs);
    let requests = vec![("review".to_string(), source.to_string())];
    let pairs = translate_call(
        provider,
        key,
        &requests,
        &pairs,
        &context,
        translation::review_instructions(),
    )?;
    let reviewed = pairs
        .into_iter()
        .find(|(id, _)| id == "review")
        .map(|(_, text)| text)
        .unwrap_or_else(|| draft.to_string());
    let reviewed = translation::clean_model_output(&reviewed);
    let reviewed = glossary.apply_locked(&reviewed);
    if translation::blocking(&translation::quality_issues(source, &reviewed, None)) {
        Ok(draft.to_string())
    } else {
        Ok(reviewed)
    }
}

fn acceptable_ocr(text: &str, confidence: f32) -> bool {
    let cjk = cjk_count(text);
    if cjk == 0 {
        return false;
    }
    let short_reply = cjk <= 4
        && text
            .chars()
            .any(|ch| matches!(ch, '。' | '！' | '？' | '…' | '，' | ',' | '!' | '?'));
    let chars: Vec<char> = text
        .chars()
        .filter(|ch| !ch.is_whitespace() && !ch.is_ascii_punctuation())
        .collect();
    let all_same = chars.len() >= 2 && chars.windows(2).all(|pair| pair[0] == pair[1]);
    if all_same && !short_reply {
        return false;
    }
    if short_reply {
        confidence >= 35.0
    } else if cjk >= 2 {
        confidence >= 65.0
    } else {
        false
    }
}

fn border_dark_count(image: &image::RgbImage, bbox: CropRect) -> u32 {
    let x1 = (bbox.x + bbox.w).min(image.width());
    let y1 = (bbox.y + bbox.h).min(image.height());
    let band = 8u32;
    let mut count = 0u32;
    for y in bbox.y..y1 {
        for x in bbox.x..x1 {
            let near_border =
                x < bbox.x + band || x + band >= x1 || y < bbox.y + band || y + band >= y1;
            if !near_border {
                continue;
            }
            let pixel = image.get_pixel(x, y);
            let luma = 0.299 * pixel[0] as f32 + 0.587 * pixel[1] as f32 + 0.114 * pixel[2] as f32;
            if luma < 120.0 {
                count += 1;
            }
        }
    }
    count
}

fn inset_bubble_box(global: CropRect, page_width: u32, page_height: u32) -> (f32, f32, f32, f32) {
    let inset = 2u32;
    let left = if global.x > 0 { inset } else { 0 };
    let top = if global.y > 0 { inset } else { 0 };
    let right = if global.x + global.w < page_width {
        inset
    } else {
        0
    };
    let bottom = if global.y + global.h < page_height {
        inset
    } else {
        0
    };
    let x = global.x + left;
    let y = global.y + top;
    let w = global.w.saturating_sub(left + right).max(1);
    let h = global.h.saturating_sub(top + bottom).max(1);
    (x as f32, y as f32, w as f32, h as f32)
}

fn main() {
    let chapter = PathBuf::from(env_or("CH69_CHAPTER", "/tmp/ch69/Глава_69"));
    let out = PathBuf::from(env_or("CH69_OUT", "/tmp/ch69/out"));
    let stage = env_or("CH69_STAGE", "all");
    let language = env_or("CH69_LANG", "chi_auto");
    let base_url = env_or("CH69_BASE", "https://generativelanguage.googleapis.com");
    let kind = env_or("CH69_KIND", "gemini");
    let model = env_or("CH69_MODEL", "gemini-3.5-flash-lite");
    let api_key = std::env::var("CH69_API_KEY")
        .ok()
        .filter(|value| !value.trim().is_empty())
        .or_else(|| std::env::var("GEMINI_API_KEY").ok())
        .or_else(|| std::env::var("OPENROUTER_API_KEY").ok())
        .unwrap_or_default();
    let _batch: usize = env_or("CH69_BATCH", "6").parse().unwrap_or(6);
    let page_limit: usize = env_or("CH69_PAGES", "0").parse().unwrap_or(0);
    let font_family = env_or("CH69_FONT", render::BUNDLED_FONT_FAMILY);
    let title = env_or(
        "CH69_TITLE",
        &chapter
            .file_name()
            .map(|name| name.to_string_lossy().to_string())
            .unwrap_or_else(|| "chapter".to_string()),
    );
    let chapter_number: u32 = title
        .chars()
        .filter(|ch| ch.is_ascii_digit())
        .collect::<String>()
        .parse()
        .unwrap_or(0);
    let pages_list: HashSet<usize> = env_or("CH69_PAGES_LIST", "")
        .split(',')
        .filter_map(|value| value.trim().parse::<usize>().ok())
        .collect();

    std::fs::create_dir_all(&out).expect("create out dir");
    let mut report = json!({});
    let started = Instant::now();

    println!("== import ==");
    let t0 = Instant::now();
    let mut stitched = stitcher::stitch_folder(&chapter, false).expect("stitch folder");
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

    // Smart page processing: crop each page before stitching. The original
    // page bitmaps are kept separately for the crop report and QA overlays.
    let crop_mode = CropMode::parse(&env_or("CH69_CROP", "smart")).unwrap_or(CropMode::Smart);
    let crop_margin: u32 = env_or("CH69_CROP_MARGIN", "4").parse().unwrap_or(4);
    let deskew = env_or("CH69_DESKEW", "false") == "true";
    let crop_options = AnalyzeOptions {
        mode: crop_mode,
        margin: crop_margin,
        detect_skew: deskew,
        apply_deskew: deskew,
        ..Default::default()
    };
    let mut source_pages: Vec<image::RgbImage> = Vec::new();
    for page in &stitched.page_infos {
        source_pages.push(
            image::imageops::crop_imm(
                &stitched.image,
                0,
                page.y,
                page.width.min(stitched.image.width()),
                page.height
                    .min(stitched.image.height().saturating_sub(page.y)),
            )
            .to_image(),
        );
    }
    let mut page_analyses = page_analysis::analyze_pages(&source_pages, &crop_options);
    if deskew {
        for (page, analysis) in source_pages.iter_mut().zip(page_analyses.iter_mut()) {
            if analysis.skew_degrees.abs() >= 0.6 {
                let (rotated, _) = page_analysis::deskew_image(page, analysis);
                *page = rotated;
                *analysis = page_analysis::analyze_page(page, analysis.index, &crop_options);
            }
        }
    }
    let processed_pages: Vec<image::RgbImage> = source_pages
        .iter()
        .zip(page_analyses.iter())
        .map(|(page, analysis)| page_analysis::apply_crop(page, analysis))
        .collect();
    let width = processed_pages
        .iter()
        .map(|page| page.width())
        .max()
        .unwrap_or(1);
    let height: u32 = processed_pages.iter().map(|page| page.height()).sum();
    let mut rebuilt =
        image::RgbImage::from_pixel(width, height.max(1), image::Rgb([255, 255, 255]));
    let mut rebuilt_infos = Vec::with_capacity(processed_pages.len());
    let mut offset = 0u32;
    for (index, page) in processed_pages.iter().enumerate() {
        image::imageops::replace(&mut rebuilt, page, 0, offset as i64);
        let original = &stitched.page_infos[index];
        rebuilt_infos.push(stitcher::PageInfo {
            index,
            name: original.name.clone(),
            path: original.path.clone(),
            width: page.width(),
            height: page.height(),
            y: offset,
            format: original.format.clone(),
            extension_mismatch: original.extension_mismatch,
        });
        offset += page.height();
    }
    stitched.image = rebuilt;
    stitched.page_infos = rebuilt_infos;
    stitched.pages = processed_pages.len();
    let cropped = page_analyses
        .iter()
        .filter(|analysis| analysis.crop.is_some())
        .count();
    let blank = page_analyses
        .iter()
        .filter(|analysis| analysis.blank)
        .count();
    let duplicates = page_analyses
        .iter()
        .filter(|analysis| analysis.duplicate_of.is_some())
        .count();
    let split_candidates = page_analyses
        .iter()
        .filter(|analysis| analysis.split_candidate)
        .count();
    report["pageProcessing"] = json!({
        "mode": format!("{crop_mode:?}").to_lowercase(),
        "margin": crop_margin,
        "deskew": deskew,
        "cropped": cropped,
        "blank": blank,
        "duplicates": duplicates,
        "splitCandidates": split_candidates,
        "pages": page_analyses.iter().map(|analysis| json!({
            "page": analysis.index + 1,
            "kind": analysis.kind,
            "blank": analysis.blank,
            "crop": analysis.crop,
            "content": analysis.content,
            "confidence": analysis.confidence,
            "skew": analysis.skew_degrees,
            "duplicateOf": analysis.duplicate_of,
            "splitCandidate": analysis.split_candidate,
            "notes": analysis.notes,
        })).collect::<Vec<_>>(),
    });
    println!(
        "smart crop: {} cropped, {} blank, {} duplicates, {} split candidates",
        cropped, blank, duplicates, split_candidates
    );

    let total_pages = if page_limit > 0 {
        page_limit.min(stitched.page_infos.len())
    } else {
        stitched.page_infos.len()
    };

    println!("== ocr ==");
    let t0 = Instant::now();
    let use_manifest = std::env::var("CH69_MANIFEST").is_ok();
    let ocr_cache_path = env_or("CH69_OCR_CACHE", "");
    let use_ocr_cache = !ocr_cache_path.is_empty();
    let page_indices: Vec<usize> = (0..total_pages)
        .filter(|index| pages_list.is_empty() || pages_list.contains(&(index + 1)))
        .collect();
    let page_results: Vec<(usize, Vec<Region>)> = if use_manifest || use_ocr_cache {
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
    let mut page_raw_counts: HashMap<usize, usize> = HashMap::new();
    let mut per_page: Vec<Value> = Vec::new();
    let mut bubbles: Vec<Bubble> = Vec::new();
    let mut rejected = 0usize;
    for (index, regions) in page_results {
        raw_region_count += regions.len();
        page_raw_counts.insert(index, regions.len());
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

    let mut cached_bubbles: Vec<Bubble> = Vec::new();
    if use_ocr_cache {
        if let Ok(text) = std::fs::read_to_string(&ocr_cache_path) {
            if let Ok(value) = serde_json::from_str::<Value>(&text) {
                if let Some(list) = value["bubbles"].as_array() {
                    for (index, entry) in list.iter().enumerate() {
                        let page = entry["page"].as_u64().unwrap_or(1) as usize - 1;
                        if page >= stitched.page_infos.len() {
                            continue;
                        }
                        let x = entry["x"].as_f64().unwrap_or(0.0) as f32;
                        let y = entry["y"].as_f64().unwrap_or(0.0) as f32;
                        let w = entry["w"].as_f64().unwrap_or(0.0) as f32;
                        let h = entry["h"].as_f64().unwrap_or(0.0) as f32;
                        let text = entry["text"].as_str().unwrap_or("").to_string();
                        if !acceptable_ocr(
                            &text,
                            entry["confidence"].as_f64().unwrap_or(0.0) as f32,
                        ) {
                            continue;
                        }
                        cached_bubbles.push(Bubble {
                            id: format!("bub-cache-{index}"),
                            page,
                            x,
                            y,
                            w,
                            h,
                            text,
                            conf: entry["confidence"].as_f64().unwrap_or(0.0) as f32,
                            place: (x, y, w, h),
                            clean_box: (x, y, w, h),
                            text_page: page,
                            cross_page: entry["crossPage"].as_bool().unwrap_or(false),
                            reocr: false,
                            translation: String::new(),
                            status: "ocr-cache".into(),
                            kind: RegionKind::Speech,
                            speaker: None,
                        });
                    }
                }
            }
        }
        println!("ocr cache: {} bubbles", cached_bubbles.len());
        bubbles = cached_bubbles;
    }

    // Cross-page bubbles: a cut-off bubble continues on the next page, so the
    // union is re-read from the stitched strip where the text is continuous.
    let mut cross_page = 0usize;
    let mut merged_indices: HashSet<usize> = HashSet::new();
    let mut extra_bubbles: Vec<Bubble> = Vec::new();
    for i in 0..bubbles.len() {
        if use_ocr_cache {
            break;
        }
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
                clean_box: (union_x, union_y, union_w, union_h),
                text_page: top.page,
                cross_page: true,
                reocr: true,
                translation: String::new(),
                status: "cross-page".to_string(),
                kind: RegionKind::Speech,
                speaker: None,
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
        if bubble.cross_page || use_ocr_cache {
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
                            clean_box: (x, y, w, h),
                            text_page,
                            cross_page: crosses,
                            reocr: false,
                            translation: entry["translation"].as_str().unwrap_or("").to_string(),
                            status: "manifest".to_string(),
                            kind: entry["kind"]
                                .as_str()
                                .and_then(|value| {
                                    serde_json::from_value::<RegionKind>(json!(value)).ok()
                                })
                                .unwrap_or(RegionKind::Speech),
                            speaker: entry["speaker"].as_str().map(str::to_string),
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

    if !use_manifest {
        final_bubbles.retain(|bubble| acceptable_ocr(&bubble.text, bubble.conf));
    }

    // Bubble-first supplementation for the automatic path. Page OCR can see
    // only the first line of a two-line bubble or miss a bubble entirely; a
    // light-region detector supplies the full bubble box, and the union OCR
    // reads the complete reply.
    if !use_manifest && !use_ocr_cache {
        let mut added = 0usize;
        let mut replaced = 0usize;
        for (page_index, page) in stitched.page_infos.iter().enumerate() {
            let page_kind = page_analyses
                .get(page_index)
                .map(|analysis| analysis.kind)
                .unwrap_or(page_analysis::PageKind::Content);
            if matches!(
                page_kind,
                page_analysis::PageKind::Cover
                    | page_analysis::PageKind::Title
                    | page_analysis::PageKind::Credits
                    | page_analysis::PageKind::Blank
            ) {
                continue;
            }
            let has_existing = final_bubbles.iter().any(|bubble| bubble.page == page_index);
            let has_raw = page_raw_counts.get(&page_index).copied().unwrap_or(0) > 0;
            if (has_existing || has_raw)
                && (pages_list.is_empty() || pages_list.contains(&(page_index + 1)))
            {
                let page_image = page_crop(&stitched.image, &stitched.page_infos, page_index);
                for candidate in vision::detect_bubbles(&page_image).into_iter().take(3) {
                    let global = CropRect {
                        x: candidate.x,
                        y: candidate.y + page.y,
                        w: candidate.w,
                        h: candidate.h,
                    };
                    let Some((text, conf)) = ocr_bubble(
                        &stitched.image,
                        global.x as f32,
                        global.y as f32,
                        global.w as f32,
                        global.h as f32,
                    ) else {
                        continue;
                    };
                    let cjk = cjk_count(&text);
                    let has_punctuation = text
                        .chars()
                        .any(|ch| matches!(ch, '。' | '！' | '？' | '…' | '，' | ',' | '!' | '?'));
                    if cjk < 3 && !(cjk >= 1 && has_punctuation) {
                        continue;
                    }
                    if !acceptable_ocr(&text, conf) {
                        continue;
                    }
                    let local = CropRect {
                        x: candidate.x,
                        y: candidate.y,
                        w: candidate.w,
                        h: candidate.h,
                    };
                    let kind = vision::classify(vision::RegionView {
                        image: &page_image,
                        bbox: local,
                        text: &text,
                        ocr_confidence: conf,
                        page_index,
                        page_count: stitched.pages,
                        language: &language,
                    })
                    .kind;
                    let mut best_overlap: Option<(usize, f32)> = None;
                    for (index, bubble) in final_bubbles.iter().enumerate() {
                        if bubble.page != page_index {
                            continue;
                        }
                        let left = (bubble.x).max(global.x as f32);
                        let top = (bubble.y).max(global.y as f32);
                        let right = (bubble.x + bubble.w).min((global.x + global.w) as f32);
                        let bottom = (bubble.y + bubble.h).min((global.y + global.h) as f32);
                        if right <= left || bottom <= top {
                            continue;
                        }
                        let inter = (right - left) * (bottom - top);
                        let union = bubble.w * bubble.h + global.w as f32 * global.h as f32 - inter;
                        let iou = inter / union.max(1.0);
                        if iou > 0.35 && best_overlap.map(|(_, best)| iou > best).unwrap_or(true) {
                            best_overlap = Some((index, iou));
                        }
                    }
                    if let Some((index, _)) = best_overlap {
                        if cjk_count(&final_bubbles[index].text) < cjk {
                            final_bubbles[index].x = global.x as f32;
                            final_bubbles[index].y = global.y as f32;
                            final_bubbles[index].w = global.w as f32;
                            final_bubbles[index].h = global.h as f32;
                            final_bubbles[index].clean_box =
                                inset_bubble_box(global, page_image.width(), page_image.height());
                            final_bubbles[index].text = text;
                            final_bubbles[index].conf = conf;
                            final_bubbles[index].kind = kind;
                            final_bubbles[index].place = (
                                global.x as f32,
                                global.y as f32,
                                global.w as f32,
                                global.h as f32,
                            );
                            replaced += 1;
                        }
                    } else {
                        let clean_box =
                            inset_bubble_box(global, page_image.width(), page_image.height());
                        final_bubbles.push(Bubble {
                            id: format!("bub-auto-{}-{}", page_index, added),
                            page: page_index,
                            x: global.x as f32,
                            y: global.y as f32,
                            w: global.w as f32,
                            h: global.h as f32,
                            text,
                            conf,
                            place: (
                                global.x as f32,
                                global.y as f32,
                                global.w as f32,
                                global.h as f32,
                            ),
                            clean_box,
                            text_page: page_index,
                            cross_page: false,
                            reocr: true,
                            translation: String::new(),
                            status: "bubble-detected".into(),
                            kind,
                            speaker: None,
                        });
                        added += 1;
                    }
                }
            }
        }
        final_bubbles.sort_by(|left, right| {
            (left.y as i32, left.x as i32).cmp(&(right.y as i32, right.x as i32))
        });
        // Drop partial duplicates: a full-bubble read often contains the
        // first-line box that page OCR produced. Keep the richer text.
        final_bubbles.sort_by(|left, right| {
            cjk_count(&right.text)
                .cmp(&cjk_count(&left.text))
                .then_with(|| {
                    (right.w * right.h)
                        .partial_cmp(&(left.w * left.h))
                        .unwrap_or(std::cmp::Ordering::Equal)
                })
        });
        let mut unique: Vec<Bubble> = Vec::new();
        for bubble in final_bubbles.drain(..) {
            let duplicate = unique.iter().any(|other| {
                if other.page != bubble.page {
                    return false;
                }
                let left = other.x.max(bubble.x);
                let top = other.y.max(bubble.y);
                let right = (other.x + other.w).min(bubble.x + bubble.w);
                let bottom = (other.y + other.h).min(bubble.y + bubble.h);
                if right <= left || bottom <= top {
                    return false;
                }
                let inter = (right - left) * (bottom - top);
                let iou = inter / (other.w * other.h + bubble.w * bubble.h - inter).max(1.0);
                let contains = bubble.x >= other.x - 20.0
                    && bubble.y >= other.y - 20.0
                    && bubble.x + bubble.w <= other.x + other.w + 20.0
                    && bubble.y + bubble.h <= other.y + other.h + 20.0;
                let contained = other.x >= bubble.x - 20.0
                    && other.y >= bubble.y - 20.0
                    && other.x + other.w <= bubble.x + bubble.w + 20.0
                    && other.y + other.h <= bubble.y + bubble.h + 20.0;
                iou > 0.45 || contains || contained
            });
            if !duplicate {
                unique.push(bubble);
            }
        }
        final_bubbles = unique;
        final_bubbles.sort_by(|left, right| {
            (left.y as i32, left.x as i32).cmp(&(right.y as i32, right.x as i32))
        });
        for (index, bubble) in final_bubbles.iter_mut().enumerate() {
            bubble.id = format!("bub-{index}");
        }
        println!(
            "bubble detector: {added} added, {replaced} replaced, {} unique",
            final_bubbles.len()
        );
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
    let glossary_path = PathBuf::from(env_or(
        "CH69_GLOSSARY",
        &out.join("glossary.json").to_string_lossy(),
    ));
    let mut glossary = Glossary::load(&glossary_path).unwrap_or_default();
    if glossary.entries.is_empty() {
        for (source, target, kind) in [
            ("杨娜", "Ян На", GlossaryKind::Name),
            ("穆儿", "Му Эр", GlossaryKind::Name),
            ("阿城", "А Чэн", GlossaryKind::Name),
            ("沐二公子", "второй господин Му", GlossaryKind::Name),
            ("三小姐", "третья мисс", GlossaryKind::Address),
            ("二小姐", "вторая мисс", GlossaryKind::Address),
            ("凌家", "семья Лин", GlossaryKind::Organisation),
            ("嫁给我", "выйди за меня замуж", GlossaryKind::Idiom),
            ("门禁", "комендантский час", GlossaryKind::Term),
        ] {
            glossary
                .upsert(GlossaryEntry {
                    source: source.into(),
                    target: target.into(),
                    kind,
                    locked: true,
                    chapter: Some(70),
                })
                .ok();
        }
    }

    // Vision classification for auto-detected bubbles (the curated manifest
    // already carries its reviewed kind).
    if !use_manifest {
        for bubble in final_bubbles.iter_mut() {
            let page = &stitched.page_infos[bubble.page];
            let local = CropRect {
                x: bubble.x.max(0.0) as u32,
                y: (bubble.y - page.y as f32).max(0.0) as u32,
                w: bubble.w.max(1.0) as u32,
                h: bubble.h.max(1.0) as u32,
            };
            let page_image = page_crop(&stitched.image, &stitched.page_infos, bubble.page);
            let result = vision::classify(vision::RegionView {
                image: &page_image,
                bbox: local,
                text: &bubble.text,
                ocr_confidence: bubble.conf,
                page_index: bubble.page,
                page_count: stitched.pages,
                language: &language,
            });
            bubble.kind = result.kind;
            if !result.translatable {
                bubble.status = "skipped-kind".into();
            }
        }
    }
    for bubble in final_bubbles.iter_mut() {
        if bubble.speaker.is_none() {
            bubble.speaker = glossary
                .entries
                .iter()
                .filter(|entry| matches!(entry.kind, GlossaryKind::Name | GlossaryKind::Address))
                .find(|entry| bubble.text.contains(&entry.source))
                .map(|entry| entry.target.clone());
        }
    }

    // Logical dialogue units: one reply may be several OCR regions or cross a
    // page boundary. The unit, not the physical box, is the translation request.
    let page_spans: Vec<PageSpan> = stitched
        .page_infos
        .iter()
        .map(|page| PageSpan {
            page: page.index,
            top: page.y,
            bottom: page.y + page.height,
        })
        .collect();
    let dialogue_regions: Vec<DialogueRegion> = final_bubbles
        .iter()
        .filter(|bubble| bubble.kind.is_translatable())
        .map(|bubble| DialogueRegion {
            id: bubble.id.clone(),
            page: bubble.page,
            bbox: CropRect {
                x: bubble.x.max(0.0) as u32,
                y: bubble.y.max(0.0) as u32,
                w: bubble.w.max(1.0) as u32,
                h: bubble.h.max(1.0) as u32,
            },
            text: bubble.text.clone(),
            kind: bubble.kind,
            ocr_confidence: bubble.conf,
        })
        .collect();
    let bubble_index: HashMap<String, usize> = final_bubbles
        .iter()
        .enumerate()
        .map(|(index, bubble)| (bubble.id.clone(), index))
        .collect();

    if let Ok(cache_path) = std::env::var("CH69_TRANSLATIONS_CACHE") {
        if let Ok(text) = std::fs::read_to_string(&cache_path) {
            if let Ok(map) = serde_json::from_str::<HashMap<String, String>>(&text) {
                for bubble in final_bubbles.iter_mut() {
                    if let Some(value) = map.get(&bubble.id) {
                        let value = translation::clean_model_output(value);
                        let value = glossary.apply_locked(&value);
                        if !translation::blocking(&translation::quality_issues(
                            &bubble.text,
                            &value,
                            None,
                        )) {
                            bubble.translation = value;
                            bubble.status = "translation-cache".into();
                        }
                    }
                }
            }
        }
    }
    // Apply cached translations to the logical units. Rebuild units so the
    // deduplication sees the translations; then copy the primary bubble text.
    let mut units = dialogue::dedupe_units(dialogue::build_units(
        &dialogue_regions,
        &page_spans,
        &language,
        &glossary,
    ));
    let mut cached_translated_units = 0usize;
    for unit in units.iter_mut() {
        let existing: Vec<String> = unit
            .region_ids
            .iter()
            .filter_map(|id| bubble_index.get(id))
            .map(|index| final_bubbles[*index].translation.clone())
            .filter(|text| !text.trim().is_empty())
            .collect();
        if let Some(text) = existing.first() {
            unit.translation = text.clone();
            unit.status = "translation-cache".into();
            cached_translated_units += 1;
        }
    }
    let no_api = env_or("CH69_NO_API", "false") == "true";
    let unit_contexts: Vec<String> = (0..units.len())
        .map(|index| dialogue::unit_context(&units, index))
        .collect();
    let t0 = Instant::now();
    let mut translation_errors: Vec<String> = Vec::new();
    let mut reviewed_units = 0usize;
    if stage == "post" {
        if let Ok(cached) = std::fs::read_to_string(out.join("translations.json")) {
            if let Ok(map) = serde_json::from_str::<HashMap<String, String>>(&cached) {
                for bubble in final_bubbles.iter_mut() {
                    if let Some(value) = map.get(&bubble.id) {
                        bubble.translation = value.clone();
                        bubble.status = "cached".into();
                    }
                }
            }
        }
    }
    if (stage == "all" || stage == "translate") && !no_api {
        for (unit_index, unit) in units.iter_mut().enumerate() {
            let existing: Vec<String> = unit
                .region_ids
                .iter()
                .filter_map(|id| bubble_index.get(id))
                .map(|index| final_bubbles[*index].translation.clone())
                .filter(|text| !text.trim().is_empty())
                .collect();
            if !existing.is_empty() {
                unit.translation = existing[0].clone();
                unit.status = "provided".into();
                continue;
            }
            if !unit.kind.is_translatable() {
                unit.status = "skipped-kind".into();
                continue;
            }
            let page = final_bubbles
                .get(*bubble_index.get(&unit.region_ids[0]).unwrap_or(&0))
                .map(|bubble| bubble.page + 1)
                .unwrap_or(1);
            let scene = format!("{title}, страница {page}.\n{}", unit_contexts[unit_index]);
            let pairs = glossary.prompt_pairs(&unit.text, 24);
            let instructions =
                translation::build_instructions(unit.kind, unit.speaker.as_deref(), &pairs);
            match translate_with_retry(
                &provider,
                &api_key,
                &unit.id,
                &unit.text,
                &glossary,
                &scene,
                &instructions,
            ) {
                Ok(text) => {
                    let reviewed = review_translation(
                        &provider, &api_key, &unit.text, &text, &scene, &glossary,
                    )
                    .unwrap_or_else(|_| text.clone());
                    if reviewed.trim() != text.trim() {
                        reviewed_units += 1;
                    }
                    let issues = translation::quality_issues(&unit.text, &reviewed, None);
                    if translation::blocking(&issues) {
                        translation_errors.push(format!("{}: {:?}", unit.id, issues));
                        unit.status = "quality-error".into();
                        unit.translation = reviewed;
                    } else {
                        unit.translation = reviewed;
                        unit.status = "translated".into();
                    }
                }
                Err(error) => {
                    translation_errors.push(format!("{}: {error}", unit.id));
                    unit.status = "error".into();
                }
            }
            // Assign the logical reply to one primary bubble (largest area) so
            // a merged unit is not duplicated on screen.
            let mut primary: Option<(usize, f32)> = None;
            for id in &unit.region_ids {
                if let Some(index) = bubble_index.get(id) {
                    let area = final_bubbles[*index].w * final_bubbles[*index].h;
                    if primary.map(|(_, best)| area > best).unwrap_or(true) {
                        primary = Some((*index, area));
                    }
                }
            }
            if let Some((index, _)) = primary {
                final_bubbles[index].translation = unit.translation.clone();
                final_bubbles[index].status = unit.status.clone();
                final_bubbles[index].speaker = unit.speaker.clone();
            }
            for id in &unit.region_ids {
                if let Some(index) = bubble_index.get(id) {
                    if Some(*index) != primary.map(|(value, _)| value) {
                        final_bubbles[*index].translation.clear();
                        final_bubbles[*index].status = "unit-merged".into();
                    }
                }
            }
            println!("translated {} ({})", unit.id, unit.status);
        }
    }
    // Always propagate unit translations to one primary bubble, including the
    // cache/no-API path. A merged unit must not be duplicated on screen.
    for unit in &units {
        if unit.translation.trim().is_empty() {
            continue;
        }
        let mut primary: Option<(usize, f32)> = None;
        for id in &unit.region_ids {
            if let Some(index) = bubble_index.get(id) {
                let area = final_bubbles[*index].w * final_bubbles[*index].h;
                if primary.map(|(_, best)| area > best).unwrap_or(true) {
                    primary = Some((*index, area));
                }
            }
        }
        if let Some((index, _)) = primary {
            final_bubbles[index].translation = unit.translation.clone();
            final_bubbles[index].status = unit.status.clone();
            final_bubbles[index].speaker = unit.speaker.clone();
        }
        for id in &unit.region_ids {
            if let Some(index) = bubble_index.get(id) {
                if Some(*index) != primary.map(|(value, _)| value) {
                    final_bubbles[*index].translation.clear();
                    final_bubbles[*index].status = "unit-merged".into();
                }
            }
        }
    }
    let translated_units = units
        .iter()
        .filter(|unit| !unit.translation.trim().is_empty())
        .count();
    let translated_bubbles = final_bubbles
        .iter()
        .filter(|bubble| !bubble.translation.trim().is_empty())
        .count();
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
        std::fs::write(
            out.join("units.json"),
            serde_json::to_string_pretty(&units).unwrap_or_default(),
        )
        .ok();
        glossary.save(&glossary_path).ok();
    }
    let skipped_kind = final_bubbles
        .iter()
        .filter(|bubble| !bubble.kind.is_translatable())
        .count();
    report["translation"] = json!({
        "provider": provider.name,
        "model": model,
        "units": units.len(),
        "translatedUnits": translated_units,
        "cachedUnits": cached_translated_units,
        "reviewedUnits": reviewed_units,
        "bubbles": final_bubbles.len(),
        "translatedBubbles": translated_bubbles,
        "skippedByKind": skipped_kind,
        "glossaryConflicts": glossary.conflicts(),
        "errors": translation_errors,
        "elapsedMs": translate_ms,
    });
    println!(
        "translated {}/{} units ({} bubbles) in {}ms",
        translated_units,
        units.len(),
        translated_bubbles,
        translate_ms
    );

    // A vertical pair of boxes in one bubble that was split by OCR, with no
    // terminal punctuation in either source, is unsafe: cleaning would leave
    // the middle line and the translation would sit on top of it. Leave the
    // original untouched and report the pair as uncertain.
    let mut uncertain: Vec<usize> = Vec::new();
    for i in 0..final_bubbles.len() {
        for j in 0..i {
            if final_bubbles[i].page != final_bubbles[j].page {
                continue;
            }
            let a = &final_bubbles[i];
            let b = &final_bubbles[j];
            if a.translation.trim().is_empty() || b.translation.trim().is_empty() {
                continue;
            }
            let left = a.x.max(b.x);
            let right = (a.x + a.w).min(b.x + b.w);
            let overlap = (right - left).max(0.0) / a.w.min(b.w).max(1.0);
            let gap = if a.y > b.y {
                a.y - (b.y + b.h)
            } else {
                b.y - (a.y + a.h)
            }
            .max(0.0);
            let has_terminal = |text: &str| {
                text.chars()
                    .any(|ch| matches!(ch, '。' | '！' | '？' | '!' | '?'))
            };
            if overlap > 0.6 && gap <= 70.0 && !has_terminal(&a.text) && !has_terminal(&b.text) {
                uncertain.push(i);
                uncertain.push(j);
            }
        }
    }
    uncertain.sort_unstable();
    uncertain.dedup();
    for index in uncertain {
        final_bubbles[index].translation.clear();
        final_bubbles[index].status = "uncertain-split-bubble".into();
    }

    // Drop near-duplicate translations of the same bubble (two OCR reads of one
    // reply often end up on the same page).
    let mut bubble_pairs: Vec<(usize, usize)> = Vec::new();
    for i in 0..final_bubbles.len() {
        for j in 0..i {
            if final_bubbles[i].page != final_bubbles[j].page {
                continue;
            }
            let a = &final_bubbles[i];
            let b = &final_bubbles[j];
            if a.translation.trim().is_empty() || b.translation.trim().is_empty() {
                continue;
            }
            let left = a.x.max(b.x);
            let top = a.y.max(b.y);
            let right = (a.x + a.w).min(b.x + b.w);
            let bottom = (a.y + a.h).min(b.y + b.h);
            if right <= left || bottom <= top {
                continue;
            }
            let inter = (right - left) * (bottom - top);
            let overlap = inter / (a.w * a.h).min(b.w * b.h).max(1.0);
            let _ = overlap;
            if dialogue::text_similarity(&a.translation, &b.translation) > 0.8 {
                let (keep, drop) = if a.w * a.h >= b.w * b.h {
                    (i, j)
                } else {
                    (j, i)
                };
                bubble_pairs.push((keep, drop));
            }
        }
    }
    for (_, drop) in bubble_pairs {
        final_bubbles[drop].translation.clear();
        final_bubbles[drop].status = "duplicate-bubble".into();
    }

    // For a complete OCR line (terminal punctuation), expand cleaning and
    // placement to the full detected bubble. A partial line without terminal
    // punctuation is left untouched.
    if !use_manifest {
        let mut page_candidates: HashMap<usize, Vec<CropRect>> = HashMap::new();
        for bubble in final_bubbles.iter_mut() {
            if bubble.translation.trim().is_empty() || !bubble.kind.should_clean() {
                continue;
            }
            let candidates = page_candidates.entry(bubble.page).or_insert_with(|| {
                let page_image = page_crop(&stitched.image, &stitched.page_infos, bubble.page);
                vision::detect_bubbles(&page_image)
                    .into_iter()
                    .map(|candidate| CropRect {
                        x: candidate.x,
                        y: candidate.y + stitched.page_infos[bubble.page].y,
                        w: candidate.w,
                        h: candidate.h,
                    })
                    .collect()
            });
            let cx = bubble.x + bubble.w / 2.0;
            let cy = bubble.y + bubble.h / 2.0;
            let candidate = candidates
                .iter()
                .filter(|candidate| {
                    cx >= candidate.x as f32
                        && cx <= (candidate.x + candidate.w) as f32
                        && cy >= candidate.y as f32
                        && cy <= (candidate.y + candidate.h) as f32
                })
                .max_by_key(|candidate| candidate.area());
            let Some(candidate) = candidate else {
                continue;
            };
            let coverage = (bubble.w * bubble.h) / ((candidate.w * candidate.h) as f32).max(1.0);
            let terminal = bubble
                .text
                .chars()
                .any(|ch| matches!(ch, '。' | '！' | '？' | '!' | '?'));
            if coverage >= if terminal { 0.15 } else { 0.45 } {
                bubble.place = (
                    candidate.x as f32,
                    candidate.y as f32,
                    candidate.w as f32,
                    candidate.h as f32,
                );
                let page = &stitched.page_infos[bubble.page];
                bubble.clean_box = inset_bubble_box(
                    *candidate,
                    page.width.max(candidate.w),
                    page.height.max(candidate.h),
                );
            }
        }
    }

    println!("== clean ==");
    let mut clean = stitched.image.clone();
    let mut erase_rejected: Vec<Value> = Vec::new();
    let mut erase_applied = 0usize;
    let t0 = Instant::now();
    let mut erase_skipped = 0usize;
    let mut cleaned_ids: HashSet<String> = HashSet::new();
    for bubble in &final_bubbles {
        if !bubble.kind.should_clean()
            || bubble.translation.trim().is_empty()
            || translation::blocking(&translation::quality_issues(
                &bubble.text,
                &bubble.translation,
                None,
            ))
        {
            erase_skipped += 1;
            continue;
        }
        let pad = 4.0;
        let (clean_x, clean_y, clean_w, clean_h) = bubble.clean_box;
        let x = (clean_x - pad).max(0.0) as i32;
        let y = (clean_y - pad).max(0.0) as i32;
        let w = (clean_w + pad * 2.0) as u32;
        let h = (clean_h + pad * 2.0) as u32;
        match cleaner::erase_text_region(&mut clean, x, y, w, h, "telea") {
            Some(stats) if stats.applied => {
                erase_applied += 1;
                cleaned_ids.insert(bubble.id.clone());
            }
            Some(stats) => erase_rejected.push(json!({
                "id": bubble.id, "page": bubble.page + 1,
                "maskFraction": stats.mask_fraction,
                "backgroundLuma": stats.background_luma,
            })),
            None => erase_rejected.push(json!({"id": bubble.id, "page": bubble.page + 1})),
        }
    }
    let mut cleaning_incomplete = 0usize;
    if !use_manifest {
        for bubble in final_bubbles.iter_mut() {
            if bubble.translation.trim().is_empty()
                || !bubble.kind.should_clean()
                || !cleaned_ids.contains(&bubble.id)
            {
                continue;
            }
            let page_image = page_crop(&stitched.image, &stitched.page_infos, bubble.page);
            let local_y = (bubble.y - stitched.page_infos[bubble.page].y as f32).max(0.0);
            let cx = bubble.x + bubble.w / 2.0;
            let cy = local_y + bubble.h / 2.0;
            let candidate = vision::detect_bubbles(&page_image)
                .into_iter()
                .filter(|candidate| {
                    cx >= candidate.x as f32
                        && cx <= (candidate.x + candidate.w) as f32
                        && cy >= candidate.y as f32
                        && cy <= (candidate.y + candidate.h) as f32
                })
                .max_by_key(|candidate| candidate.area());
            let (guard, coverage) = if let Some(candidate) = candidate {
                (
                    CropRect {
                        x: candidate.x,
                        y: candidate.y + stitched.page_infos[bubble.page].y,
                        w: candidate.w,
                        h: candidate.h,
                    },
                    (bubble.w * bubble.h) / ((candidate.w * candidate.h) as f32).max(1.0),
                )
            } else {
                (
                    CropRect {
                        x: bubble.x.max(0.0) as u32,
                        y: bubble.y.max(0.0) as u32,
                        w: bubble.w.max(1.0) as u32,
                        h: bubble.h.max(1.0) as u32,
                    },
                    1.0,
                )
            };
            let terminal = bubble
                .text
                .chars()
                .any(|ch| matches!(ch, '。' | '！' | '？' | '!' | '?'));
            if coverage < if terminal { 0.15 } else { 0.45 } {
                // The OCR box covers only part of the bubble: cleaning would
                // leave the rest of the line. Restore and leave it for review.
                let x = guard.x.min(stitched.image.width().saturating_sub(1));
                let y = guard.y.min(stitched.image.height().saturating_sub(1));
                let w = guard.w.min(stitched.image.width() - x).max(1);
                let h = guard.h.min(stitched.image.height() - y).max(1);
                let original = image::imageops::crop_imm(&stitched.image, x, y, w, h).to_image();
                image::imageops::replace(&mut clean, &original, x as i64, y as i64);
                bubble.translation.clear();
                bubble.status = "partial-bubble".into();
                cleaning_incomplete += 1;
                continue;
            }
            let x = guard.x as i32;
            let y = guard.y as i32;
            let w = guard.w;
            let h = guard.h;
            let border_before = border_dark_count(&stitched.image, guard);
            let border_after = border_dark_count(&clean, guard);
            if border_before > 20 && (border_after as f32) < (border_before as f32) * 0.7 {
                let x = guard.x.min(stitched.image.width().saturating_sub(1));
                let y = guard.y.min(stitched.image.height().saturating_sub(1));
                let w = guard.w.min(stitched.image.width() - x).max(1);
                let h = guard.h.min(stitched.image.height() - y).max(1);
                let original = image::imageops::crop_imm(&stitched.image, x, y, w, h).to_image();
                image::imageops::replace(&mut clean, &original, x as i64, y as i64);
                bubble.translation.clear();
                bubble.status = "outline-damaged".into();
                cleaning_incomplete += 1;
                continue;
            }
            let before = cleaner::text_pixel_count(&stitched.image, x, y, w, h);
            let after = cleaner::text_pixel_count(&clean, x, y, w, h);
            if before > 0 && after as f32 > before as f32 * 0.15 + 5.0 {
                // Cleaning left a large part of the original text. Restore the
                // box untouched and do not draw a translation over it.
                let clamped_x = (x.max(0) as u32).min(stitched.image.width().saturating_sub(1));
                let clamped_y = (y.max(0) as u32).min(stitched.image.height().saturating_sub(1));
                let clamped_w = w.min(stitched.image.width() - clamped_x).max(1);
                let clamped_h = h.min(stitched.image.height() - clamped_y).max(1);
                let original = image::imageops::crop_imm(
                    &stitched.image,
                    clamped_x,
                    clamped_y,
                    clamped_w,
                    clamped_h,
                )
                .to_image();
                image::imageops::replace(&mut clean, &original, clamped_x as i64, clamped_y as i64);
                bubble.translation.clear();
                bubble.status = "cleaning-incomplete".into();
                cleaning_incomplete += 1;
            }
        }
    }
    let clean_ms = t0.elapsed().as_millis() as u64;
    report["cleaning"] = json!({
        "bubbles": final_bubbles.len(),
        "applied": erase_applied,
        "skipped": erase_skipped,
        "incomplete": cleaning_incomplete,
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
        if translation.is_empty() || !bubble.kind.is_translatable() {
            skipped += 1;
            continue;
        }
        let blocking = translation::blocking(&translation::quality_issues(
            &bubble.text,
            translation,
            None,
        ));
        if blocking {
            skipped += 1;
            untranslated_cjk += target_has_cjk(translation) as usize;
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
        let (item_font, italic, align) = match bubble.kind {
            RegionKind::Thought => (font_family.clone(), true, "center"),
            RegionKind::Narration => (font_family.clone(), false, "left"),
            RegionKind::Message => ("DejaVu Sans".to_string(), false, "left"),
            _ => (font_family.clone(), false, "center"),
        };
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
            "fontFamily": item_font,
            "fontSize": font_size,
            "bold": false,
            "italic": italic,
            "color": "#111111",
            "strokeColor": "#ffffff",
            "strokeWidth": 0,
            "shadow": false,
            "align": align,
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

    // Visual QA: one score per dimension, plus per-region diagnostics.
    let item_metrics: HashMap<String, (f32, bool)> = items
        .iter()
        .filter_map(|item| {
            let id = item["id"].as_str()?.strip_prefix("item-")?.to_string();
            Some((
                id,
                (
                    item["fontSize"].as_f64().unwrap_or(0.0) as f32,
                    item["text"]
                        .as_str()
                        .map(|text| !text.trim().is_empty())
                        .unwrap_or(false),
                ),
            ))
        })
        .collect();
    let qa_pages: Vec<PageQa> = stitched
        .page_infos
        .iter()
        .enumerate()
        .map(|(index, page)| PageQa {
            page: index,
            width: page.width,
            height: page.height,
            kind: page_analyses
                .get(index)
                .map(|analysis| analysis.kind)
                .unwrap_or(page_analysis::PageKind::Unknown),
            blank: page_analyses
                .get(index)
                .map(|analysis| analysis.blank)
                .unwrap_or(false),
            crop: page_analyses.get(index).and_then(|analysis| analysis.crop),
            duplicate_of: page_analyses
                .get(index)
                .and_then(|analysis| analysis.duplicate_of),
            regions: final_bubbles
                .iter()
                .filter(|bubble| bubble.page == index && bubble.kind.is_translatable())
                .count(),
            translated: final_bubbles
                .iter()
                .filter(|bubble| {
                    bubble.page == index
                        && bubble.kind.is_translatable()
                        && !bubble.translation.trim().is_empty()
                })
                .count(),
        })
        .collect();
    let qa_regions: Vec<RegionQa> = final_bubbles
        .iter()
        .filter(|bubble| bubble.kind.is_translatable())
        .map(|bubble| {
            let (font_size, fits) = item_metrics
                .get(&bubble.id)
                .copied()
                .unwrap_or((0.0, false));
            let issues = if bubble.translation.trim().is_empty() {
                vec![translation::QualityIssue::Empty]
            } else {
                translation::quality_issues(&bubble.text, &bubble.translation, None)
            };
            RegionQa {
                id: bubble.id.clone(),
                page: bubble.page,
                kind: format!("{:?}", bubble.kind).to_lowercase(),
                source: bubble.text.clone(),
                translation: bubble.translation.clone(),
                issues,
                font_size,
                detection_confidence: if use_manifest {
                    0.6
                } else {
                    bubble.conf / 100.0
                },
                fits: fits && font_size >= 12.0,
                cleaned: cleaned_ids.contains(&bubble.id) && !is_rolled_back(bubble),
            }
        })
        .collect();
    let order_notes = page_analysis::validate_page_order(
        &stitched
            .page_infos
            .iter()
            .map(|page| page.name.clone())
            .collect::<Vec<_>>(),
    );
    let rolled_back = final_bubbles
        .iter()
        .filter(|bubble| is_rolled_back(bubble))
        .count();
    let cleaning = CleaningStats {
        attempted: erase_applied + erase_rejected.len(),
        succeeded: erase_applied.saturating_sub(rolled_back),
        incomplete: 0,
        rejected: erase_rejected.len(),
        rolled_back,
    };
    let chapter_qa =
        ChapterQa::from_parts(qa_pages, qa_regions, cleaning, missing_glyphs, order_notes);
    std::fs::write(
        out.join("qa.json"),
        serde_json::to_string_pretty(&chapter_qa).unwrap_or_default(),
    )
    .ok();
    let qa_dir = out.join("qa");
    std::fs::create_dir_all(&qa_dir).ok();
    for bubble in &final_bubbles {
        if bubble.translation.trim().is_empty() {
            continue;
        }
        let pad = 20.0;
        let x = (bubble.x - pad).max(0.0) as u32;
        let y = (bubble.y - pad).max(0.0) as u32;
        let w = (bubble.w + pad * 2.0) as u32;
        let h = (bubble.h + pad * 2.0) as u32;
        let x = x.min(stitched.image.width().saturating_sub(1));
        let y = y.min(stitched.image.height().saturating_sub(1));
        let w = w.min(stitched.image.width() - x).max(1);
        let h = h.min(stitched.image.height() - y).max(1);
        let original = image::imageops::crop_imm(&stitched.image, x, y, w, h).to_image();
        original
            .save(qa_dir.join(format!("{}_original.png", bubble.id)))
            .ok();
        let mut overlay = original.clone();
        let local = CropRect {
            x: bubble.x as u32 - x,
            y: bubble.y as u32 - y,
            w: bubble.w as u32,
            h: bubble.h as u32,
        };
        qa::draw_rect(&mut overlay, local, [255, 40, 40], 2);
        overlay
            .save(qa_dir.join(format!("{}_detection.png", bubble.id)))
            .ok();
        let cleaned = image::imageops::crop_imm(&clean, x, y, w, h).to_image();
        cleaned
            .save(qa_dir.join(format!("{}_cleaned.png", bubble.id)))
            .ok();
        if let Some(mask) = cleaner::text_mask_preview(
            &stitched.image,
            bubble.clean_box.0 as i32,
            bubble.clean_box.1 as i32,
            bubble.clean_box.2 as u32,
            bubble.clean_box.3 as u32,
        ) {
            mask.save(qa_dir.join(format!("{}_mask.png", bubble.id)))
                .ok();
        }
    }
    report["qa"] = json!({
        "scores": chapter_qa.scores,
        "problems": chapter_qa.problems,
        "blocking": chapter_qa.blocking(),
        "pages": chapter_qa.pages.len(),
        "regions": chapter_qa.regions.len(),
        "blankPages": chapter_qa.blank_pages,
        "orderNotes": chapter_qa.order_notes,
    });
    println!(
        "QA: {} problems, styles {:?}",
        chapter_qa.problems.len(),
        chapter_qa.scores.keys().collect::<Vec<_>>()
    );

    println!("== project ==");
    let project_path = out.join(format!("{title}.zpsproj"));
    let layers = json!({"original": true, "clean": true, "shapes": true, "text": true});
    let meta = json!({"title": title, "chapter": chapter_number});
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
            archive_name: title.clone(),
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
        for bubble in &final_bubbles {
            if bubble.translation.trim().is_empty() {
                continue;
            }
            let page = &stitched.page_infos[bubble.text_page];
            let page_path = pages_dir.join(format!("{:03}.png", bubble.text_page + 1));
            if let Ok(final_page) = image::open(&page_path) {
                let final_page = final_page.to_rgb8();
                let (place_x, place_y, place_w, place_h) = bubble.place;
                let local_y = (place_y - page.y as f32).max(0.0) as u32;
                let x = (place_x.max(0.0) as u32).min(final_page.width().saturating_sub(1));
                let y = local_y.min(final_page.height().saturating_sub(1));
                let w = (place_w as u32).min(final_page.width() - x).max(1);
                let h = (place_h as u32).min(final_page.height() - y).max(1);
                image::imageops::crop_imm(&final_page, x, y, w, h)
                    .to_image()
                    .save(qa_dir.join(format!("{}_final.png", bubble.id)))
                    .ok();
            }
        }
        export_report["pdf"] = export("pdf", &pdf_dir);
        let mut canvas = util::rgba_region(&clean, 0, 0, clean.width(), clean.height());
        render::render_items(&mut canvas, &items, 0, &mut fonts);
        let long_path = out.join(format!("{title}_длинный.png"));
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
