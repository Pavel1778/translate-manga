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
//!   CH69_KIND         provider kind; "offline" uses local Argos zh→en→ru
//!   CH69_MANIFEST_TEXT_ONLY  take manifest text but translate it automatically
//!   CH69_TRANSLATIONS_EDIT   JSON {id: text} post-edit of machine output
//!
//! The pipeline is deliberately bubble-first: OCR regions are validated against
//! the page (a light, uniform bubble with dark strokes), split when one Tesseract
//! block spans two bubbles, unioned across page boundaries, re-read from an
//! upscaled crop when the first pass was partial, and only then translated. The
//! cleaner erases text strokes instead of diffusing a rectangle, and every item
//! is fitted with the real font metrics of a bundled Cyrillic-capable face.

use ab_glyph::{Font, PxScale, ScaleFont};
use rayon::prelude::*;
use serde_json::{json, Value};
use std::collections::{BTreeMap, HashMap, HashSet};
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};
use zato_pereveli_studio_lib::ai_settings::ProviderConfig;
use zato_pereveli_studio_lib::{
    ai, chapter, cleaner, exporter, manga, ocr, offline_mt, project, render, smart_crop, stitcher,
    textfit, util, visualqa,
};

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

/// Credits/logo lines OCR'd with errors ("让人 狼攻月文化", "国有奇艺温画独家作品").
/// Only used to drop bubbles on pages already classified as Credits, so real
/// story text on a light page is still translated.
fn is_credits_text(text: &str) -> bool {
    is_watermark(text)
        || text.contains("月文化")
        || text.contains("奇艺")
        || text.contains("童话")
        || text.contains("童話")
}

fn is_watermark(text: &str) -> bool {
    const MARKERS: [&str; 43] = [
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
        "脚本",
        "平台编辑",
        "责任编辑",
        "编辑",
        "編輯",
        "腳本",
        "責任編輯",
        "編劇",
        "主編",
    ];
    MARKERS.iter().any(|marker| text.contains(marker))
}

/// Drops strokes Tesseract reports on artwork and collapses spaces between CJK.
fn clean_text(text: &str) -> String {
    text.split('\n')
        .map(clean_text_line)
        .filter(|line| !line.is_empty())
        .collect::<Vec<_>>()
        .join("\n")
}

fn clean_text_line(text: &str) -> String {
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
    let line = out
        .split_whitespace()
        .filter(|token| token.chars().any(|ch| ch.is_alphanumeric() || is_cjk(ch)))
        .filter(|token| {
            // In a CJK line, a short Latin/digit token is almost always artwork
            // noise (`7`, `11`, `Nm`), not dialogue.
            let has_cjk = token.chars().any(is_cjk);
            has_cjk || token.chars().filter(|ch| ch.is_alphanumeric()).count() > 3
        })
        .collect::<Vec<_>>()
        .join(" ");
    if is_noise_line(&line) {
        String::new()
    } else {
        line
    }
    .trim()
    .to_string()
}

/// Lines that are almost certainly artwork/credits, not dialogue. Mirrors the
/// classification filters the local line had: a CJK line with mostly Latin or
/// a handful of glyphs on a busy background is noise. Short CJK-only replies
/// ("嗯", "啊") are kept: they are valid dialogue.
fn is_noise_line(text: &str) -> bool {
    if text.is_empty() || is_watermark(text) {
        return true;
    }
    let visible = text.chars().filter(|ch| !ch.is_whitespace()).count();
    if visible == 0 {
        return true;
    }
    let cjk = cjk_count(text);
    if cjk == 0 {
        return true;
    }
    let latin = text.chars().filter(|ch| ch.is_ascii_alphabetic()).count();
    if latin >= 2 && cjk < 6 {
        return true;
    }
    if visible > 6 && (cjk as f32 / visible as f32) < 0.3 {
        return true;
    }
    false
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
    kind: String,
}

/// One layout shared by the fit check and the renderer. `rect` is page-local
/// for `page`; the renderer receives `lines` verbatim and must not re-wrap.
#[derive(Clone, Debug)]
struct BubbleLayout {
    source: &'static str,
    page: usize,
    polygon: Option<textfit::Polygon>,
    fits: bool,
    size: f32,
    lines: Vec<String>,
    rect: textfit::Rect,
    reason: String,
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
    ordered.sort_by_key(|a| (a.y as i32, a.x as i32));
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
    let total = width * height;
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
        for (j, inner) in regions.iter().enumerate() {
            if i == j {
                continue;
            }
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
                regions.sort_by_key(|a| (a.y as i32, a.x as i32));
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
        kind: "Speech".to_string(),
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

/// Flags that justify one more translation with a stronger instruction.
/// Cosmetic `fragment` is reported but does not trigger a rewrite.
fn needs_retry(source: &str, target: &str) -> bool {
    manga::qa_flags(source, target).iter().any(|flag| {
        matches!(
            *flag,
            "untranslated_cjk" | "truncated" | "idiom_miss" | "too_short" | "ocr_noise"
        )
    })
}

/// Sort bubbles with the canonical `manga::sort_reading_order` (page, y, then x
/// or right-to-left x) and keep the pipeline's `Bubble` payloads.
fn apply_reading_order(bubbles: &mut Vec<Bubble>, right_to_left: bool) {
    if bubbles.len() < 2 {
        return;
    }
    let mut regions: Vec<ocr::OcrRegion> = bubbles
        .iter()
        .enumerate()
        .map(|(index, bubble)| ocr::OcrRegion {
            id: index.to_string(),
            page_index: bubble.page,
            x: bubble.x,
            y: bubble.y,
            w: bubble.w,
            h: bubble.h,
            text: String::new(),
            confidence: bubble.conf,
            language: String::new(),
            order: index,
        })
        .collect();
    manga::sort_reading_order(&mut regions, right_to_left);
    let order: Vec<usize> = regions
        .iter()
        .filter_map(|region| region.id.parse::<usize>().ok())
        .collect();
    let mut taken: Vec<Option<Bubble>> = bubbles.drain(..).map(Some).collect();
    for index in order {
        if let Some(bubble) = taken.get_mut(index).and_then(Option::take) {
            bubbles.push(bubble);
        }
    }
}

/// Local Argos/CTranslate2 translation (zh→en→ru pivot). Free and offline,
/// used when no API quota is available.
fn translate_offline(text: &str, glossary: &[(String, String)]) -> Result<String, String> {
    offline_mt::translate_with_glossary(offline_mt::cache(), "zh", "ru", text, glossary)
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

const BASE_TRANSLATION_INSTRUCTIONS: &str =
    "Переведи реплику китайской маньхуа на естественный литературный русский. \
     Переводи реплику целиком, не обрывай предложение и не добавляй многоточие, если его нет в оригинале. \
     Не оставляй китайские иероглифы: имена собственные транслитерируй кириллицей по пиньиню. \
     Сохраняй смысл, эмоцию и краткость. Не добавляй пояснений и кавычек.";

fn translate_with_retry(
    provider: &ProviderConfig,
    key: &str,
    id: &str,
    source: &str,
    glossary: &[(String, String)],
    context: &str,
) -> Result<String, String> {
    let base_instructions = BASE_TRANSLATION_INSTRUCTIONS;
    let requests = vec![(id.to_string(), source.to_string())];
    let first = translate_call(
        provider,
        key,
        &requests,
        glossary,
        context,
        base_instructions,
    );
    let mut text = first?
        .into_iter()
        .find(|(key, _)| key == id)
        .map(|(_, value)| value)
        .unwrap_or_default();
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

fn measure_font(font: &ab_glyph::FontArc, text: &str, size: f32) -> f32 {
    let scaled = font.as_scaled(PxScale::from(size));
    text.chars()
        .map(|ch| scaled.h_advance(font.glyph_id(ch)))
        .sum()
}

fn bubble_local_rect(bubble: &Bubble, page_y: u32) -> textfit::Rect {
    textfit::Rect {
        x: bubble.x,
        y: bubble.y - page_y as f32,
        w: bubble.w,
        h: bubble.h,
    }
}

fn ellipse_polygon(rect: textfit::Rect) -> textfit::Polygon {
    textfit::Polygon::ellipse(
        rect.x + rect.w / 2.0,
        rect.y + rect.h / 2.0,
        (rect.w / 2.0 - 3.0).max(4.0),
        (rect.h / 2.0 - 3.0).max(4.0),
        48,
    )
}

/// Approximate the real bubble interior with the connected light region around
/// the bubble centre. Falls back to an inscribed ellipse when no clean interior
/// is found.
fn bubble_polygon(page: &image::RgbImage, bubble: &Bubble, page_y: u32) -> textfit::Polygon {
    let local = bubble_local_rect(bubble, page_y);
    let fallback = ellipse_polygon(local);
    let x0 = local.x.max(0.0) as u32;
    let y0 = local.y.max(0.0) as u32;
    let x1 = ((local.x + local.w) as u32).min(page.width());
    let y1 = ((local.y + local.h) as u32).min(page.height());
    if x1 <= x0 + 6 || y1 <= y0 + 6 {
        return fallback;
    }
    let crop = image::imageops::crop_imm(page, x0, y0, x1 - x0, y1 - y0).to_image();
    let (cw, ch) = crop.dimensions();
    let mut seed = None;
    'outer: for radius in 0..=10u32 {
        for dy in -(radius as i32)..=radius as i32 {
            for dx in -(radius as i32)..=radius as i32 {
                let px = cw as i32 / 2 + dx;
                let py = ch as i32 / 2 + dy;
                if px < 0 || py < 0 || px >= cw as i32 || py >= ch as i32 {
                    continue;
                }
                let pixel = crop.get_pixel(px as u32, py as u32);
                let luma =
                    0.299 * pixel[0] as f32 + 0.587 * pixel[1] as f32 + 0.114 * pixel[2] as f32;
                if luma > 190.0 {
                    seed = Some((px as u32, py as u32));
                    break 'outer;
                }
            }
        }
    }
    let Some(seed) = seed else {
        return fallback;
    };
    let Ok(mask) = cleaner::magic_wand(
        &crop,
        &cleaner::MagicWand {
            seed,
            tolerance: 32,
            contiguous: true,
        },
    ) else {
        return fallback;
    };
    let mut lefts = Vec::new();
    let mut rights = Vec::new();
    for y in 0..ch {
        let mut left = None;
        let mut right = None;
        for x in 0..cw {
            if mask.get(x, y) != 0 {
                if left.is_none() {
                    left = Some(x);
                }
                right = Some(x);
            }
        }
        if let (Some(left), Some(right)) = (left, right) {
            if right > left + 2 {
                lefts.push((x0 as f32 + left as f32, y0 as f32 + y as f32));
                rights.push((x0 as f32 + right as f32, y0 as f32 + y as f32));
            }
        }
    }
    if lefts.len() < 5 {
        return fallback;
    }
    let mut points = lefts;
    points.extend(rights.into_iter().rev());
    let mut min_x = f32::MAX;
    let mut min_y = f32::MAX;
    let mut max_x = f32::MIN;
    let mut max_y = f32::MIN;
    for (x, y) in &points {
        min_x = min_x.min(*x);
        min_y = min_y.min(*y);
        max_x = max_x.max(*x);
        max_y = max_y.max(*y);
    }
    let polygon_area = (max_x - min_x).max(0.0) * (max_y - min_y).max(0.0);
    // A seed inside a letter hole or a tiny light patch gives a useless
    // polygon; require a meaningful part of the bubble box.
    if polygon_area < 0.35 * (local.w * local.h).max(1.0)
        || (max_x - min_x) < local.w * 0.4
        || (max_y - min_y) < local.h * 0.4
    {
        return fallback;
    }
    let polygon = textfit::Polygon::new(points);
    // A self-intersecting or degenerate outline makes containment meaningless.
    if polygon.validate().is_err() {
        return fallback;
    }
    polygon
}

fn main() {
    let chapter = PathBuf::from(env_or("CH69_CHAPTER", "/tmp/ch69/Глава_69"));
    let chapter_label = chapter
        .file_name()
        .map(|value| value.to_string_lossy().replace('_', " "))
        .unwrap_or_else(|| "Глава".to_string());
    let chapter_number: u32 = chapter_label
        .split_whitespace()
        .find_map(|part| part.parse().ok())
        .or_else(|| {
            let digits: String = chapter_label.chars().filter(|c| c.is_ascii_digit()).collect();
            digits.parse().ok()
        })
        // The historical default chapter of this example driver; never emit
        // a bogus "Глава_0" artifact name for an unnumbered folder.
        .unwrap_or(69);
    let out = PathBuf::from(env_or("CH69_OUT", "/tmp/ch69/out"));
    let stage = env_or("CH69_STAGE", "all");
    let language = env_or("CH69_LANG", "chi_auto");
    let base_url = env_or("CH69_BASE", "https://generativelanguage.googleapis.com");
    let kind = env_or("CH69_KIND", "gemini");
    let offline_kind = kind == "offline";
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

    // --- chapter assembly (before OCR: cross-page logic uses this map) ---
    let mut page_stats = Vec::with_capacity(total_pages);
    for index in 0..total_pages {
        let crop = page_crop(&stitched.image, &stitched.page_infos, index);
        page_stats.push(chapter::page_stats(&crop));
    }
    let page_inputs: Vec<(usize, u32, u32, u32)> = (0..total_pages)
        .map(|index| {
            let page = &stitched.page_infos[index];
            (index, page.width, page.height, page.y)
        })
        .collect();
    let direction = if language.starts_with("jpn") {
        chapter::ReadingDirection::RightToLeft
    } else {
        chapter::ReadingDirection::LeftToRight
    };
    let chapter_map = chapter::build_chapter_map(&page_inputs, &page_stats, direction);
    let chapter_validation = chapter_map.validate();
    std::fs::write(
        out.join("chapter_map.json"),
        serde_json::to_string_pretty(&chapter_map).unwrap_or_default(),
    )
    .ok();
    report["chapterMap"] = json!({
        "pages": chapter_map.pages.len(),
        "stripHeight": chapter_map.strip_height,
        "valid": chapter_validation.is_ok(),
        "error": chapter_validation.as_ref().err(),
        "kinds": chapter_map.pages.iter().map(|page| format!("{:?}", page.kind)).collect::<Vec<_>>(),
    });
    if let Err(error) = &chapter_validation {
        println!("chapter map invalid: {error}");
    }
    let skip_pages: HashSet<usize> = chapter_map
        .pages
        .iter()
        .enumerate()
        .filter(|(_, node)| node.kind == chapter::PageKind::Cover)
        .map(|(index, _)| index)
        .collect();

    println!("== ocr ==");
    let t0 = Instant::now();
    let use_manifest = std::env::var("CH69_MANIFEST").is_ok();
    let page_indices: Vec<usize> = (0..total_pages)
        .filter(|index| pages_list.is_empty() || pages_list.contains(&(index + 1)))
        .filter(|index| !skip_pages.contains(index))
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
        for (j, b) in bubbles.iter().enumerate() {
            if i == j || merged_indices.contains(&j) {
                continue;
            }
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
            // The chapter map decides which page carries the text: the part of
            // the union with the most height, in page-local coordinates.
            let parts = chapter_map.split_rect_across_pages(union_x, union_y, union_w, union_h);
            let (text_page, place) = parts
                .iter()
                .max_by(|a, b| {
                    a.1 .3
                        .partial_cmp(&b.1 .3)
                        .unwrap_or(std::cmp::Ordering::Equal)
                })
                .map(|(page, (px, py, pw, ph))| {
                    let strip_y = chapter_map
                        .page(*page)
                        .map(|node| node.strip_y)
                        .unwrap_or(0) as f32;
                    (*page, (*px, strip_y + *py, *pw, *ph))
                })
                .unwrap_or((top.page, (union_x, union_y, union_w, union_h)));
            extra_bubbles.push(Bubble {
                id: format!("bub-{}-{}", top.page, bottom.page),
                page: top.page,
                x: union_x,
                y: union_y,
                w: union_w,
                h: union_h,
                text,
                conf,
                place,
                text_page,
                cross_page: true,
                reocr: true,
                translation: String::new(),
                status: "cross-page".to_string(),
                kind: "Speech".to_string(),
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
    final_bubbles.sort_by_key(|a| (a.y as i32, a.x as i32));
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
    let text_only = std::env::var("CH69_MANIFEST_TEXT_ONLY").is_ok();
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
                        // Split the curated box with the chapter map instead of
                        // guessing at the seam: the page with the largest part
                        // gets the text, and `place` is that part.
                        let parts = chapter_map.split_rect_across_pages(x, y, w, h);
                        let crosses = parts.len() > 1;
                        let (text_page, place) = parts
                            .iter()
                            .max_by(|a, b| {
                                a.1 .3
                                    .partial_cmp(&b.1 .3)
                                    .unwrap_or(std::cmp::Ordering::Equal)
                            })
                            .map(|(part_page, (px, py, pw, ph))| {
                                let strip_y = chapter_map
                                    .page(*part_page)
                                    .map(|node| node.strip_y)
                                    .unwrap_or(0)
                                    as f32;
                                (*part_page, (*px, strip_y + *py, *pw, *ph))
                            })
                            .unwrap_or((page, (x, y, w, h)));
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
                            translation: if text_only {
                                String::new()
                            } else {
                                entry["translation"].as_str().unwrap_or("").to_string()
                            },
                            status: if text_only {
                                "manifest-text".to_string()
                            } else {
                                "manifest".to_string()
                            },
                            kind: "Speech".to_string(),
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

    // --- text classification (integrated from the local line) ---
    // Remote pipeline already rejects watermarks and non-bubble boxes; the
    // classifier adds explicit kinds and confidence for the report, and drops
    // any decoration/SFX/logo that slipped through. Curated manifest entries
    // are always kept: they are human-checked dialogue.
    let mut classification_counts: BTreeMap<String, usize> = BTreeMap::new();
    let mut classified: Vec<Bubble> = Vec::new();
    for bubble in final_bubbles.drain(..) {
        let page = &stitched.page_infos[bubble.page];
        let region = ocr::OcrRegion {
            id: bubble.id.clone(),
            page_index: bubble.page,
            x: bubble.x,
            y: bubble.y,
            w: bubble.w,
            h: bubble.h,
            text: bubble.text.clone(),
            confidence: bubble.conf,
            language: language.clone(),
            order: 0,
        };
        let class = manga::classify(&region, page.y, page.height);
        *classification_counts
            .entry(format!("{:?}", class.kind))
            .or_insert(0) += 1;
        let mut bubble = bubble;
        bubble.kind = format!("{:?}", class.kind);
        let on_credits_page = chapter_map
            .pages
            .get(bubble.page)
            .map(|node| node.kind == chapter::PageKind::Credits)
            .unwrap_or(false);
        if on_credits_page && is_credits_text(&bubble.text) {
            continue;
        }
        let has_punct = bubble.text.chars().any(|ch| {
            matches!(
                ch,
                '。' | '！' | '？' | '…' | '，' | ',' | '!' | '?' | '：' | ':'
            )
        });
        if cjk_count(&bubble.text) < 2 && !has_punct && bubble.status != "manifest" {
            continue;
        }
        if bubble.status == "manifest" || class.translate {
            classified.push(bubble);
        }
    }
    final_bubbles = classified;
    // Reading order is part of the chapter model, not an accident of the OCR
    // order: zh/ko read left-to-right, ja right-to-left.
    apply_reading_order(&mut final_bubbles, language.starts_with("jpn"));

    // --- smart-crop proposals (dry run) ---
    let mut crop_proposals = Vec::new();
    let mut crop_ok = 0usize;
    for index in 0..total_pages {
        let crop = page_crop(&stitched.image, &stitched.page_infos, index);
        let page_y = stitched.page_infos[index].y;
        let protected: Vec<smart_crop::Rect> = final_bubbles
            .iter()
            .filter(|bubble| bubble.page == index)
            .map(|bubble| smart_crop::Rect {
                x: bubble.x.max(0.0) as u32,
                y: (bubble.y - page_y as f32).max(0.0) as u32,
                w: bubble.w.max(1.0) as u32,
                h: bubble.h.max(1.0) as u32,
            })
            .collect();
        let proposal =
            smart_crop::propose_crop(&crop, index, &protected, smart_crop::CropMode::Smart, 12);
        if !proposal.rejected {
            crop_ok += 1;
        }
        crop_proposals.push(proposal);
    }
    std::fs::write(
        out.join("crop_proposals.json"),
        serde_json::to_string_pretty(&crop_proposals).unwrap_or_default(),
    )
    .ok();
    report["smartCrop"] = json!({
        "pages": crop_proposals.len(),
        "proposed": crop_ok,
        "rejected": crop_proposals.len() - crop_ok,
        "applied": false,
    });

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
        "classification": classification_counts,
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
    let mut glossary: Vec<(String, String)> = vec![
        ("杨娜".into(), "Ян На".into()),
        ("穆儿".into(), "Му Эр".into()),
        ("阿成".into(), "А Чэн".into()),
        ("三小姐".into(), "третья мисс".into()),
        ("嫁给我".into(), "выйди за меня замуж".into()),
        ("门禁".into(), "комендантский час".into()),
    ];
    // Optional per-chapter glossary; the built-in list stays as a floor.
    if let Ok(text) = std::fs::read_to_string(out.join("glossary.json")) {
        if let Ok(map) = serde_json::from_str::<HashMap<String, String>>(&text) {
            for (source, target) in map {
                if !glossary.iter().any(|(existing, _)| existing == &source) {
                    glossary.push((source, target));
                }
            }
        }
    }
    let t0 = Instant::now();
    let mut translation_errors: Vec<String> = Vec::new();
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
    if stage == "all" || stage == "translate" {
        let mut ordered: Vec<usize> = (0..final_bubbles.len()).collect();
        ordered.sort_by_key(|index| final_bubbles[*index].page);
        for chunk in ordered.chunks(batch.max(1)) {
            let page = final_bubbles[chunk[0]].page + 1;
            let context = format!(
                "{chapter_label} китайской маньхуа, страница {page}. Соседние реплики: {}",
                chunk
                    .iter()
                    .map(|index| final_bubbles[*index].text.replace('\n', " "))
                    .collect::<Vec<_>>()
                    .join(" | ")
            );
            // API providers translate the whole chunk in one request; free
            // tiers rate-limit per request, so 4 calls instead of 23 matters.
            if !offline_kind {
                let pending: Vec<(String, String)> = chunk
                    .iter()
                    .filter(|index| final_bubbles[**index].translation.trim().is_empty())
                    .map(|index| {
                        (
                            final_bubbles[*index].id.clone(),
                            final_bubbles[*index].text.clone(),
                        )
                    })
                    .collect();
                if !pending.is_empty() {
                    match translate_call(
                        &provider,
                        &api_key,
                        &pending,
                        &glossary,
                        &context,
                        BASE_TRANSLATION_INSTRUCTIONS,
                    ) {
                        Ok(pairs) => {
                            for (id, text) in pairs {
                                if text.trim().is_empty() {
                                    continue;
                                }
                                if let Some(index) =
                                    chunk.iter().find(|index| final_bubbles[**index].id == id)
                                {
                                    if final_bubbles[*index].translation.trim().is_empty() {
                                        final_bubbles[*index].translation = text;
                                        final_bubbles[*index].status = "translated".into();
                                    }
                                }
                            }
                        }
                        Err(error) => translation_errors.push(format!("batch {page}: {error}")),
                    }
                }
            }
            for index in chunk {
                let bubble = &final_bubbles[*index];
                if !bubble.translation.trim().is_empty() {
                    continue;
                }
                let result = if offline_kind {
                    translate_offline(&bubble.text, &glossary)
                } else {
                    translate_with_retry(
                        &provider,
                        &api_key,
                        &bubble.id,
                        &bubble.text,
                        &glossary,
                        &context,
                    )
                };
                match result {
                    Ok(text) => {
                        final_bubbles[*index].translation = text;
                        final_bubbles[*index].status = "translated".into();
                    }
                    Err(error) => {
                        translation_errors.push(format!("{}: {error}", bubble.id));
                        final_bubbles[*index].status = "error".into();
                    }
                }
            }
            println!("translated page {page} ({} bubbles)", chunk.len());
        }

        // QA retry pass: curated manifest replies are never rewritten, and a
        // reply gets at most one extra attempt.
        let retry: Vec<usize> = (0..final_bubbles.len())
            .filter(|index| {
                let bubble = &final_bubbles[*index];
                bubble.status != "manifest"
                    && !bubble.translation.trim().is_empty()
                    && needs_retry(&bubble.text, &bubble.translation)
            })
            .collect();
        if !retry.is_empty() {
            println!("QA retry: {} replies", retry.len());
        }
        for index in retry {
            let source = final_bubbles[index].text.clone();
            let id = final_bubbles[index].id.clone();
            let page = final_bubbles[index].page + 1;
            let context = format!(
                "{chapter_label} китайской маньхуа, страница {page}. Переведи реплику целиком, \
                 сохрани смысл, эмоцию и краткость."
            );
            let strict = "Предыдущий перевод отклонён проверкой качества. Переведи заново: \
                          без китайских иероглифов, без обрыва и без выдуманных деталей.";
            let retried = if offline_kind {
                translate_offline(&source, &glossary)
            } else {
                translate_call(
                    &provider,
                    &api_key,
                    &[(id.clone(), source.clone())],
                    &glossary,
                    &context,
                    strict,
                )
                .map(|pairs| {
                    pairs
                        .into_iter()
                        .find(|(key, _)| key == &id)
                        .map(|(_, value)| value)
                        .unwrap_or_default()
                })
            };
            match retried {
                Ok(value) if !value.trim().is_empty() => {
                    final_bubbles[index].translation = value;
                    final_bubbles[index].status = "retried".into();
                }
                Ok(_) => {}
                Err(error) => translation_errors.push(format!("retry {id}: {error}")),
            }
        }
    }
    // Optional post-edit of machine translations (traceable: ids + status).
    if let Ok(path) = std::env::var("CH69_TRANSLATIONS_EDIT") {
        if let Ok(text) = std::fs::read_to_string(&path) {
            if let Ok(map) = serde_json::from_str::<HashMap<String, String>>(&text) {
                for bubble in final_bubbles.iter_mut() {
                    if let Some(value) = map.get(&bubble.id) {
                        if !value.trim().is_empty() {
                            bubble.translation = value.clone();
                            bubble.status = "edited".into();
                        }
                    }
                }
            }
        }
    }
    let translated_count = final_bubbles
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

    // --- one layout for verification and rendering ---
    // The fitter returns size, lines and the exact block rectangle; the render
    // loop below feeds those lines to the renderer verbatim, so "fits" describes
    // what is actually drawn instead of a separate diagnostic guess.
    let line_spacing = 1.12f32;
    let fit_style = textfit::FitStyle {
        padding: 5.0,
        min_size: 12.0,
        max_size: 48.0,
        line_spacing,
    };
    let mut layout_fonts = render::FontCache::new();
    let mut layouts: HashMap<String, BubbleLayout> = HashMap::new();
    let mut fit_total = 0usize;
    let mut fit_checked = 0usize;
    let mut fit_ok = 0usize;
    let mut fit_skipped = 0usize;
    let mut missing_font = 0usize;
    let mut fit_misses: Vec<Value> = Vec::new();
    let mut missing_glyphs = 0usize;
    for bubble in &final_bubbles {
        fit_total += 1;
        let translation = bubble.translation.trim();
        if translation.is_empty() {
            fit_skipped += 1;
            continue;
        }
        let Some(font) = layout_fonts.get_for_text(&font_family, false, false, translation) else {
            missing_font += 1;
            fit_misses.push(json!({"id": bubble.id, "page": bubble.page + 1, "reason": "no font"}));
            continue;
        };
        missing_glyphs += visualqa::missing_glyphs(&font, translation);
        let cross_page = bubble.cross_page || bubble.page != bubble.text_page;
        let (polygon, source, polygon_page) = if cross_page {
            let page = &stitched.page_infos[bubble.text_page];
            let local = textfit::Rect {
                x: bubble.place.0,
                y: bubble.place.1 - page.y as f32,
                w: bubble.place.2,
                h: bubble.place.3,
            };
            (
                textfit::Polygon::from_rect(local),
                "cross-page",
                bubble.text_page,
            )
        } else {
            let page = &stitched.page_infos[bubble.page];
            let crop = page_crop(&stitched.image, &stitched.page_infos, bubble.page);
            (
                bubble_polygon(&crop, bubble, page.y),
                "polygon",
                bubble.page,
            )
        };
        let line_height = |size: f32| {
            let scaled = font.as_scaled(PxScale::from(size));
            (scaled.ascent() - scaled.descent() + scaled.line_gap()) * line_spacing
        };
        let result = textfit::fit_text_with(
            translation,
            &polygon,
            &fit_style,
            |text, size| measure_font(&font, text, size),
            line_height,
        );
        fit_checked += 1;
        if result.fits {
            fit_ok += 1;
        } else {
            fit_misses.push(json!({
                "id": bubble.id,
                "page": bubble.page + 1,
                "source": source,
                "reason": result.reason,
                "size": result.size,
            }));
        }
        layouts.insert(
            bubble.id.clone(),
            BubbleLayout {
                source,
                page: polygon_page,
                polygon: Some(polygon),
                fits: result.fits,
                size: result.size,
                lines: result.lines,
                rect: result.rect,
                reason: result.reason.to_string(),
            },
        );
    }
    report["textFit"] = json!({
        "total": fit_total,
        "checked": fit_checked,
        "fits": fit_ok,
        "misses": fit_misses.len(),
        "skipped": fit_skipped,
        "missingFont": missing_font,
        "missesList": fit_misses,
        "missingGlyphs": missing_glyphs,
        "rendererUsesVerifiedLayout": true,
    });
    println!(
        "text fit: {fit_ok}/{fit_checked} checked, {fit_skipped} skipped, {missing_font} missing font, {} misses, {missing_glyphs} missing glyphs",
        fit_misses.len()
    );
    // The verified layout is an artifact: size, lines, block and outline can be
    // inspected without re-running the fitter.
    let layout_json: Vec<Value> = final_bubbles
        .iter()
        .filter_map(|bubble| {
            layouts.get(&bubble.id).map(|layout| {
                json!({
                    "id": bubble.id,
                    "page": layout.page + 1,
                    "source": layout.source,
                    "fits": layout.fits,
                    "size": layout.size,
                    "rect": layout.rect,
                    "lines": layout.lines,
                    "polygon": layout.polygon.as_ref().map(|polygon| polygon.points().to_vec()),
                })
            })
        })
        .collect();
    std::fs::write(
        out.join("text_layout.json"),
        serde_json::to_string_pretty(&layout_json).unwrap_or_default(),
    )
    .ok();

    // --- dialogue units: the shared model used by QA, reports and the UI ---
    let dialogue_units: Vec<manga::DialogueUnit> = final_bubbles
        .iter()
        .map(|bubble| manga::DialogueUnit {
            id: bubble.id.clone(),
            region_ids: vec![bubble.id.clone()],
            page_start: bubble.page,
            page_end: bubble.text_page,
            x: bubble.x,
            y: bubble.y,
            w: bubble.w,
            h: bubble.h,
            text: bubble.text.clone(),
            translation: bubble.translation.clone(),
            kind: bubble.kind.clone(),
            confidence: bubble.conf,
            cross_page: bubble.cross_page,
            qa_flags: manga::qa_flags(&bubble.text, &bubble.translation)
                .iter()
                .map(|flag| (*flag).to_string())
                .collect(),
            status: bubble.status.clone(),
        })
        .collect();
    std::fs::write(
        out.join("dialogue_units.json"),
        serde_json::to_string_pretty(&dialogue_units).unwrap_or_default(),
    )
    .ok();
    report["dialogueUnits"] = json!({
        "count": dialogue_units.len(),
        "crossPage": dialogue_units.iter().filter(|unit| unit.cross_page).count(),
    });

    let mut qa_counts: BTreeMap<String, usize> = BTreeMap::new();
    let mut needs_review: Vec<Value> = Vec::new();
    for bubble in &final_bubbles {
        if bubble.translation.trim().is_empty() {
            continue;
        }
        let flags = manga::qa_flags(&bubble.text, &bubble.translation);
        for flag in &flags {
            *qa_counts.entry((*flag).to_string()).or_insert(0) += 1;
        }
        if !flags.is_empty() {
            needs_review.push(json!({
                "id": bubble.id,
                "page": bubble.page + 1,
                "flags": flags,
                "source": bubble.text,
                "target": bubble.translation,
            }));
        }
    }
    report["quality"] = json!({
        "bubbles": final_bubbles.len(),
        "translated": translated_count,
        "flags": qa_counts,
        "needsReview": needs_review,
    });

    println!("== clean ==");
    let mut clean = stitched.image.clone();
    let mut erase_rejected: Vec<Value> = Vec::new();
    let mut erase_applied = 0usize;
    let mut protected_ink = 0usize;
    let mut protected_list: Vec<Value> = Vec::new();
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
        let protected = cleaner::protect_border_ink(&mut clean, &stitched.image, (x, y, w, h));
        if protected > 0 {
            protected_ink += protected;
            protected_list.push(json!({
                "id": bubble.id,
                "page": bubble.page + 1,
                "pixels": protected,
            }));
        }
    }
    let clean_ms = t0.elapsed().as_millis() as u64;
    report["cleaning"] = json!({
        "bubbles": final_bubbles.len(),
        "applied": erase_applied,
        "rejected": erase_rejected,
        "protectedInk": protected_ink,
        "protectedList": protected_list,
        "elapsedMs": clean_ms,
    });
    println!("erased {} / {} boxes", erase_applied, final_bubbles.len());

    let mut fonts = render::FontCache::new();
    let mut items: Vec<Value> = Vec::new();
    let mut min_font = f32::MAX;
    let mut max_font = 0f32;
    let mut overflow: Vec<Value> = Vec::new();
    let mut unrendered: Vec<Value> = Vec::new();
    let mut untranslated_cjk = 0usize;
    let mut truncated = 0usize;
    let mut fragment = 0usize;
    let mut skipped = 0usize;
    let mut ink_reports: Vec<Value> = Vec::new();
    let mut ink_outside_items = 0usize;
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
        let Some(layout) = layouts.get(&bubble.id) else {
            skipped += 1;
            continue;
        };
        if !layout.fits {
            overflow.push(json!({
                "id": bubble.id,
                "page": bubble.page + 1,
                "source": layout.source,
                "reason": layout.reason,
                "fontSize": layout.size,
            }));
        }
        let page_y = stitched.page_infos[layout.page].y as f32;
        if layout.rect.w < 2.0 || layout.rect.h < 2.0 {
            unrendered.push(json!({
                "id": bubble.id,
                "page": bubble.page + 1,
                "reason": "empty safe area",
            }));
            skipped += 1;
            continue;
        }
        min_font = min_font.min(layout.size);
        max_font = max_font.max(layout.size);
        let item = json!({
            "id": format!("item-{}", bubble.id),
            "kind": "text",
            "name": format!("p{}", bubble.text_page + 1),
            "x": layout.rect.x,
            "y": layout.rect.y + page_y,
            "w": layout.rect.w,
            "h": layout.rect.h,
            "rotation": 0,
            "text": translation,
            "lines": &layout.lines,
            "fontFamily": font_family,
            "fontSize": layout.size,
            "bold": false,
            "italic": false,
            "color": "#111111",
            "strokeColor": "#ffffff",
            "strokeWidth": 0,
            "shadow": false,
            "align": "center",
            "verticalAlign": "top",
            "lineSpacing": line_spacing,
            "padding": 0,
            "autoFit": false,
            "bgColor": "#ffffff",
            "bgAlpha": 0,
            "opacity": 1,
            "layer": "text",
            "page": bubble.text_page + 1,
        });
        if let (Some(polygon), Some(layer)) = (
            layout.polygon.as_ref(),
            render::render_item_layer(&item, page_y as i32, &mut fonts),
        ) {
            let ink = visualqa::glyph_ink_inside(&layer.image, layer.dx, layer.dy, polygon);
            if ink.outside_pixels > 0 {
                ink_outside_items += 1;
            }
            ink_reports.push(json!({
                "id": bubble.id,
                "page": layout.page + 1,
                "inkPixels": ink.ink_pixels,
                "outsidePixels": ink.outside_pixels,
                "outsideFraction": ink.outside_fraction,
            }));
        }
        items.push(item);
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
        "unrendered": unrendered,
        "missingGlyphs": missing_glyphs,
        "untranslatedCjk": untranslated_cjk,
        "truncated": truncated,
        "fragment": fragment,
        "inkOutsideItems": ink_outside_items,
        "inkChecks": ink_reports,
    });

    println!("== project ==");
    let project_path = out.join(format!("chapter{chapter_number}.zpsproj"));
    let layers = json!({"original": true, "clean": true, "shapes": true, "text": true});
    let meta = json!({"title": chapter_label, "chapter": chapter_number});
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
            archive_name: format!("Глава_{chapter_number}"),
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
        let long_path = out.join(format!("Глава_{chapter_number}_длинный.png"));
        let long_ok = image::DynamicImage::ImageRgba8(canvas)
            .to_rgb8()
            .save(&long_path)
            .is_ok();
        export_report["long"] = json!({"path": long_path.display().to_string(), "ok": long_ok});
    }
    report["exports"] = export_report;

    // --- visual QA: compare rendered pages with the originals ---
    // Two independent signals: changed pixels outside the allowed boxes (area)
    // and bubble outlines that lost ink (page 62 failure mode, invisible to the
    // area metric because the change sits inside the allowed box).
    let mut qa_pages = Vec::new();
    let mut qa_damage_pages = 0usize;
    let mut max_outside_of_changed = 0f32;
    let mut max_page_area = 0f32;
    let mut erased_ink_total = 0u64;
    for index in 0..total_pages {
        let original = page_crop(&stitched.image, &stitched.page_infos, index);
        let path = pages_dir.join(format!("{:03}.png", index + 1));
        let Ok(final_image) = image::open(&path) else {
            continue;
        };
        let final_rgb = final_image.to_rgb8();
        if final_rgb.width() != original.width() || final_rgb.height() != original.height() {
            continue;
        }
        let diff = visualqa::compare_pages(&original, &final_rgb);
        let page_y = stitched.page_infos[index].y;
        let page_height = stitched.page_infos[index].height;
        let page_top = page_y as f32;
        let page_bottom = (page_y + page_height) as f32;
        // Generous boxes for the area metric: the cleaner works on box + 4 px
        // and may cross a page seam, so pad before the overlap test.
        let allowed: Vec<(u32, u32, u32, u32)> = final_bubbles
            .iter()
            .filter_map(|bubble| {
                let pad = 32.0;
                let top = (bubble.y - pad).max(page_top);
                let bottom = (bubble.y + bubble.h + pad).min(page_bottom);
                if bottom <= top {
                    return None;
                }
                Some((
                    (bubble.x - pad).max(0.0) as u32,
                    (top - page_top).max(0.0) as u32,
                    (bubble.w + pad * 2.0) as u32,
                    ((bottom - top) + pad * 2.0) as u32,
                ))
            })
            .collect();
        let damage = visualqa::cleaning_damage(&original, &final_rgb, &allowed);
        // Ink may only disappear inside the lettering area. The polygon cannot
        // be used here: a magic-wand interior can be smaller than the bubble and
        // then the original lettering itself looks like "outline".
        // Pad before the overlap test: the cleaner erases a box + 4 px, so a
        // bubble that starts on the next page can legally touch this page's
        // last rows. One extra pixel covers the antialiased edge.
        // The cleaner may change the whole OCR box; border-connected ink (the
        // bubble outline) is restored by `cleaner::protect_border_ink`, so the
        // allowed boxes stay the padded OCR boxes.
        let pad = 5.0;
        let mut text_boxes: Vec<(u32, u32, u32, u32)> = Vec::new();
        for bubble in &final_bubbles {
            let (bx, by, bw, bh) = (bubble.x, bubble.y, bubble.w, bubble.h);
            let box_top = (by - pad).max(page_top);
            let box_bottom = (by + bh + pad).min(page_bottom);
            if box_bottom <= box_top {
                continue;
            }
            let width = (bw + pad * 2.0).min(stitched.image.width() as f32 - bx + pad);
            text_boxes.push((
                (bx - pad).max(0.0) as u32,
                (box_top - page_top).max(0.0) as u32,
                width.max(1.0) as u32,
                (box_bottom - box_top) as u32,
            ));
        }
        let erosion = visualqa::erased_ink(&original, &final_rgb, &text_boxes);
        erased_ink_total += erosion.erased_pixels;
        // A ratio needs a floor: a handful of antialiased pixels on a clean
        // page is not damage, while 1% of the page always is.
        const MIN_DAMAGE_PIXELS: u64 = 64;
        let damaged = (damage.outside_of_changed > 0.05
            && damage.changed_outside >= MIN_DAMAGE_PIXELS)
            || damage.page_area_fraction > 0.01
            || erosion.erased_pixels > 0;
        if damaged {
            qa_damage_pages += 1;
        }
        max_outside_of_changed = max_outside_of_changed.max(damage.outside_of_changed);
        max_page_area = max_page_area.max(damage.page_area_fraction);
        qa_pages.push(json!({
            "page": index + 1,
            "changedFraction": diff.changed_fraction,
            "meanAbsDiff": diff.mean_abs_diff,
            "changedPixels": damage.changed_pixels,
            "changedOutside": damage.changed_outside,
            "outsideOfChanged": damage.outside_of_changed,
            "pageAreaFraction": damage.page_area_fraction,
            "erasedInk": erosion.erased_pixels,
            "erasedInkInsideLettering": erosion.erased_inside,
            "damaged": damaged,
        }));
    }
    std::fs::write(
        out.join("visual_qa.json"),
        serde_json::to_string_pretty(&qa_pages).unwrap_or_default(),
    )
    .ok();
    report["visualQa"] = json!({
        "pages": qa_pages.len(),
        "damagePages": qa_damage_pages,
        "maxOutsideOfChanged": max_outside_of_changed,
        "maxPageAreaFraction": max_page_area,
        "erasedInk": erased_ink_total,
        "inkOutsideItems": ink_outside_items,
    });
    println!(
        "visual QA: {} pages, {} damage flags, max outside-of-changed {:.4}, max page area {:.4}, {erased_ink_total} erased ink pixels outside lettering",
        qa_pages.len(),
        qa_damage_pages,
        max_outside_of_changed,
        max_page_area
    );

    report["elapsedMs"] = json!(started.elapsed().as_millis() as u64);
    std::fs::write(
        out.join("report.json"),
        serde_json::to_string_pretty(&report).unwrap(),
    )
    .ok();
    println!("done in {}ms", started.elapsed().as_millis());
}
println!("done in {}ms", started.elapsed().as_millis());
}
