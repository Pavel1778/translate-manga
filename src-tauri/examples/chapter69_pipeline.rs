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
    const MARKERS: [&str; 18] = [
        "包子",
        "漫畫",
        "漫画",
        "http",
        "www",
        ".com",
        "工作室",
        "汉化",
        "原著",
        "改编",
        "畅销",
        "作者",
        "出品",
        "版权",
        "爱奇艺",
        "iQIYI",
        "CULTURE",
        "AN",
    ];
    MARKERS.iter().any(|marker| text.contains(marker))
}

fn has_cjk(text: &str) -> bool {
    text.chars()
        .any(|ch| matches!(ch as u32, 0x4E00..=0x9FFF | 0x3400..=0x4DBF | 0x3040..=0x30FF))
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
    let mut kept: Vec<OcrRegion> = Vec::new();
    for region in regions {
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
    // Tesseract splits a vertical line into single glyphs (e.g. 六 / 全 / 区).
    // Join nearby glyphs so the model translates the sentence, not each glyph.
    let mut merged: Vec<OcrRegion> = Vec::new();
    for region in kept {
        if let Some(last) = merged.last_mut() {
            let last_right = last.x + last.w;
            let region_right = region.x + region.w;
            let vertical_gap = region.y - (last.y + last.h);
            let horizontal_gap = if region.x > last_right {
                region.x - last_right
            } else if last.x > region_right {
                last.x - region_right
            } else {
                0.0
            };
            if vertical_gap <= 30.0 && horizontal_gap <= 48.0 {
                last.text.push_str(&region.text);
                let left = last.x.min(region.x);
                let top = last.y.min(region.y);
                let right = last_right.max(region_right);
                let bottom = (last.y + last.h).max(region.y + region.h);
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

fn fit_font_size(text: &str, width: f32, height: f32) -> f32 {
    let chars = text.chars().count().max(1) as f32;
    let mut best = 9.0f32;
    for size in 9..=44 {
        let size = size as f32;
        let per_line = (width / (size * 0.62)).max(1.0);
        let lines = (chars / per_line).ceil().max(1.0);
        if lines * size * 1.28 <= height {
            best = size;
        } else {
            break;
        }
    }
    best
}

fn build_item(region: &OcrRegion, translation: &str) -> Value {
    let pad = 4.0;
    let x = region.x + pad;
    let y = region.y + pad;
    let w = (region.w - pad * 2.0).max(24.0);
    let h = (region.h - pad * 2.0).max(20.0);
    let font = fit_font_size(translation, w, h);
    // DejaVu Sans is the default: readable and OCR-verifiable. Comic Neue is a
    // stylistic option (Tesseract cannot read it back for verification).
    let font_family = std::env::var("CH69_FONT").unwrap_or_else(|_| "DejaVu Sans".to_string());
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
        "lineSpacing": 1.15,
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
    for index in 0..if stage == "post" { 0 } else { total_pages } {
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
                let kept = filter_regions(result.regions);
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
        "pages": total_pages,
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
            let x = (region.x - 2.0).max(0.0) as i32;
            let y = (region.y - 2.0).max(0.0) as i32;
            let w = (region.w + 4.0) as u32;
            let h = (region.h + 4.0) as u32;
            if cleaner::inpaint_rect(&mut clean, x, y, w, h, 4, "telea", true).is_some() {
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
            let pages: Vec<(u32, u32, u32)> = stitched
                .page_infos
                .iter()
                .map(|page| (page.y, page.height, page.width))
                .collect();
            let outcome = if format == "jpg-long" {
                exporter::export_chapter_v2(image, items, &dir, &options, 0)
            } else {
                exporter::export_pages(image, items, &dir, &options, &pages)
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
    run_export("translated_long", &clean, &items, "jpg-long", 0);
    report["exports"] = export_report;

    report["elapsedMs"] = json!(started.elapsed().as_millis() as u64);
    std::fs::write(
        out.join("report.json"),
        serde_json::to_string_pretty(&report).unwrap(),
    )
    .ok();
    println!("done in {}ms", started.elapsed().as_millis());
}
