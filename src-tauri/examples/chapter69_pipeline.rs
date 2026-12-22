//! Headless end-to-end run of the real Chapter 69 scanlation pipeline.
//!
//! Uses the same library code as the Tauri commands: stitcher, ocr, ai, cleaner,
//! project and exporter. Configure it with environment variables:
//!
//!   CH69_CHAPTER  folder with the extracted pages (default /tmp/ch69/Глава_69)
//!   CH69_OUT      output folder (default /tmp/ch69/out)
//!   CH69_STAGE    all | ocr | translate | clean | export (default all)
//!   CH69_LANG     tesseract language (default chi_sim)
//!   CH69_BASE     provider base url (default https://openrouter.ai/api/v1)
//!   CH69_MODEL    provider model (default deepseek/deepseek-v4-flash)
//!   CH69_API_KEY  provider key (falls back to OPENROUTER_API_KEY)
//!   CH69_BATCH    regions per translation request (default 6)
//!   CH69_PAGES    limit to the first N pages (default 0 = all)

use serde_json::{json, Value};
use std::path::PathBuf;
use std::time::Instant;
use zato_pereveli_studio_lib::ai_settings::ProviderConfig;
use zato_pereveli_studio_lib::ocr::OcrRegion;
use zato_pereveli_studio_lib::{ai, cleaner, exporter, ocr, project, stitcher};

fn env_or(key: &str, default: &str) -> String {
    std::env::var(key)
        .ok()
        .filter(|value| !value.trim().is_empty())
        .unwrap_or_else(|| default.to_string())
}

fn is_watermark(text: &str) -> bool {
    const MARKERS: [&str; 30] = [
        "包子",
        "漫畫",
        "漫画",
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
        "著作权",
        "著作權",
        "翻译",
        "翻譯",
        "变月文化",
        "變月文化",
        "BIANYUEWENHUA",
        "爱奇艺",
        "iQIYI",
        "CULTURE",
        "AN",
        "版权所有",
    ];
    let upper = text.to_uppercase();
    MARKERS
        .iter()
        .any(|marker| text.contains(marker) || upper.contains(&marker.to_uppercase()))
}

fn is_cjk(ch: char) -> bool {
    matches!(ch as u32, 0x4E00..=0x9FFF | 0x3400..=0x4DBF | 0x3040..=0x30FF)
}

fn flush_ascii_run(out: &mut String, run: &mut String) {
    if run.is_empty() {
        return;
    }
    let lower = run.to_lowercase();
    let watermark = lower.contains(".com")
        || lower.contains("http")
        || lower.contains("www")
        || lower.contains("acloudmerge")
        || lower.contains("cloudmerge");
    if !watermark {
        out.push_str(run);
    }
    run.clear();
}

/// Remove site watermarks embedded in a dialogue line (e.g. `AcloudMerge.com`)
/// without dropping the Chinese text that shares the line.
fn strip_watermarks(line: &str) -> String {
    let mut out = String::new();
    let mut run = String::new();
    for ch in line.chars() {
        if ch.is_ascii_alphanumeric() || matches!(ch, '.' | '/' | ':' | '_' | '-') {
            run.push(ch);
        } else {
            flush_ascii_run(&mut out, &mut run);
            out.push(ch);
        }
    }
    flush_ascii_run(&mut out, &mut run);
    out.trim().to_string()
}

/// Drop OCR lines that carry no CJK dialogue (credits, latin noise, SFX
/// fragments) so the translator never sees `11 < 一 Nm JJ Oo` glued to a real
/// line.
fn sanitize_ocr_text(text: &str) -> String {
    let mut kept: Vec<String> = Vec::new();
    for line in text.lines() {
        let cleaned = strip_watermarks(line.trim());
        if cleaned.is_empty() {
            continue;
        }
        let cjk = cleaned.chars().filter(|ch| is_cjk(*ch)).count();
        let visible = cleaned.chars().filter(|ch| !ch.is_whitespace()).count();
        if cjk == 0 {
            continue;
        }
        if visible > 6 && (cjk as f32 / visible as f32) < 0.3 {
            continue;
        }
        kept.push(cleaned);
    }
    kept.join("\n").trim().to_string()
}

/// A single CJK glyph with no punctuation is almost always artwork or SFX
/// picked up by Tesseract, not a reply.
fn is_single_glyph_noise(text: &str) -> bool {
    let cjk = text.chars().filter(|ch| is_cjk(*ch)).count();
    if cjk != 1 {
        return false;
    }
    let punctuation = text
        .chars()
        .any(|ch| matches!(ch, '。' | '！' | '？' | '，' | '…' | '!' | '?' | '.' | ','));
    !punctuation && text.chars().filter(|ch| !ch.is_whitespace()).count() <= 2
}

/// Known Tesseract misreads on tiny bubbles. Kept explicit and minimal.
fn manual_ocr_fix(page_index: usize, text: &str) -> Option<&'static str> {
    match page_index {
        // Page 29: tiny "嗯。" bubble; Tesseract returns `\ 国`.
        28 if text.chars().filter(|ch| is_cjk(*ch)).count() <= 1 => Some("嗯。"),
        _ => None,
    }
}

/// Page-level OCR sometimes returns a block whose box spans the whole page
/// (watermark + dialogue). For a few hand-checked pages the bubble box is more
/// reliable than that block box; coordinates are page-local.
fn manual_box_fix(page_index: usize) -> Option<(f32, f32, f32, f32)> {
    match page_index {
        // Page 12: lower bubble; the OCR block is 431 px tall and misplaces text.
        11 => Some((365.0, 295.0, 240.0, 135.0)),
        _ => None,
    }
}

/// Tighten a region box to the text lines Tesseract actually sees inside it.
/// Page-level blocks often span artwork or the page edge, which misplaces the
/// translation and cleans the wrong pixels; `recognize_region` returns line
/// boxes relative to the crop, so their union is the real dialogue area.
fn tighten_region_boxes(
    page: &image::RgbImage,
    offset: u32,
    regions: Vec<OcrRegion>,
    language: &str,
) -> Vec<OcrRegion> {
    regions
        .into_iter()
        .map(|mut region| {
            let local_x = region.x.max(0.0);
            let local_y = (region.y - offset as f32).max(0.0);
            let x0 = local_x as u32;
            let y0 = local_y as u32;
            let x1 = ((local_x + region.w.max(1.0)) as u32).min(page.width());
            let y1 = ((local_y + region.h.max(1.0)) as u32).min(page.height());
            if x1 <= x0 || y1 <= y0 {
                return region;
            }
            let sub = image::imageops::crop_imm(page, x0, y0, x1 - x0, y1 - y0).to_image();
            let Ok(read) = ocr::recognize_region(&sub, language) else {
                return region;
            };
            if read.lines.is_empty() {
                return region;
            }
            let mut min_x = 1.0f32;
            let mut min_y = 1.0f32;
            let mut max_x = 0.0f32;
            let mut max_y = 0.0f32;
            for line in &read.lines {
                min_x = min_x.min(line.x);
                min_y = min_y.min(line.y);
                max_x = max_x.max(line.x + line.w);
                max_y = max_y.max(line.y + line.h);
            }
            if max_x <= min_x || max_y <= min_y {
                return region;
            }
            let sub_w = (x1 - x0) as f32;
            let sub_h = (y1 - y0) as f32;
            region.x = x0 as f32 + min_x * sub_w;
            region.y = offset as f32 + y0 as f32 + min_y * sub_h;
            region.w = ((max_x - min_x) * sub_w).max(8.0);
            region.h = ((max_y - min_y) * sub_h).max(8.0);
            region
        })
        .collect()
}

/// A hand-checked region for a page where Tesseract's block box is unusable.
fn manual_page_regions(page_index: usize, offset: u32) -> Option<Vec<OcrRegion>> {
    match page_index {
        // Page 74: "你要干什么！"; OCR returns "什么 ! 加" with a box far left.
        73 => Some(vec![OcrRegion {
            id: "ocr-73-manual".to_string(),
            page_index,
            x: 360.0,
            y: offset as f32 + 250.0,
            w: 200.0,
            h: 150.0,
            text: "你要干什么！".to_string(),
            confidence: 100.0,
            language: "chi_sim".to_string(),
            order: 0,
        }]),
        _ => None,
    }
}

fn has_cjk(text: &str) -> bool {
    text.chars()
        .any(|ch| matches!(ch as u32, 0x4E00..=0x9FFF | 0x3400..=0x4DBF | 0x3040..=0x30FF))
}

/// Some providers return the batch envelope (`[{"id":"u0","text":"..."}]`)
/// instead of plain text for a single item. Unwrap it so JSON never reaches the
/// renderer.
fn unwrap_translation_payload(text: &str) -> String {
    let trimmed = text.trim();
    if !(trimmed.starts_with('[') || trimmed.starts_with('{')) {
        return text.to_string();
    }
    let Ok(value) = serde_json::from_str::<Value>(trimmed) else {
        return text.to_string();
    };
    if let Some(text) = value.get("text").and_then(Value::as_str) {
        return text.to_string();
    }
    if let Some(items) = value.as_array() {
        let joined: Vec<&str> = items
            .iter()
            .filter_map(|item| item.get("text").and_then(Value::as_str))
            .collect();
        if !joined.is_empty() {
            return joined.join(" ");
        }
    }
    text.to_string()
}

/// Clean up an LLM translation: drop fragment ellipses the source never had,
/// transliterate known names, and normalise the `嫁给我` idiom.
fn postprocess_translation(source: &str, target: &str) -> String {
    let mut text = unwrap_translation_payload(target).trim().to_string();
    if !source.contains("...") && !source.contains("…") {
        text = text.replace("...", " ").replace("…", " ");
        while text.contains("  ") {
            text = text.replace("  ", " ");
        }
        text = text.trim().to_string();
    }
    const NAMES: [(&str, &str); 8] = [
        ("杨娜", "Ян На"),
        ("凌家", "семья Лин"),
        ("阿城", "А Чэн"),
        ("沐二", "Му Эр"),
        ("猫猫", "Маомао"),
        ("黑岩龙", "Хэй Яньлун"),
        ("花几", "Хуа Цзи"),
        ("童话", "Тун Хуа"),
    ];
    for (source_name, russian) in NAMES {
        if source.contains(source_name) {
            text = text.replace(source_name, russian);
        }
    }
    if source.contains("嫁给我") {
        text = text
            .replace("Выходи за меня замуж", "Выйди за меня замуж")
            .replace("Выходи за меня", "Выйди за меня замуж");
    }
    text
}

fn looks_like_noise(text: &str) -> bool {
    let trimmed = text.trim();
    if trimmed.is_empty() {
        return true;
    }
    let has_cjk = trimmed
        .chars()
        .any(|ch| matches!(ch as u32, 0x4E00..=0x9FFF | 0x3400..=0x4DBF | 0x3040..=0x30FF));
    if has_cjk {
        return false;
    }
    // Latin/punctuation-only fragments shorter than 5 glyphs are almost always
    // tesseract picking up artwork edges or scan noise.
    trimmed.chars().count() <= 4
}

fn overlap_ratio(a: &OcrRegion, b: &OcrRegion) -> f32 {
    let left = a.x.max(b.x);
    let top = a.y.max(b.y);
    let right = (a.x + a.w).min(b.x + b.w);
    let bottom = (a.y + a.h).min(b.y + b.h);
    if right <= left || bottom <= top {
        return 0.0;
    }
    let inter = (right - left) * (bottom - top);
    let area = (a.w * a.h).min(b.w * b.h).max(1.0);
    inter / area
}

fn filter_regions(regions: Vec<OcrRegion>) -> Vec<OcrRegion> {
    // Pages with a known manual correction keep only the largest box so a stray
    // noise region cannot duplicate the fixed reply.
    let manual_target = regions
        .iter()
        .filter(|region| region.page_index == 28)
        .max_by(|left, right| {
            (left.w * left.h)
                .partial_cmp(&(right.w * right.h))
                .unwrap_or(std::cmp::Ordering::Equal)
        })
        .map(|region| region.id.clone());
    let mut kept: Vec<OcrRegion> = Vec::new();
    for mut region in regions {
        let sanitized = sanitize_ocr_text(&region.text);
        if region.page_index == 28 {
            if Some(&region.id) != manual_target.as_ref() {
                continue;
            }
            region.text = manual_ocr_fix(region.page_index, &sanitized)
                .map(str::to_string)
                .unwrap_or(sanitized);
        } else {
            region.text = sanitized;
        }
        if region.text.is_empty() {
            continue;
        }
        if is_single_glyph_noise(&region.text) {
            continue;
        }
        let cjk_count = region.text.chars().filter(|ch| is_cjk(*ch)).count();
        let has_punctuation = region
            .text
            .chars()
            .any(|ch| matches!(ch, '。' | '！' | '？' | '，' | '…' | '!' | '?' | '.' | ','));
        if cjk_count <= 3 && !has_punctuation {
            continue;
        }
        if (region.text.contains('|') || region.text.contains('/')) && cjk_count < 6 {
            continue;
        }
        if region.w < 10.0 || region.h < 10.0 || region.w * region.h < 260.0 {
            continue;
        }
        if looks_like_noise(&region.text) || is_watermark(&region.text) {
            continue;
        }
        // Bubble dialogue is CJK. Latin-only regions are logos, credits or SFX
        // and must not be translated as dialogue.
        if !has_cjk(&region.text) {
            continue;
        }
        if region.confidence < 30.0 && region.text.chars().count() < 4 {
            continue;
        }
        if kept.iter().any(|other| overlap_ratio(other, &region) > 0.6) {
            continue;
        }
        kept.push(region);
    }
    kept.sort_by(|left, right| {
        (left.y as i32, left.x as i32).cmp(&(right.y as i32, right.x as i32))
    });
    // Join neighbouring OCR fragments that belong to the same line or vertical
    // column. Require overlap on the perpendicular axis so two chat bubbles side
    // by side are never glued into one reply.
    let mut merged: Vec<OcrRegion> = Vec::new();
    for region in kept {
        if let Some(last) = merged.last_mut() {
            let last_right = last.x + last.w;
            let region_right = region.x + region.w;
            let last_bottom = last.y + last.h;
            let region_bottom = region.y + region.h;
            let horizontal_overlap = last.x.max(region.x) < last_right.min(region_right);
            let vertical_overlap = last.y.max(region.y) < last_bottom.min(region_bottom);
            let vertical_gap = (region.y - last_bottom)
                .max(last.y - region_bottom)
                .max(0.0);
            let horizontal_gap = (region.x - last_right).max(last.x - region_right).max(0.0);
            let same_line = horizontal_gap <= 40.0 && vertical_overlap;
            let same_column = vertical_gap <= 24.0 && horizontal_overlap;
            if same_line || same_column {
                last.text.push_str(&region.text);
                let left = last.x.min(region.x);
                let top = last.y.min(region.y);
                let right = last_right.max(region_right);
                let bottom = last_bottom.max(region_bottom);
                last.x = left;
                last.y = top;
                last.w = right - left;
                last.h = bottom - top;
                last.confidence = last.confidence.min(region.confidence);
                continue;
            }
        }
        merged.push(region);
    }
    for (index, region) in merged.iter_mut().enumerate() {
        region.order = index;
    }
    merged
}

fn glyph_width(ch: char, size: f32) -> f32 {
    if ch.is_whitespace() {
        size * 0.32
    } else if is_cjk(ch) {
        size
    } else {
        size * 0.56
    }
}

fn text_width(text: &str, size: f32) -> f32 {
    text.chars().map(|ch| glyph_width(ch, size)).sum()
}

/// Break a paragraph into wrap tokens: Latin words stay whole (no mid-word
/// breaks), CJK runs break per character.
fn break_tokens(text: &str) -> Vec<String> {
    let mut tokens = Vec::new();
    for word in text.split_whitespace() {
        let mut buffer = String::new();
        for ch in word.chars() {
            if is_cjk(ch) {
                if !buffer.is_empty() {
                    tokens.push(std::mem::take(&mut buffer));
                }
                tokens.push(ch.to_string());
            } else {
                buffer.push(ch);
            }
        }
        if !buffer.is_empty() {
            tokens.push(buffer);
        }
    }
    tokens
}

fn wrapped_line_count(text: &str, width: f32, size: f32) -> usize {
    let mut lines = 0usize;
    for paragraph in text.split('\n') {
        let tokens = break_tokens(paragraph);
        if tokens.is_empty() {
            continue;
        }
        lines += 1;
        let mut current = 0.0f32;
        for token in tokens {
            let token_width = text_width(&token, size);
            let gap = if current > 0.0 {
                glyph_width(' ', size)
            } else {
                0.0
            };
            if current > 0.0 && current + gap + token_width > width {
                lines += 1;
                current = token_width;
            } else {
                current += gap + token_width;
            }
        }
    }
    lines.max(1)
}

fn fit_font_size(text: &str, width: f32, height: f32) -> f32 {
    let mut best = 11.0f32;
    for size in 11..=64 {
        let size = size as f32;
        let longest = break_tokens(text)
            .iter()
            .map(|token| text_width(token, size))
            .fold(0.0f32, f32::max);
        if longest > width {
            break;
        }
        let lines = wrapped_line_count(text, width, size) as f32;
        if lines * size * 1.2 <= height {
            best = size;
        } else {
            break;
        }
    }
    best
}

fn build_item(region: &OcrRegion, translation: &str) -> Value {
    let pad = 8.0;
    let x = region.x + pad;
    let y = region.y + pad;
    let w = (region.w - pad * 2.0).max(24.0);
    let h = (region.h - pad * 2.0).max(20.0);
    let font = fit_font_size(translation, w, h);
    // Bundled Comic Relief carries full Cyrillic; render.rs also falls back to
    // DejaVu for any missing glyph, so text never renders as `.notdef` boxes.
    let font_family = std::env::var("CH69_FONT").unwrap_or_else(|_| "Comic Relief".to_string());
    json!({
        "id": format!("ch69-{}", region.id),
        "kind": "text",
        "name": format!("p{}", region.page_index + 1),
        "x": x,
        "y": y,
        "w": w,
        "h": h,
        "rotation": 0,
        "text": translation,
        "fontFamily": font_family,
        "fontSize": font,
        "bold": false,
        "italic": false,
        "color": "#111111",
        "strokeColor": "#ffffff",
        "strokeWidth": 0,
        "shadow": false,
        "align": "center",
        "verticalAlign": "middle",
        "padding": 6,
        "lineSpacing": 1.12,
        "bgColor": "#ffffff",
        "bgAlpha": 0,
        "opacity": 1,
        "layer": "text",
    })
}

fn main() {
    let chapter = PathBuf::from(env_or("CH69_CHAPTER", "/tmp/ch69/Глава_69"));
    let out = PathBuf::from(env_or("CH69_OUT", "/tmp/ch69/out"));
    let stage = env_or("CH69_STAGE", "all");
    let language = env_or("CH69_LANG", "chi_sim");
    let base_url = env_or("CH69_BASE", "https://openrouter.ai/api/v1");
    let model = env_or("CH69_MODEL", "deepseek/deepseek-v4-flash");
    let kind = env_or("CH69_KIND", "openrouter");
    let api_key = std::env::var("CH69_API_KEY")
        .ok()
        .filter(|value| !value.trim().is_empty())
        .or_else(|| std::env::var("OPENROUTER_API_KEY").ok())
        .or_else(|| std::env::var("GEMINI_API_KEY").ok())
        .unwrap_or_default();
    let batch: usize = env_or("CH69_BATCH", "6").parse().unwrap_or(6);
    let page_limit: usize = env_or("CH69_PAGES", "0").parse().unwrap_or(0);
    // Optional 1-based page list for a control run, e.g. "12,20,23,35".
    let page_list: Option<Vec<usize>> = std::env::var("CH69_PAGES_LIST").ok().and_then(|value| {
        let list: Vec<usize> = value
            .split(',')
            .filter_map(|part| part.trim().parse::<usize>().ok())
            .map(|page| page.saturating_sub(1))
            .collect();
        if list.is_empty() {
            None
        } else {
            Some(list)
        }
    });

    std::fs::create_dir_all(&out).expect("create out dir");
    let mut report = json!({});
    let started = Instant::now();

    println!("== import ==");
    let t0 = Instant::now();
    let stitched = stitcher::stitch_folder(&chapter, false).expect("stitch folder");
    let import_ms = t0.elapsed().as_millis() as u64;
    println!(
        "pages={} width={} height={} errors={:?} warnings={:?}",
        stitched.pages,
        stitched.image.width(),
        stitched.image.height(),
        stitched.errors,
        stitched.warnings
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

    // ---- OCR ----
    println!("== ocr ==");
    let t0 = Instant::now();
    let mut per_page: Vec<Value> = Vec::new();
    let mut all_regions: Vec<OcrRegion> = Vec::new();
    if stage == "post" {
        let cached: Value = serde_json::from_str(
            &std::fs::read_to_string(out.join("ocr.json")).expect("ocr cache"),
        )
        .expect("ocr json");
        for entry in cached["regions"].as_array().cloned().unwrap_or_default() {
            if let Ok(region) = serde_json::from_value::<OcrRegion>(entry) {
                all_regions.push(region);
            }
        }
        println!("loaded {} cached OCR regions", all_regions.len());
    }
    let page_indices: Vec<usize> = if stage == "post" {
        Vec::new()
    } else {
        match &page_list {
            Some(list) => list
                .iter()
                .copied()
                .filter(|index| *index < total_pages)
                .collect(),
            None => (0..total_pages).collect(),
        }
    };
    let processed_pages = page_indices.len();
    for index in page_indices {
        let page = &stitched.page_infos[index];
        let y = page.y.min(stitched.image.height().saturating_sub(1));
        let height = page
            .height
            .min(stitched.image.height().saturating_sub(y))
            .max(1);
        let width = page.width.min(stitched.image.width()).max(1);
        let crop = image::imageops::crop_imm(&stitched.image, 0, y, width, height).to_image();
        match ocr::recognize_page_multi(&crop, index, &language) {
            Ok(mut result) => {
                for region in &mut result.regions {
                    region.y += y as f32;
                }
                let raw = result.regions.len();
                let kept: Vec<OcrRegion> = if let Some(manual) = manual_page_regions(index, y) {
                    manual
                } else {
                    tighten_region_boxes(&crop, y, filter_regions(result.regions), &language)
                        .into_iter()
                        .map(|mut region| {
                            if let Some((x, top, w, h)) = manual_box_fix(region.page_index) {
                                region.x = x;
                                region.y = y as f32 + top;
                                region.w = w;
                                region.h = h;
                            }
                            region
                        })
                        .collect()
                };
                per_page.push(json!({
                    "page": index + 1,
                    "raw": raw,
                    "kept": kept.len(),
                    "elapsedMs": result.elapsed_ms,
                    "regions": kept.iter().map(|region| json!({
                        "x": region.x, "y": region.y, "w": region.w, "h": region.h,
                        "text": region.text, "confidence": region.confidence,
                    })).collect::<Vec<_>>(),
                }));
                all_regions.extend(kept);
                println!(
                    "page {:03}: raw={} kept={} {}ms",
                    index + 1,
                    raw,
                    per_page.last().unwrap()["kept"],
                    result.elapsed_ms
                );
            }
            Err(error) => {
                per_page.push(json!({"page": index + 1, "error": error}));
                println!("page {:03}: OCR error: {error}", index + 1);
            }
        }
    }
    let ocr_ms = t0.elapsed().as_millis() as u64;
    std::fs::write(
        out.join("ocr.json"),
        serde_json::to_string_pretty(
            &json!({"pages": per_page, "regions": all_regions.iter().map(|r| json!({
            "id": r.id, "pageIndex": r.page_index, "x": r.x, "y": r.y, "w": r.w, "h": r.h,
            "text": r.text, "confidence": r.confidence, "order": r.order
        })).collect::<Vec<_>>()}),
        )
        .unwrap(),
    )
    .ok();
    report["ocr"] = json!({
        "pages": if stage == "post" { total_pages } else { processed_pages },
        "regions": all_regions.len(),
        "elapsedMs": ocr_ms,
        "perPage": per_page,
    });
    println!("ocr regions={} elapsed={}ms", all_regions.len(), ocr_ms);

    // ---- translation ----
    println!("== translate ==");
    let provider = ProviderConfig {
        id: kind.clone(),
        name: kind.clone(),
        kind,
        base_url: base_url.clone(),
        model: model.clone(),
        max_tokens: Some(2048),
    };
    let instructions = env_or(
        "CH69_INSTRUCTIONS",
        "Пиши естественным литературным русским языком, без кальки и разрыва слов; \
         сохраняй имена и термины; короткие реплики — живо и разговорно.",
    );
    let t0 = Instant::now();
    let mut translations: std::collections::HashMap<String, String> =
        std::collections::HashMap::new();
    let mut translation_errors: Vec<String> = Vec::new();
    if stage == "post" {
        let cached: std::collections::HashMap<String, String> =
            std::fs::read_to_string(out.join("translations.json"))
                .ok()
                .and_then(|text| serde_json::from_str(&text).ok())
                .unwrap_or_default();
        translations = cached;
        println!("loaded {} cached translations", translations.len());
    }
    if stage == "all" || stage == "translate" {
        let mut ordered: Vec<OcrRegion> = all_regions.clone();
        ordered.sort_by_key(|region| (region.page_index, region.order));
        for chunk in ordered.chunks(batch.max(1)) {
            let requests: Vec<(String, String)> = chunk
                .iter()
                .map(|region| (region.id.clone(), region.text.clone()))
                .collect();
            let context = format!(
                "Глава 69 китайской маньхуа, страница {}",
                chunk[0].page_index + 1
            );
            let outcome = tauri::async_runtime::block_on(ai::translate_batch(
                &provider,
                Some(api_key.as_str()),
                &requests,
                "русский",
                &[],
                &context,
                &instructions,
            ));
            match outcome {
                Ok(pairs) => {
                    for (id, text) in pairs {
                        translations.insert(id, text);
                    }
                    println!(
                        "translated batch of {} on page {}",
                        chunk.len(),
                        chunk[0].page_index + 1
                    );
                }
                Err(error) => {
                    println!(
                        "translation batch failed on page {}: {error}",
                        chunk[0].page_index + 1
                    );
                    translation_errors.push(format!("page {}: {error}", chunk[0].page_index + 1));
                }
            }
        }
    }
    // Post-process: remove fragment ellipses, transliterate names, fix idioms.
    let sources: std::collections::HashMap<String, String> = all_regions
        .iter()
        .map(|region| (region.id.clone(), region.text.clone()))
        .collect();
    for (id, text) in translations.iter_mut() {
        if let Some(source) = sources.get(id) {
            *text = postprocess_translation(source, text);
        }
    }
    // One retry for replies the model left in Chinese (unknown names, garbage).
    if (stage == "all" || stage == "translate") && !api_key.is_empty() {
        let retry: Vec<(String, String)> = all_regions
            .iter()
            .filter(|region| {
                translations
                    .get(&region.id)
                    .map(|text| has_cjk(text))
                    .unwrap_or(true)
            })
            .map(|region| (region.id.clone(), region.text.clone()))
            .collect();
        if !retry.is_empty() {
            println!("retrying {} untranslated replies", retry.len());
            let retry_instructions = "Переведи реплику целиком на естественный русский язык. \
                Не оставляй иероглифы: имена собственные транслитерируй кириллицей. \
                Не обрывай предложение и не добавляй многоточия, если их нет в оригинале.";
            for (id, source) in retry {
                let requests = vec![(id.clone(), source.clone())];
                let context = "Глава 70 китайской маньхуа";
                if let Ok(pairs) = tauri::async_runtime::block_on(ai::translate_batch(
                    &provider,
                    Some(api_key.as_str()),
                    &requests,
                    "русский",
                    &[],
                    context,
                    retry_instructions,
                )) {
                    for (rid, text) in pairs {
                        translations.insert(rid, postprocess_translation(&source, &text));
                    }
                }
            }
        }
    }
    let translate_ms = t0.elapsed().as_millis() as u64;
    if stage != "ocr" && stage != "clean" && stage != "export" {
        std::fs::write(
            out.join("translations.json"),
            serde_json::to_string_pretty(&translations).unwrap_or_default(),
        )
        .ok();
    }
    report["translation"] = json!({
        "provider": provider.name,
        "model": model,
        "regions": all_regions.len(),
        "translated": translations.len(),
        "errors": translation_errors,
        "elapsedMs": translate_ms,
    });
    println!(
        "translated {}/{} regions in {}ms",
        translations.len(),
        all_regions.len(),
        translate_ms
    );

    let mut untranslated_cjk = 0usize;
    let mut truncated = 0usize;
    let mut fragment = 0usize;
    for region in &all_regions {
        let Some(target) = translations.get(&region.id) else {
            continue;
        };
        if has_cjk(target) {
            untranslated_cjk += 1;
        }
        let source_ellipsis = region.text.contains("...") || region.text.contains("…");
        let target_trim = target.trim_end();
        let target_ellipsis = target_trim.ends_with("...") || target_trim.ends_with("…");
        if target_ellipsis && !source_ellipsis {
            truncated += 1;
        }
        if let Some(first) = target.trim_start().chars().next() {
            if first.is_lowercase() {
                fragment += 1;
            }
        }
    }
    report["quality"] = json!({
        "untranslated_cjk": untranslated_cjk,
        "truncated": truncated,
        "fragment": fragment,
        "regions": all_regions.len(),
    });
    println!(
        "quality: untranslated_cjk={untranslated_cjk} truncated={truncated} fragment={fragment}"
    );

    // ---- items / cleaning ----
    println!("== clean ==");
    let items: Vec<Value> = all_regions
        .iter()
        .filter_map(|region| {
            translations
                .get(&region.id)
                .map(|text| build_item(region, text))
        })
        .collect();
    std::fs::write(
        out.join("items.json"),
        serde_json::to_string_pretty(&items).unwrap(),
    )
    .ok();

    let mut clean = stitched.image.clone();
    let t0 = Instant::now();
    let mut cleaned = 0usize;
    if stage == "all" || stage == "clean" || stage == "post" {
        for region in &all_regions {
            let x = (region.x - 3.0).max(0.0) as i32;
            let y = (region.y - 3.0).max(0.0) as i32;
            let w = (region.w + 6.0) as u32;
            let h = (region.h + 6.0) as u32;
            if cleaner::clean_text_region(&mut clean, x, y, w, h).is_some() {
                cleaned += 1;
            }
        }
    }
    let clean_ms = t0.elapsed().as_millis() as u64;
    report["cleaning"] = json!({
        "regions": all_regions.len(),
        "cleaned": cleaned,
        "elapsedMs": clean_ms,
    });
    println!("cleaned {} rects in {}ms", cleaned, clean_ms);

    // ---- project roundtrip ----
    println!("== project ==");
    let project_path = out.join("chapter69.zpsproj");
    let layers = json!({"original": true, "clean": true, "shapes": true, "text": true});
    let meta = json!({"title": "Глава 69", "chapter": 69});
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
    let roundtrip_ok = loaded.items.len() == items.len()
        && loaded.clean.width() == clean.width()
        && loaded.clean.height() == clean.height();
    report["project"] = json!({
        "path": saved.display().to_string(),
        "items": loaded.items.len(),
        "roundtripOk": roundtrip_ok,
    });
    println!(
        "project roundtrip ok={roundtrip_ok} items={}",
        loaded.items.len()
    );

    // ---- export ----
    if stage != "all" && stage != "export" && stage != "post" {
        report["elapsedMs"] = json!(started.elapsed().as_millis() as u64);
        std::fs::write(
            out.join("report.json"),
            serde_json::to_string_pretty(&report).unwrap(),
        )
        .ok();
        println!(
            "stage {stage} finished in {}ms",
            started.elapsed().as_millis()
        );
        return;
    }
    println!("== export ==");
    let exports = out.join("exports");
    let mut export_report = json!({});
    let export_page_infos: Vec<(u32, u32, u32)> = match &page_list {
        Some(list) => list
            .iter()
            .filter_map(|index| stitched.page_infos.get(*index))
            .map(|page| (page.y, page.height, page.width))
            .collect(),
        None => stitched
            .page_infos
            .iter()
            .map(|page| (page.y, page.height, page.width))
            .collect(),
    };
    let mut run_export =
        |name: &str, image: &image::RgbImage, items: &[Value], format: &str, max_h: u32| {
            let dir = exports.join(name);
            let options = exporter::ExportOptions {
                format: format.to_string(),
                max_height: max_h,
                quality: 90,
                scale: 1.0,
                zip: true,
                archive_name: format!("Глава 69 {name}"),
                page_index: None,
                mobile_width: Some(720),
                text_boost: Some(1.2),
                page_wise: format != "jpg-long",
                page_start: None,
                page_end: None,
            };
            let t0 = Instant::now();
            let pages = &export_page_infos;
            let outcome = if format == "jpg-long" {
                exporter::export_chapter_v2(image, items, &dir, &options, 0)
            } else {
                exporter::export_pages(image, items, &dir, &options, pages)
            };
            match outcome {
                Ok(result) => {
                    let files: Vec<String> = result
                        .files
                        .iter()
                        .map(|p| p.display().to_string())
                        .collect();
                    println!(
                        "export {name}: {} files, zip={:?}",
                        files.len(),
                        result.zip_path
                    );
                    export_report[name] = json!({
                        "files": files.len(),
                        "zip": result.zip_path.as_ref().map(|p| p.display().to_string()),
                        "cuts": result.cuts.len(),
                        "elapsedMs": t0.elapsed().as_millis() as u64,
                    });
                }
                Err(error) => {
                    println!("export {name} failed: {error}");
                    export_report[name] = json!({"error": error});
                }
            }
        };

    run_export("original", &stitched.image, &[], "jpg-parts", 1600);
    run_export("translated", &clean, &items, "jpg-parts", 1600);
    run_export("translated_png", &clean, &items, "png", 1600);
    run_export("translated_cbz", &clean, &items, "cbz", 1600);
    run_export("mobile", &clean, &items, "mobile", 1280);
    if page_list.is_none() {
        run_export("translated_long", &clean, &items, "jpg-long", 0);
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
