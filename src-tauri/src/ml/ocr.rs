//! OCR driven by the A.1 detector: detect text regions, crop each, and read it
//! with the existing Tesseract region recogniser. This replaces the "bubbles
//! only" heuristic when ML OCR is enabled.

use super::detector::Detector;
use crate::ocr::{recognize_region, OcrPageResult, OcrRegion};
use image::imageops;
use image::RgbImage;
use std::time::Instant;

pub fn recognize_page_ml(
    page: &RgbImage,
    page_index: usize,
    language: &str,
    detector: &Detector,
) -> Result<OcrPageResult, String> {
    let started = Instant::now();
    let detections = detector.detect(page)?;
    let mut regions = Vec::new();
    let mut order = 0usize;
    for detection in detections.iter().filter(|d| d.is_text()) {
        let x = detection.x.floor().max(0.0) as u32;
        let y = detection.y.floor().max(0.0) as u32;
        let right = (detection.x + detection.w).ceil().min(page.width() as f32) as u32;
        let bottom = (detection.y + detection.h).ceil().min(page.height() as f32) as u32;
        let w = right.saturating_sub(x);
        let h = bottom.saturating_sub(y);
        if w < 4 || h < 4 {
            continue;
        }
        let crop = imageops::crop_imm(page, x, y, w, h).to_image();
        let Ok(result) = recognize_region(&crop, language) else {
            continue;
        };
        if result.empty || result.text.trim().is_empty() {
            continue;
        }
        regions.push(OcrRegion {
            id: format!("ocr-{page_index}-{order}"),
            page_index,
            x: x as f32,
            y: y as f32,
            w: w as f32,
            h: h as f32,
            text: result.text,
            confidence: result.confidence,
            language: result.language,
            order,
        });
        order += 1;
    }
    Ok(OcrPageResult {
        page_index,
        empty: regions.is_empty(),
        regions,
        width: page.width(),
        height: page.height(),
        elapsed_ms: started.elapsed().as_millis() as u64,
    })
}
