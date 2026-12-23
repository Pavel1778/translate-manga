//! OCR ground-truth measurement on a synthetic but *known* fixture.
//!
//! Every bubble is drawn by the same renderer the product uses, so the exact
//! text and box are known. The example runs the real OCR path and reports
//! region precision/recall and character/word error rates instead of guessing.
//!
//! ```bash
//! CARGO_TARGET_DIR=/tmp/target cargo run --locked --example ocr_ground_truth
//! ```

use image::{Rgb, RgbImage};
use serde_json::{json, Value};
use std::path::PathBuf;
use zato_pereveli_studio_lib::{ocr, render, util};

const PAGE_WIDTH: u32 = 900;
const PAGE_HEIGHT: u32 = 1400;
const LANGUAGE: &str = "eng";

struct Sample {
    text: &'static str,
    x: u32,
    y: u32,
    w: u32,
    h: u32,
    font_size: f32,
}

fn samples() -> Vec<Sample> {
    vec![
        Sample {
            text: "HELLO FRIEND",
            x: 60,
            y: 80,
            w: 320,
            h: 90,
            font_size: 34.0,
        },
        Sample {
            text: "SEE YOU SOON",
            x: 480,
            y: 90,
            w: 340,
            h: 90,
            font_size: 34.0,
        },
        Sample {
            text: "WHERE ARE YOU GOING",
            x: 70,
            y: 300,
            w: 420,
            h: 110,
            font_size: 28.0,
        },
        Sample {
            text: "I WILL WAIT HERE",
            x: 520,
            y: 320,
            w: 330,
            h: 100,
            font_size: 24.0,
        },
        Sample {
            text: "THANK YOU",
            x: 90,
            y: 560,
            w: 240,
            h: 80,
            font_size: 22.0,
        },
        Sample {
            text: "THE TRAIN LEAVES AT SIX",
            x: 380,
            y: 580,
            w: 460,
            h: 120,
            font_size: 20.0,
        },
        Sample {
            text: "DO NOT FORGET THE LETTER",
            x: 80,
            y: 820,
            w: 470,
            h: 130,
            font_size: 18.0,
        },
        Sample {
            text: "YES I PROMISE",
            x: 600,
            y: 860,
            w: 260,
            h: 90,
            font_size: 18.0,
        },
    ]
}

fn page() -> RgbImage {
    let mut canvas = util::rgba_region(
        &RgbImage::from_pixel(PAGE_WIDTH, PAGE_HEIGHT, Rgb([255, 255, 255])),
        0,
        0,
        PAGE_WIDTH,
        PAGE_HEIGHT,
    );
    let mut fonts = render::FontCache::new();
    let items: Vec<Value> = samples()
        .iter()
        .map(|sample| {
            json!({
                "kind": "text",
                "x": sample.x as f32,
                "y": sample.y as f32,
                "w": sample.w as f32,
                "h": sample.h as f32,
                "text": sample.text,
                "fontFamily": render::BUNDLED_FONT_FAMILY,
                "fontSize": sample.font_size,
                "color": "#000000",
                "lineSpacing": 1.2,
                "align": "center",
                "autoFit": false,
                "visible": true,
                "layer": "text"
            })
        })
        .collect();
    render::render_items(&mut canvas, &items, 0, &mut fonts);
    image::DynamicImage::ImageRgba8(canvas).to_rgb8()
}

fn levenshtein(left: &[char], right: &[char]) -> usize {
    let mut previous: Vec<usize> = (0..=right.len()).collect();
    let mut current = vec![0usize; right.len() + 1];
    for (i, a) in left.iter().enumerate() {
        current[0] = i + 1;
        for (j, b) in right.iter().enumerate() {
            let cost = if a == b { 0 } else { 1 };
            current[j + 1] = (previous[j] + cost)
                .min(previous[j + 1] + 1)
                .min(current[j] + 1);
        }
        std::mem::swap(&mut previous, &mut current);
    }
    previous[right.len()]
}

fn normalize(text: &str) -> Vec<char> {
    text.chars()
        .filter(|ch| !ch.is_whitespace())
        .flat_map(|ch| ch.to_uppercase())
        .collect()
}

fn words(text: &str) -> Vec<String> {
    text.split_whitespace()
        .map(|word| word.to_uppercase())
        .collect()
}

fn iou(a: (f32, f32, f32, f32), b: (f32, f32, f32, f32)) -> f32 {
    let x0 = a.0.max(b.0);
    let y0 = a.1.max(b.1);
    let x1 = (a.0 + a.2).min(b.0 + b.2);
    let y1 = (a.1 + a.3).min(b.1 + b.3);
    if x1 <= x0 || y1 <= y0 {
        return 0.0;
    }
    let intersection = (x1 - x0) * (y1 - y0);
    let union = a.2 * a.3 + b.2 * b.3 - intersection;
    if union <= 0.0 {
        0.0
    } else {
        intersection / union
    }
}

fn main() {
    let page = page();
    let out_dir = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../proba/metrics");
    std::fs::create_dir_all(&out_dir).ok();
    let _ = page.save(out_dir.join("ocr_ground_truth_page.png"));

    let result = match ocr::recognize_page_multi(&page, 0, LANGUAGE) {
        Ok(result) => result,
        Err(error) => {
            eprintln!("OCR недоступен: {error}");
            std::process::exit(2);
        }
    };

    let truth = samples();
    let mut used = vec![false; result.regions.len()];
    let mut matched = 0usize;
    let mut cer_sum = 0f64;
    let mut cer_chars = 0usize;
    let mut wer_sum = 0usize;
    let mut wer_words = 0usize;
    let mut rows = Vec::new();

    for sample in &truth {
        let truth_box = (
            sample.x as f32,
            sample.y as f32,
            sample.w as f32,
            sample.h as f32,
        );
        let mut best: Option<(usize, f32)> = None;
        for (index, region) in result.regions.iter().enumerate() {
            if used[index] {
                continue;
            }
            let score = iou(truth_box, (region.x, region.y, region.w, region.h));
            if score > 0.1 && best.map(|(_, value)| score > value).unwrap_or(true) {
                best = Some((index, score));
            }
        }
        let Some((index, overlap)) = best else {
            rows.push(json!({
                "text": sample.text,
                "matched": false,
                "iou": 0.0,
            }));
            continue;
        };
        used[index] = true;
        matched += 1;
        let recognized = result.regions[index].text.clone();
        let truth_chars = normalize(sample.text);
        let read_chars = normalize(&recognized);
        let distance = levenshtein(&truth_chars, &read_chars);
        cer_sum += distance as f64 / truth_chars.len().max(1) as f64;
        cer_chars += truth_chars.len();
        let truth_words = words(sample.text);
        let read_words = words(&recognized);
        let word_distance = levenshtein(
            &truth_words.join(" ").chars().collect::<Vec<_>>(),
            &read_words.join(" ").chars().collect::<Vec<_>>(),
        );
        let _ = word_distance;
        let hits = truth_words
            .iter()
            .filter(|word| read_words.contains(word))
            .count();
        wer_sum += truth_words.len().saturating_sub(hits);
        wer_words += truth_words.len();
        rows.push(json!({
            "text": sample.text,
            "recognized": recognized,
            "matched": true,
            "iou": overlap,
            "confidence": result.regions[index].confidence,
            "cer": distance as f64 / truth_chars.len().max(1) as f64,
        }));
    }

    let gt = truth.len();
    let predicted = result.regions.len();
    let recall = matched as f64 / gt.max(1) as f64;
    let precision = matched as f64 / predicted.max(1) as f64;
    let cer = cer_sum / matched.max(1) as f64;
    let wer = wer_sum as f64 / wer_words.max(1) as f64;

    // Block-level pass: what the pipeline does when detection already gave a
    // box. It isolates OCR quality from page segmentation.
    let mut block_cer = 0f64;
    let mut block_read = 0usize;
    let mut block_rows = Vec::new();
    for sample in &truth {
        let x = sample.x.min(PAGE_WIDTH - 1);
        let y = sample.y.min(PAGE_HEIGHT - 1);
        let w = sample.w.min(PAGE_WIDTH - x).max(1);
        let h = sample.h.min(PAGE_HEIGHT - y).max(1);
        let crop = image::imageops::crop_imm(&page, x, y, w, h).to_image();
        match ocr::recognize_region(&crop, LANGUAGE) {
            Ok(result) => {
                let truth_chars = normalize(sample.text);
                let read_chars = normalize(&result.text);
                let distance = levenshtein(&truth_chars, &read_chars);
                let cer = distance as f64 / truth_chars.len().max(1) as f64;
                block_cer += cer;
                block_read += 1;
                block_rows.push(json!({
                    "text": sample.text,
                    "recognized": result.text,
                    "confidence": result.confidence,
                    "cer": cer,
                }));
            }
            Err(error) => block_rows.push(json!({"text": sample.text, "error": error})),
        }
    }

    let report = json!({
        "blockLevel": {
            "regions": block_read,
            "cer": if block_read > 0 { block_cer / block_read as f64 } else { 1.0 },
            "rows": block_rows,
        },
        "engine": "tesseract",
        "language": LANGUAGE,
        "page": { "width": PAGE_WIDTH, "height": PAGE_HEIGHT },
        "groundTruthRegions": gt,
        "predictedRegions": predicted,
        "matchedRegions": matched,
        "precision": precision,
        "recall": recall,
        "f1": if precision + recall > 0.0 { 2.0 * precision * recall / (precision + recall) } else { 0.0 },
        "cer": cer,
        "wer": wer,
        "meanConfidence": if predicted > 0 {
            result.regions.iter().map(|region| region.confidence).sum::<f32>() / predicted as f32
        } else { 0.0 },
        "regions": rows,
    });
    let bytes = serde_json::to_vec_pretty(&report).unwrap_or_default();
    std::fs::write(out_dir.join("ocr_ground_truth.json"), &bytes).ok();
    println!("{}", String::from_utf8_lossy(&bytes));
    println!(
        "precision {:.3} recall {:.3} CER {:.3} WER {:.3} ({} из {} регионов)",
        precision, recall, cer, wer, matched, gt
    );
}
