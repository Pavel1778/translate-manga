use image::RgbImage;
use serde::{Deserialize, Serialize};
use std::path::PathBuf;
use std::process::Command;
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::time::Instant;

static TEMP_COUNTER: AtomicUsize = AtomicUsize::new(0);

#[derive(Serialize, Deserialize, Clone, Debug)]
#[serde(rename_all = "camelCase")]
pub struct OcrRegion {
    pub id: String,
    pub page_index: usize,
    pub x: f32,
    pub y: f32,
    pub w: f32,
    pub h: f32,
    pub text: String,
    pub confidence: f32,
    #[serde(default)]
    pub language: String,
    pub order: usize,
}

#[derive(Serialize, Clone, Debug)]
#[serde(rename_all = "camelCase")]
pub struct OcrPageResult {
    pub page_index: usize,
    pub regions: Vec<OcrRegion>,
    pub width: u32,
    pub height: u32,
    pub empty: bool,
    pub elapsed_ms: u64,
}

#[derive(Serialize, Clone, Debug)]
#[serde(rename_all = "camelCase")]
pub struct OcrChapterResult {
    pub pages: Vec<OcrPageResult>,
    pub total_regions: usize,
    pub processed_pages: usize,
    pub empty_pages: usize,
    pub skipped_pages: usize,
    pub low_confidence: usize,
    pub cancelled: bool,
    pub elapsed_ms: u64,
    pub errors: Vec<String>,
}

#[derive(Serialize, Clone, Debug)]
#[serde(rename_all = "camelCase")]
pub struct OcrStatus {
    pub available: bool,
    pub version: Option<String>,
    pub languages: Vec<String>,
    pub error: Option<String>,
}

#[derive(Serialize, Clone, Debug)]
#[serde(rename_all = "camelCase")]
pub struct OcrProgress {
    pub done: usize,
    pub total: usize,
    pub page: usize,
    pub regions: usize,
    pub error: Option<String>,
    pub cancelled: bool,
}

fn candidate_paths() -> Vec<PathBuf> {
    let mut paths = Vec::new();
    if let Ok(value) = std::env::var("TESSERACT_PATH") {
        if !value.trim().is_empty() {
            paths.push(PathBuf::from(value));
        }
    }
    paths.push(PathBuf::from("tesseract"));
    paths.push(PathBuf::from("/usr/bin/tesseract"));
    paths.push(PathBuf::from("/usr/local/bin/tesseract"));
    paths.push(PathBuf::from(
        r"C:\Program Files\Tesseract-OCR\tesseract.exe",
    ));
    paths.push(PathBuf::from(
        r"C:\Program Files (x86)\Tesseract-OCR\tesseract.exe",
    ));
    paths
}

fn tesseract_binary() -> Option<PathBuf> {
    for path in candidate_paths() {
        let mut command = Command::new(&path);
        command.arg("--version");
        if let Ok(output) = command.output() {
            if output.status.success() {
                return Some(path);
            }
        }
    }
    None
}

pub fn status() -> OcrStatus {
    let Some(binary) = tesseract_binary() else {
        return OcrStatus {
            available: false,
            version: None,
            languages: Vec::new(),
            error: Some(
                "Не найден исполняемый файл tesseract. Установите Tesseract OCR и языковые пакеты."
                    .to_string(),
            ),
        };
    };

    let version = Command::new(&binary)
        .arg("--version")
        .output()
        .ok()
        .and_then(|output| {
            let text = String::from_utf8_lossy(&output.stdout).to_string();
            text.lines()
                .next()
                .map(|line| line.trim().to_string())
                .filter(|line| !line.is_empty())
        });

    let languages = Command::new(&binary)
        .arg("--list-langs")
        .output()
        .ok()
        .map(|output| {
            let text = String::from_utf8_lossy(&output.stdout);
            text.lines()
                .map(str::trim)
                .filter(|line| {
                    !line.is_empty()
                        && !line.starts_with("List of available")
                        && !line.contains(':')
                })
                .map(str::to_string)
                .collect::<Vec<_>>()
        })
        .unwrap_or_default();

    OcrStatus {
        available: true,
        version,
        languages,
        error: None,
    }
}

fn parse_number(value: &str) -> Option<f32> {
    value.trim().parse::<f32>().ok()
}

pub fn parse_tsv(tsv: &str, page_index: usize, language: &str) -> Vec<OcrRegion> {
    struct Word {
        block: i32,
        par: i32,
        line: i32,
        order: i32,
        left: f32,
        top: f32,
        width: f32,
        height: f32,
        confidence: f32,
        text: String,
    }

    let mut words: Vec<Word> = Vec::new();
    for line in tsv.lines().skip(1) {
        let columns: Vec<&str> = line.split('\t').collect();
        if columns.len() < 12 {
            continue;
        }
        let text = columns[11].trim();
        if text.is_empty() {
            continue;
        }
        let confidence = parse_number(columns[10]).unwrap_or(-1.0);
        if confidence < 0.0 {
            continue;
        }
        let (Ok(block), Ok(par), Ok(line_num), Ok(word_num)) = (
            columns[2].parse::<i32>(),
            columns[3].parse::<i32>(),
            columns[4].parse::<i32>(),
            columns[5].parse::<i32>(),
        ) else {
            continue;
        };
        let (Some(left), Some(top), Some(width), Some(height)) = (
            parse_number(columns[6]),
            parse_number(columns[7]),
            parse_number(columns[8]),
            parse_number(columns[9]),
        ) else {
            continue;
        };
        words.push(Word {
            block,
            par,
            line: line_num,
            order: word_num,
            left,
            top,
            width,
            height,
            confidence,
            text: text.to_string(),
        });
    }

    let mut blocks: std::collections::BTreeMap<(i32, i32), Vec<Word>> =
        std::collections::BTreeMap::new();
    for word in words {
        blocks.entry((word.block, word.par)).or_default().push(word);
    }

    let mut regions: Vec<OcrRegion> = Vec::new();
    for ((block, par), mut words) in blocks {
        words.sort_by_key(|word| (word.line, word.order));
        let mut lines: Vec<(i32, Vec<&Word>)> = Vec::new();
        for word in &words {
            match lines.last_mut() {
                Some((line, list)) if *line == word.line => list.push(word),
                _ => lines.push((word.line, vec![word])),
            }
        }
        let text = lines
            .iter()
            .map(|(_, list)| {
                list.iter()
                    .map(|word| word.text.as_str())
                    .collect::<Vec<_>>()
                    .join(" ")
            })
            .collect::<Vec<_>>()
            .join("\n");
        if text.trim().is_empty() {
            continue;
        }
        let left = words.iter().map(|word| word.left).fold(f32::MAX, f32::min);
        let top = words.iter().map(|word| word.top).fold(f32::MAX, f32::min);
        let right = words
            .iter()
            .map(|word| word.left + word.width)
            .fold(f32::MIN, f32::max);
        let bottom = words
            .iter()
            .map(|word| word.top + word.height)
            .fold(f32::MIN, f32::max);
        if right - left < 2.0 || bottom - top < 2.0 {
            continue;
        }
        let confidence =
            words.iter().map(|word| word.confidence).sum::<f32>() / words.len().max(1) as f32;
        regions.push(OcrRegion {
            id: format!("ocr-{page_index}-{block}-{par}"),
            page_index,
            x: left,
            y: top,
            w: right - left,
            h: bottom - top,
            text,
            confidence,
            language: language.to_string(),
            order: regions.len(),
        });
    }

    regions.sort_by(|left, right| {
        (left.y as i32, left.x as i32).cmp(&(right.y as i32, right.x as i32))
    });
    for (index, region) in regions.iter_mut().enumerate() {
        region.order = index;
    }
    regions
}

fn write_temp_png(image: &RgbImage) -> Result<PathBuf, String> {
    let counter = TEMP_COUNTER.fetch_add(1, Ordering::Relaxed);
    let path = std::env::temp_dir().join(format!("zps-ocr-{}-{}.png", std::process::id(), counter));
    image
        .save(&path)
        .map_err(|error| format!("Не удалось сохранить временное изображение: {error}"))?;
    Ok(path)
}

fn recognize_psm(image: &RgbImage, language: &str, psm: &str) -> Result<String, String> {
    let binary = tesseract_binary()
        .ok_or_else(|| "Tesseract не найден. Установите tesseract-ocr.".to_string())?;
    let path = write_temp_png(image)?;
    let output = Command::new(binary)
        .arg(&path)
        .arg("stdout")
        .arg("-l")
        .arg(language)
        .arg("--psm")
        .arg(psm)
        .arg("tsv")
        .output()
        .map_err(|error| format!("Не удалось запустить Tesseract: {error}"));
    let _ = std::fs::remove_file(&path);
    let output = output?;
    if !output.status.success() {
        let stderr = String::from_utf8_lossy(&output.stderr);
        return Err(format!("Tesseract завершился с ошибкой: {}", stderr.trim()));
    }
    Ok(String::from_utf8_lossy(&output.stdout).to_string())
}

fn recognize(image: &RgbImage, language: &str) -> Result<String, String> {
    recognize_psm(image, language, "11")
}

fn region_score(region: &OcrRegion) -> f32 {
    let cjk = region
        .text
        .chars()
        .filter(|ch| matches!(*ch as u32, 0x4E00..=0x9FFF | 0x3400..=0x4DBF | 0x3040..=0x30FF))
        .count() as f32;
    cjk * 10.0 + region.confidence * 0.5
}

fn overlap(a: &OcrRegion, b: &OcrRegion) -> f32 {
    let left = a.x.max(b.x);
    let top = a.y.max(b.y);
    let right = (a.x + a.w).min(b.x + b.w);
    let bottom = (a.y + a.h).min(b.y + b.h);
    if right <= left || bottom <= top {
        return 0.0;
    }
    let intersection = (right - left) * (bottom - top);
    intersection / (a.w * a.h).min(b.w * b.h).max(1.0)
}

/// Merges regions from several page-segmentation passes. Each pass sees a
/// different layout (sparse bubbles vs. full lines), so the union recovers
/// bubbles that a single PSM misses; overlapping duplicates keep the richer text.
pub fn merge_regions(mut regions: Vec<OcrRegion>, page_index: usize) -> Vec<OcrRegion> {
    regions.sort_by(|left, right| {
        region_score(right)
            .partial_cmp(&region_score(left))
            .unwrap_or(std::cmp::Ordering::Equal)
    });
    let mut kept: Vec<OcrRegion> = Vec::new();
    for region in regions {
        if kept.iter().any(|other| overlap(other, &region) > 0.45) {
            continue;
        }
        kept.push(region);
    }
    kept.sort_by(|left, right| {
        (left.y as i32, left.x as i32).cmp(&(right.y as i32, right.x as i32))
    });
    for (index, region) in kept.iter_mut().enumerate() {
        region.id = format!("ocr-{page_index}-{index}");
        region.order = index;
        region.page_index = page_index;
    }
    kept
}

/// Counts CJK glyphs so a pass that only produced artwork noise can be detected.
fn cjk_count(regions: &[OcrRegion]) -> usize {
    regions
        .iter()
        .map(|region| {
            region
                .text
                .chars()
                .filter(
                    |ch| matches!(*ch as u32, 0x4E00..=0x9FFF | 0x3400..=0x4DBF | 0x3040..=0x30FF),
                )
                .count()
        })
        .sum()
}

/// Runs the sparse pass first and only falls back to the block/single-column
/// passes when the sparse pass found no CJK text on the page. Keeping the
/// sparse boxes when they are valid avoids merging several bubbles into one
/// oversized region, which would ruin typesetting.
pub fn recognize_page_multi(
    page: &RgbImage,
    page_index: usize,
    language: &str,
) -> Result<OcrPageResult, String> {
    let started = Instant::now();
    let mut best: Option<Vec<OcrRegion>> = None;
    let mut last_error: Option<String> = None;
    for psm in ["11", "6", "4"] {
        match recognize_psm(page, language, psm) {
            Ok(tsv) => {
                let regions = parse_tsv(&tsv, page_index, language);
                let has_text = cjk_count(&regions) >= 2;
                if best.is_none() || has_text {
                    best = Some(regions);
                }
                if has_text {
                    break;
                }
            }
            Err(error) => last_error = Some(error),
        }
    }
    let Some(regions) = best else {
        return Err(last_error.unwrap_or_else(|| "Tesseract не вернул данных".to_string()));
    };
    let regions = merge_regions(regions, page_index);
    Ok(OcrPageResult {
        page_index,
        empty: regions.is_empty(),
        regions,
        width: page.width(),
        height: page.height(),
        elapsed_ms: started.elapsed().as_millis() as u64,
    })
}

pub fn recognize_page(
    page: &RgbImage,
    page_index: usize,
    language: &str,
) -> Result<OcrPageResult, String> {
    let started = Instant::now();
    let tsv = recognize(page, language)?;
    let regions = parse_tsv(&tsv, page_index, language);
    Ok(OcrPageResult {
        page_index,
        empty: regions.is_empty(),
        regions,
        width: page.width(),
        height: page.height(),
        elapsed_ms: started.elapsed().as_millis() as u64,
    })
}

/// A single recognised line inside a selected region, relative to the region
/// origin (0..1 fractions of the region box) so the UI can draw a grid.
#[derive(Serialize, Clone, Debug)]
#[serde(rename_all = "camelCase")]
pub struct OcrLine {
    pub x: f32,
    pub y: f32,
    pub w: f32,
    pub h: f32,
    pub text: String,
    pub confidence: f32,
}

#[derive(Serialize, Clone, Debug)]
#[serde(rename_all = "camelCase")]
pub struct OcrRegionResult {
    pub text: String,
    pub lines: Vec<OcrLine>,
    pub confidence: f32,
    pub width: u32,
    pub height: u32,
    pub language: String,
    pub empty: bool,
    pub elapsed_ms: u64,
}

/// Recognise text inside a page-local rectangle only. The caller passes the
/// already-cropped region image so the backend never re-reads the whole strip.
/// Tries several page-segmentation modes and keeps the pass that produced the
/// most text, which handles both single bubbles (sparse) and dense lines.
pub fn recognize_region(region: &RgbImage, language: &str) -> Result<OcrRegionResult, String> {
    let started = Instant::now();
    let width = region.width().max(1);
    let height = region.height().max(1);
    let mut best: Option<(Vec<OcrRegion>, String)> = None;
    let mut last_error: Option<String> = None;
    for psm in ["6", "11", "4"] {
        match recognize_psm(region, language, psm) {
            Ok(tsv) => {
                let regions = parse_tsv(&tsv, 0, language);
                let score = regions
                    .iter()
                    .map(|entry| entry.text.trim().chars().count())
                    .sum::<usize>();
                let best_score = best
                    .as_ref()
                    .map(|(entries, _)| {
                        entries
                            .iter()
                            .map(|entry| entry.text.trim().chars().count())
                            .sum::<usize>()
                    })
                    .unwrap_or(0);
                if best.is_none() || score > best_score {
                    best = Some((regions, psm.to_string()));
                }
                if score > 0 && psm == "6" {
                    // Dense single-block read already found text; stop early.
                    break;
                }
            }
            Err(error) => last_error = Some(error),
        }
    }
    let Some((regions, _)) = best else {
        return Err(last_error.unwrap_or_else(|| "Tesseract не вернул данных".to_string()));
    };
    let merged = merge_regions(regions, 0);
    let mut lines = Vec::new();
    let mut parts = Vec::new();
    let mut weight = 0.0f32;
    let mut confidence = 0.0f32;
    for entry in &merged {
        let text = entry.text.trim();
        if text.is_empty() {
            continue;
        }
        lines.push(OcrLine {
            x: (entry.x / width as f32).clamp(0.0, 1.0),
            y: (entry.y / height as f32).clamp(0.0, 1.0),
            w: (entry.w / width as f32).clamp(0.0, 1.0),
            h: (entry.h / height as f32).clamp(0.0, 1.0),
            text: text.to_string(),
            confidence: entry.confidence,
        });
        parts.push(text.to_string());
        let chars = text.chars().count() as f32;
        weight += chars;
        confidence += entry.confidence * chars;
    }
    // Order lines top-to-bottom, then left-to-right, for a natural reading order.
    lines.sort_by(|a, b| {
        (a.y * 1000.0)
            .round()
            .partial_cmp(&(b.y * 1000.0).round())
            .unwrap_or(std::cmp::Ordering::Equal)
            .then(a.x.partial_cmp(&b.x).unwrap_or(std::cmp::Ordering::Equal))
    });
    let text = parts.join("\n");
    let confidence = if weight > 0.0 {
        confidence / weight
    } else {
        0.0
    };
    Ok(OcrRegionResult {
        empty: text.trim().is_empty(),
        text,
        lines,
        confidence,
        width,
        height,
        language: language.to_string(),
        elapsed_ms: started.elapsed().as_millis() as u64,
    })
}

pub fn chapter_targets(total: usize, skip: &[usize]) -> Vec<usize> {
    let skip: std::collections::HashSet<usize> = skip
        .iter()
        .copied()
        .filter(|index| *index < total)
        .collect();
    (0..total).filter(|index| !skip.contains(index)).collect()
}

pub fn is_cancelled(flag: &AtomicBool) -> bool {
    flag.load(Ordering::Relaxed)
}
