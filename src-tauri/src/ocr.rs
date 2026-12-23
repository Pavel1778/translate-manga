use image::imageops::FilterType;
use image::{Rgb, RgbImage};
use rayon::prelude::*;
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

/// CJK ideographs, kana and Hangul are written without spaces between words.
pub(crate) fn is_cjk(ch: char) -> bool {
    matches!(
        ch as u32,
        0x3400..=0x4DBF
            | 0x4E00..=0x9FFF
            | 0x3040..=0x30FF
            | 0xAC00..=0xD7AF
            | 0xF900..=0xFAFF
    )
}

fn is_cjk_punctuation(ch: char) -> bool {
    matches!(ch as u32, 0x3000..=0x303F | 0xFF00..=0xFF65)
}

fn is_cjk_like(ch: char) -> bool {
    is_cjk(ch) || is_cjk_punctuation(ch)
}

/// Strokes Tesseract reports as "text" on artwork: box drawing, math symbols,
/// slashes and a few ASCII punctuation marks. A real dialogue line is built
/// from CJK glyphs, so these can be dropped from a mixed block.
fn is_symbol_noise(ch: char) -> bool {
    ch.is_whitespace()
        || matches!(
            ch,
            '|' | '/' | '\\' | '+' | '-' | '=' | '<' | '>' | '~' | '_' | '^' | '`'
        )
        || matches!(
            ch as u32,
            0x2500..=0x257F | 0x25A0..=0x25FF | 0x2600..=0x26FF | 0x2190..=0x21FF
        )
}

fn needs_space(previous: char, next: char) -> bool {
    !(is_cjk_like(previous) && is_cjk_like(next))
}

/// Join the words Tesseract reported on one line. Latin words keep spaces;
/// CJK characters are concatenated, because Tesseract emits one "word" per
/// glyph and `"你 好 世 界"` would leak spaces into the translation.
fn join_line_words(words: &[&str]) -> String {
    let mut line = String::new();
    for word in words {
        let word = word.trim();
        if word.is_empty() {
            continue;
        }
        if let (Some(previous), Some(next)) = (line.chars().last(), word.chars().next()) {
            if needs_space(previous, next) {
                line.push(' ');
            }
        }
        line.push_str(word);
    }
    line
}

#[derive(Clone)]
struct PreparedImage {
    name: &'static str,
    image: RgbImage,
    /// Tesseract coordinates are divided by this factor to return to the
    /// original region space.
    scale: f32,
}

fn luma(pixel: &Rgb<u8>) -> u8 {
    ((pixel[0] as f32 * 0.299 + pixel[1] as f32 * 0.587 + pixel[2] as f32 * 0.114) + 0.5) as u8
}

fn image_stats(image: &RgbImage) -> (f32, f32) {
    let mut sum = 0.0f64;
    let mut sum2 = 0.0f64;
    let count = (image.width() as u64 * image.height() as u64).max(1);
    for pixel in image.pixels() {
        let value = luma(pixel) as f64;
        sum += value;
        sum2 += value * value;
    }
    let mean = sum / count as f64;
    let variance = (sum2 / count as f64 - mean * mean).max(0.0);
    (mean as f32, variance.sqrt() as f32)
}

fn to_gray(image: &RgbImage) -> RgbImage {
    let mut out = RgbImage::new(image.width(), image.height());
    let source = image.as_raw();
    let target = out.as_mut();
    for (chunk, pixel) in source
        .as_chunks::<3>()
        .0
        .iter()
        .zip(target.as_chunks_mut::<3>().0)
    {
        let value =
            (0.299 * chunk[0] as f32 + 0.587 * chunk[1] as f32 + 0.114 * chunk[2] as f32) as u8;
        *pixel = [value, value, value];
    }
    out
}

fn contrast_stretch(gray: &RgbImage) -> RgbImage {
    let mut histogram = [0u64; 256];
    for pixel in gray.pixels() {
        histogram[pixel[0] as usize] += 1;
    }
    let total = (gray.width() as u64 * gray.height() as u64).max(1);
    let low_target = (total / 50).max(1); // 2 %
    let high_target = (total * 49 / 50).max(low_target + 1); // 98 %
    let mut cumulative = 0u64;
    let mut low = 0u8;
    for (value, count) in histogram.iter().enumerate() {
        cumulative += count;
        if cumulative >= low_target {
            low = value as u8;
            break;
        }
    }
    cumulative = 0;
    let mut high = 255u8;
    for (value, count) in histogram.iter().enumerate() {
        cumulative += count;
        if cumulative >= high_target {
            high = value as u8;
            break;
        }
    }
    if high <= low {
        low = 0;
        high = 255;
    }
    let span = (high as f32 - low as f32).max(1.0);
    let mut out = RgbImage::new(gray.width(), gray.height());
    let target = out.as_mut();
    for (value, pixel) in gray
        .as_raw()
        .iter()
        .step_by(3)
        .zip(target.as_chunks_mut::<3>().0)
    {
        let stretched = ((value.saturating_sub(low) as f32) * 255.0 / span).clamp(0.0, 255.0) as u8;
        *pixel = [stretched, stretched, stretched];
    }
    out
}

fn otsu_threshold(gray: &RgbImage) -> u8 {
    let mut histogram = [0u64; 256];
    for pixel in gray.pixels() {
        histogram[pixel[0] as usize] += 1;
    }
    let total = (gray.width() as u64 * gray.height() as u64).max(1) as f64;
    let mut sum = 0.0f64;
    for (value, count) in histogram.iter().enumerate() {
        sum += value as f64 * *count as f64;
    }
    let mut sum_background = 0.0f64;
    let mut weight_background = 0u64;
    let mut best_variance = 0.0f64;
    let mut threshold = 127u8;
    for (value, count) in histogram.iter().enumerate() {
        weight_background += count;
        if weight_background == 0 {
            continue;
        }
        let weight_foreground = total as u64 - weight_background;
        if weight_foreground == 0 {
            break;
        }
        sum_background += value as f64 * *count as f64;
        let mean_background = sum_background / weight_background as f64;
        let mean_foreground = (sum - sum_background) / weight_foreground as f64;
        let variance = weight_background as f64
            * weight_foreground as f64
            * (mean_background - mean_foreground).powi(2);
        if variance > best_variance {
            best_variance = variance;
            threshold = value as u8;
        }
    }
    threshold
}

fn binarize(gray: &RgbImage, threshold: u8) -> RgbImage {
    let mut out = RgbImage::new(gray.width(), gray.height());
    let target = out.as_mut();
    for (value, pixel) in gray
        .as_raw()
        .iter()
        .step_by(3)
        .zip(target.as_chunks_mut::<3>().0)
    {
        let value = if *value <= threshold { 0 } else { 255 };
        *pixel = [value, value, value];
    }
    out
}

fn invert(image: &RgbImage) -> RgbImage {
    let mut out = RgbImage::new(image.width(), image.height());
    for (source, target) in image
        .as_raw()
        .as_chunks::<3>()
        .0
        .iter()
        .zip(out.as_mut().as_chunks_mut::<3>().0)
    {
        *target = [255 - source[0], 255 - source[1], 255 - source[2]];
    }
    out
}

/// Build a small, adaptive set of preprocessing variants. Tesseract is very
/// sensitive to contrast and character height, so a clean bubble keeps its
/// original pixels while a dark, low-contrast or tiny region also gets a
/// binarized/inverted/upscaled candidate. The pass with the best
/// confidence-weighted text wins; no variant is trusted blindly.
fn prepare_variants(image: &RgbImage, allow_upscale: bool) -> Vec<PreparedImage> {
    let (mean, deviation) = image_stats(image);
    let mut variants = vec![PreparedImage {
        name: "original",
        image: image.clone(),
        scale: 1.0,
    }];
    // One grayscale conversion feeds contrast, Otsu, binarize and invert.
    let gray = to_gray(image);
    if mean < 120.0 || deviation < 70.0 {
        variants.push(PreparedImage {
            name: "contrast",
            image: contrast_stretch(&gray),
            scale: 1.0,
        });
    }
    let threshold = otsu_threshold(&gray);
    let binary = binarize(&gray, threshold);
    let inverted_binary = (mean < 110.0).then(|| invert(&binary));
    variants.push(PreparedImage {
        name: "binary",
        image: binary,
        scale: 1.0,
    });
    if allow_upscale && (image.width() < 520 || image.height() < 160) {
        let scale = 2.0;
        let upscaled = image::imageops::resize(
            image,
            (image.width() as f32 * scale) as u32,
            (image.height() as f32 * scale) as u32,
            FilterType::Lanczos3,
        );
        variants.push(PreparedImage {
            name: "upscaled",
            image: upscaled,
            scale,
        });
    }
    if mean < 110.0 {
        variants.push(PreparedImage {
            name: "inverted",
            image: invert(&gray),
            scale: 1.0,
        });
        if let Some(inverted_binary) = inverted_binary {
            variants.push(PreparedImage {
                name: "inverted-binary",
                image: inverted_binary,
                scale: 1.0,
            });
        }
    }
    variants.truncate(5);
    variants
}

fn scale_regions(regions: &mut [OcrRegion], scale: f32) {
    if (scale - 1.0).abs() < f32::EPSILON {
        return;
    }
    for region in regions {
        region.x /= scale;
        region.y /= scale;
        region.w /= scale;
        region.h /= scale;
    }
}

/// Drop zero-confidence single-glyph tokens such as the leading `7` in
/// `7\n抬头`. A real one-character caption is kept when it is the only text;
/// the token is removed only when another confident CJK token exists.
fn drop_low_confidence_noise(regions: Vec<OcrRegion>) -> Vec<OcrRegion> {
    if regions.len() < 2 {
        return regions;
    }
    let has_cjk_text = regions
        .iter()
        .any(|region| region.confidence > 0.0 && cjk_count(std::slice::from_ref(region)) > 0);
    if !has_cjk_text {
        return regions;
    }
    regions
        .into_iter()
        .filter(|region| {
            let glyphs: Vec<char> = region
                .text
                .chars()
                .filter(|ch| !ch.is_whitespace())
                .collect();
            !(glyphs.len() == 1 && !is_cjk(glyphs[0]) && region.confidence < 5.0)
        })
        .collect()
}

fn average_confidence(regions: &[OcrRegion]) -> f32 {
    if regions.is_empty() {
        return 0.0;
    }
    regions.iter().map(|region| region.confidence).sum::<f32>() / regions.len() as f32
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
        // A zero-confidence single glyph (often a stray stroke/digit) must not
        // prefix a real CJK line: `7` + `抬头`. Per-word confidence is available
        // here; it is lost once words are joined into region text.
        let has_cjk_text = words
            .iter()
            .any(|word| word.confidence > 0.0 && word.text.chars().any(is_cjk));
        if has_cjk_text {
            words.retain(|word| {
                let glyphs: Vec<char> =
                    word.text.chars().filter(|ch| !ch.is_whitespace()).collect();
                if glyphs.len() == 1 && !is_cjk(glyphs[0]) && word.confidence < 5.0 {
                    return false;
                }
                // Artwork edges leak into a dialogue block as `|`, `+`, `-`,
                // `~`, `1 1` or a lone Latin letter. Once the block has real
                // CJK text those tokens only widen the box and poison the
                // translation, so drop the obvious ones.
                if glyphs.iter().all(|ch| is_symbol_noise(*ch)) && word.confidence < 80.0 {
                    return false;
                }
                if glyphs.iter().all(|ch| ch.is_ascii_alphanumeric())
                    && glyphs.len() <= 2
                    && word.confidence < 45.0
                {
                    return false;
                }
                true
            });
        }
        if words.is_empty() {
            continue;
        }
        words.sort_by_key(|word| (word.line, word.order));
        let mut lines: Vec<(i32, Vec<&Word>)> = Vec::new();
        for word in &words {
            match lines.last_mut() {
                Some((line, list)) if *line == word.line => list.push(word),
                _ => lines.push((word.line, vec![word])),
            }
        }

        // A sparse pass can put two separate bubbles (for example a cut-off
        // bubble at the top of the page and a full one below it) into one
        // block. Split the block when the gap between lines is much larger
        // than the usual line pitch, otherwise the translation is centred
        // between the bubbles and lands on the artwork.
        let line_boxes: Vec<(f32, f32, f32, f32)> = lines
            .iter()
            .map(|(_, list)| {
                let top = list.iter().map(|word| word.top).fold(f32::MAX, f32::min);
                let bottom = list
                    .iter()
                    .map(|word| word.top + word.height)
                    .fold(f32::MIN, f32::max);
                let left = list.iter().map(|word| word.left).fold(f32::MAX, f32::min);
                let right = list
                    .iter()
                    .map(|word| word.left + word.width)
                    .fold(f32::MIN, f32::max);
                (top, bottom, left, right)
            })
            .collect();
        let mut heights: Vec<f32> = line_boxes
            .iter()
            .map(|(top, bottom, _, _)| (bottom - top).max(1.0))
            .collect();
        heights.sort_by(|a, b| a.partial_cmp(b).unwrap_or(std::cmp::Ordering::Equal));
        let median_height = heights.get(heights.len() / 2).copied().unwrap_or(20.0);
        let split_gap = (median_height * 1.4).max(24.0);
        let mut clusters: Vec<Vec<usize>> = Vec::new();
        for (index, (top, _, _, _)) in line_boxes.iter().enumerate() {
            let start_new = match clusters.last() {
                Some(cluster) => {
                    let previous = *cluster.last().unwrap();
                    let previous_bottom = line_boxes[previous].1;
                    top - previous_bottom > split_gap
                }
                None => true,
            };
            if start_new {
                clusters.push(vec![index]);
            } else {
                clusters.last_mut().unwrap().push(index);
            }
        }

        for (cluster_index, cluster) in clusters.iter().enumerate() {
            let cluster_words: Vec<&Word> = cluster
                .iter()
                .flat_map(|line| lines[*line].1.iter().copied())
                .collect();
            if cluster_words.is_empty() {
                continue;
            }
            let text = cluster
                .iter()
                .map(|line| {
                    let words: Vec<&str> = lines[*line]
                        .1
                        .iter()
                        .map(|word| word.text.as_str())
                        .collect();
                    join_line_words(&words)
                })
                .collect::<Vec<_>>()
                .join("\n");
            if text.trim().is_empty() {
                continue;
            }
            let left = cluster_words
                .iter()
                .map(|word| word.left)
                .fold(f32::MAX, f32::min);
            let top = cluster_words
                .iter()
                .map(|word| word.top)
                .fold(f32::MAX, f32::min);
            let right = cluster_words
                .iter()
                .map(|word| word.left + word.width)
                .fold(f32::MIN, f32::max);
            let bottom = cluster_words
                .iter()
                .map(|word| word.top + word.height)
                .fold(f32::MIN, f32::max);
            if right - left < 2.0 || bottom - top < 2.0 {
                continue;
            }
            let confidence = cluster_words
                .iter()
                .map(|word| word.confidence)
                .sum::<f32>()
                / cluster_words.len().max(1) as f32;
            regions.push(OcrRegion {
                id: format!("ocr-{page_index}-{block}-{par}-{cluster_index}"),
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

/// Runs one Tesseract segmentation mode and returns parsed regions. The
/// pipeline uses it to union several passes (sparse/block) instead of keeping
/// only the single best page read: a block pass often sees a cut-off bubble
/// that the sparse pass drops.
pub fn recognize_raw(
    image: &RgbImage,
    language: &str,
    psm: &str,
) -> Result<Vec<OcrRegion>, String> {
    let tsv = recognize_psm(image, language, psm)?;
    Ok(parse_tsv(&tsv, 0, language))
}

fn recognize_psm(image: &RgbImage, language: &str, psm: &str) -> Result<String, String> {
    let binary = tesseract_binary()
        .ok_or_else(|| "Tesseract не найден. Установите tesseract-ocr.".to_string())?;
    let path = write_temp_png(image)?;
    // Tesseract's OpenMP workers spin-wait. Pages are already recognised in
    // parallel, so per-process threads only oversubscribe the CPU: four
    // concurrent default builds ran ~20x slower than four single-threaded ones.
    // `env` applies to this child process only; the app's own environment and
    // rayon pool are untouched.
    let output = Command::new(binary)
        .env("OMP_THREAD_LIMIT", "1")
        .env("OMP_NUM_THREADS", "1")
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

/// Vertical Tesseract models for languages that have them. Manga dialogue in
/// CJK is often written top-to-bottom, and the horizontal models miss most of
/// it; the `_vert` models plus PSM 5 read it correctly.
fn vertical_variant(language: &str) -> Option<&'static str> {
    match language.split('+').next().unwrap_or(language) {
        "jpn" => Some("jpn_vert"),
        "chi_sim" => Some("chi_sim_vert"),
        "chi_tra" => Some("chi_tra_vert"),
        "kor" => Some("kor_vert"),
        _ => None,
    }
}

fn is_vertical_language(language: &str) -> bool {
    language.split('+').any(|part| part.ends_with("_vert"))
}

fn installed_languages() -> &'static [String] {
    static LANGS: std::sync::OnceLock<Vec<String>> = std::sync::OnceLock::new();
    LANGS.get_or_init(|| status().languages).as_slice()
}

/// `chi_auto` is a UI pseudo-language: run Simplified and Traditional Chinese
/// and keep the better read. Neither model alone is correct for both scripts:
/// chi_sim reads `漫畫` as unrelated glyphs (畫→书/另), while chi_tra rewrites
/// simplified text in traditional characters (有没有→有沒有). Missing models
/// are dropped so a plain Tesseract install keeps working.
fn language_candidates(language: &str) -> Vec<String> {
    let Some(suffix) = language.strip_prefix("chi_auto") else {
        return vec![language.to_string()];
    };
    let installed = installed_languages();
    let candidates: Vec<String> = ["chi_sim", "chi_tra"]
        .into_iter()
        .map(|base| format!("{base}{suffix}"))
        .filter(|candidate| {
            installed.is_empty()
                || installed
                    .iter()
                    .any(|language| language == candidate.split('+').next().unwrap_or(""))
        })
        .collect();
    if candidates.is_empty() {
        vec![format!("chi_sim{suffix}")]
    } else {
        candidates
    }
}

/// Glyph count weighted by confidence and text quality. Punctuation and
/// segmentation artifacts must not make a longer, wrong read beat a shorter one:
/// `格 | 头 ，` used to outrank the correct vertical `抬头` only because it had
/// four non-whitespace characters. Only alphanumeric/CJK glyphs count, scaled by
/// the share of real glyphs in the read.
fn weighted_score(regions: &[OcrRegion]) -> f32 {
    regions
        .iter()
        .map(|region| {
            let mut glyphs = 0.0f32;
            let mut total = 0.0f32;
            for ch in region.text.chars().filter(|ch| !ch.is_whitespace()) {
                total += 1.0;
                if ch.is_alphanumeric() {
                    glyphs += 1.0;
                }
            }
            if total == 0.0 {
                return 0.0;
            }
            let quality = glyphs / total;
            // The additive floor keeps a correct but low-confidence glyph (a
            // single character can score 0) from losing to a shorter pass,
            // while confidence still dominates for longer noisy output.
            glyphs * (region.confidence.max(0.0) / 100.0 + 0.2) * quality
        })
        .sum()
}

/// Score a single OCR attempt. A tall region is more likely to be vertical
/// text, so a vertical read gets a small prior: without it, a three-glyph
/// horizontal partial read can beat a complete four-glyph vertical read just
/// because one vertical glyph has confidence 0.
fn attempt_score(regions: &[OcrRegion], vertical: bool, tall: bool) -> f32 {
    let base = weighted_score(regions);
    if vertical && tall {
        base * 1.1
    } else {
        base
    }
}

/// Fraction of real text units in a region: CJK glyphs count individually,
/// Latin/digit words count only when they are at least two characters long.
/// Artwork noise is dominated by isolated letters and symbols, so it scores
/// below real dialogue and captions.
fn text_quality_ratio(text: &str) -> f32 {
    let mut cjk = 0usize;
    let mut latin_words = 0usize;
    let mut good_latin_words = 0usize;
    for token in text.split_whitespace() {
        let mut latin_len = 0usize;
        for ch in token.chars() {
            if is_cjk(ch) {
                cjk += 1;
            } else if ch.is_alphanumeric() {
                latin_len += 1;
            }
        }
        if latin_len > 0 {
            latin_words += 1;
            if latin_len >= 2 {
                good_latin_words += 1;
            }
        }
    }
    // Every CJK glyph is a real text unit; a Latin token only counts when it
    // is a word, not an isolated artwork letter. Counting CJK tokens instead
    // of glyphs made a correct "中国文字" read score 0.25 and get filtered.
    let total = cjk + latin_words;
    if total == 0 {
        0.0
    } else {
        (cjk + good_latin_words) as f32 / total as f32
    }
}

/// Drop regions that are mostly artwork symbols with low confidence. This is
/// only applied to whole-page OCR; a user-selected region is always returned so
/// the user can see what Tesseract actually read.
fn filter_page_noise(mut regions: Vec<OcrRegion>, page_index: usize) -> Vec<OcrRegion> {
    regions.retain(|region| {
        let total = region.text.chars().filter(|ch| !ch.is_whitespace()).count();
        if total == 0 {
            return false;
        }
        let cjk = cjk_count(std::slice::from_ref(region));
        let quality = text_quality_ratio(&region.text);
        // A one-word reply (`嗯。`, `好。`) is real dialogue even when Tesseract
        // is only moderately sure. It is short, so the generic confidence gate
        // used to throw it away and leave the bubble untranslated.
        if cjk >= 1 && quality >= 0.9 && region.confidence >= 25.0 {
            return true;
        }
        if region.confidence < 45.0 {
            return false;
        }
        if region.confidence < 60.0 && quality < 0.70 {
            return false;
        }
        // One or two glyphs spread over a large box is artwork, not a caption:
        // a real glyph is roughly a square of its own height.
        if cjk <= 2 && region.w * region.h > 14_000.0 && region.confidence < 85.0 {
            return false;
        }
        true
    });
    for (index, region) in regions.iter_mut().enumerate() {
        // Region ids are used as translation keys across the whole chapter, so
        // they must include the page; a per-page index alone collides between
        // pages and mixes up translations/items.
        region.id = format!("ocr-{page_index}-{index}");
        region.order = index;
    }
    regions
}

/// Page-level passes compete on confidence more strongly than region passes:
/// a sparse pass with a few clean lines must beat a dense pass full of
/// low-confidence artwork noise.
fn page_pass_score(regions: &[OcrRegion]) -> f32 {
    let chars = regions
        .iter()
        .map(|region| region.text.chars().filter(|ch| !ch.is_whitespace()).count())
        .sum::<usize>() as f32;
    let confidence = (average_confidence(regions) / 100.0).clamp(0.0, 1.0);
    chars * confidence * confidence * confidence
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
    let mut reads: Vec<LanguageRead> = Vec::new();
    let mut last_error: Option<String> = None;
    for candidate in language_candidates(language) {
        let explicit_vertical = is_vertical_language(&candidate);
        let mut best_for_language: Option<(Vec<OcrRegion>, f32)> = None;
        // An explicitly vertical language only reads top-to-bottom text with
        // PSM 5; PSM 11 returns artwork noise for it.
        let mut passes = if explicit_vertical {
            vec!["5"]
        } else {
            vec!["11"]
        };
        // A clean sparse page usually reads well on the first pass; only noisy
        // or low-confidence pages pay for the additional page-segmentation
        // modes.
        if !explicit_vertical {
            match recognize_psm(page, &candidate, "11") {
                Ok(tsv) => {
                    let regions = parse_tsv(&tsv, page_index, &candidate);
                    let good = cjk_count(&regions) >= 2 && average_confidence(&regions) >= 70.0;
                    best_for_language = Some((regions, 0.0));
                    if !good {
                        passes = vec!["6", "4", "3"];
                    }
                }
                Err(error) => {
                    last_error = Some(error);
                    passes = vec!["6", "4", "3"];
                }
            }
        }
        for psm in passes {
            match recognize_psm(page, &candidate, psm) {
                Ok(tsv) => {
                    let regions = parse_tsv(&tsv, page_index, &candidate);
                    let score = page_pass_score(&regions);
                    if best_for_language
                        .as_ref()
                        .map(|(_, best_score)| score > *best_score)
                        .unwrap_or(true)
                    {
                        best_for_language = Some((regions, score));
                    }
                }
                Err(error) => last_error = Some(error),
            }
        }
        if let Some((regions, mut score)) = best_for_language {
            if score == 0.0 {
                score = page_pass_score(&regions);
            }
            let confidence = average_confidence(&regions);
            let simplified_is_confident = candidate.starts_with("chi_sim") && confidence >= 90.0;
            reads.push(LanguageRead {
                language: candidate.clone(),
                regions,
                vertical: explicit_vertical,
                score,
                confidence,
            });
            if simplified_is_confident && !explicit_vertical {
                break;
            }
        }
    }
    let Some(chosen) = pick_language_read(reads) else {
        return Err(last_error.unwrap_or_else(|| "Tesseract не вернул данных".to_string()));
    };
    let (mut regions, mut best_score, chosen_language) =
        (chosen.regions, chosen.score, chosen.language);
    // A page that produced only a few low-confidence glyphs is usually a
    // coloured, low-contrast or inverted page. Try the same adaptive variants
    // on the whole page (no upscale: page coordinates must stay stable).
    if cjk_count(&regions) < 2 || average_confidence(&regions) < 55.0 {
        let variant_psms: &[&str] = if is_vertical_language(&chosen_language) {
            &["5"]
        } else {
            &["11", "6"]
        };
        for variant in prepare_variants(page, false) {
            if variant.name == "original" {
                continue;
            }
            for psm in variant_psms {
                if let Ok(tsv) = recognize_psm(&variant.image, &chosen_language, psm) {
                    let mut variant_regions = parse_tsv(&tsv, page_index, &chosen_language);
                    scale_regions(&mut variant_regions, variant.scale);
                    let score = page_pass_score(&variant_regions);
                    if score > best_score {
                        best_score = score;
                        regions = variant_regions;
                    }
                }
            }
        }
    }
    // A CJK page with little text or low confidence may be typeset
    // top-to-bottom: the horizontal model often reads a partial vertical
    // column ("んにちは" instead of "こんにちは"), so compare it against the
    // vertical model. Pages with plenty of confident horizontal text skip this
    // extra pass. The vertical model only segments one column with PSM 5, so it
    // must beat the horizontal score to replace it.
    if !is_vertical_language(&chosen_language)
        && (cjk_count(&regions) < 8 || average_confidence(&regions) < 80.0)
    {
        if let Some(vertical) = vertical_variant(&chosen_language) {
            if installed_languages()
                .iter()
                .any(|installed| installed == vertical)
            {
                if let Ok(tsv) = recognize_psm(page, vertical, "5") {
                    let candidate_regions = parse_tsv(&tsv, page_index, &chosen_language);
                    let score = page_pass_score(&candidate_regions);
                    if score > best_score {
                        regions = candidate_regions;
                    }
                }
            }
        }
    }
    let regions = filter_page_noise(merge_regions(regions, page_index), page_index);
    Ok(OcrPageResult {
        page_index,
        empty: regions.is_empty(),
        regions,
        width: page.width(),
        height: page.height(),
        elapsed_ms: started.elapsed().as_millis() as u64,
    })
}

/// Page recogniser used by the chapter runner. Uses the ONNX detector when the
/// `ml` feature is compiled, `ZPS_ML_OCR=1`, and a model is present; otherwise
/// it runs the Tesseract heuristic unchanged.
pub fn recognize_page_auto(
    page: &RgbImage,
    page_index: usize,
    language: &str,
) -> Result<OcrPageResult, String> {
    #[cfg(feature = "ml")]
    {
        if crate::ml::ocr_enabled() {
            if let Some(detector) = crate::ml::shared_detector() {
                return crate::ml::ocr::recognize_page_ml(page, page_index, language, &detector);
            }
        }
    }
    recognize_page_multi(page, page_index, language)
}

pub fn recognize_page(
    page: &RgbImage,
    page_index: usize,
    language: &str,
) -> Result<OcrPageResult, String> {
    let started = Instant::now();
    let mut reads: Vec<LanguageRead> = Vec::new();
    let mut last_error: Option<String> = None;
    for candidate in language_candidates(language) {
        match recognize(page, &candidate) {
            Ok(tsv) => {
                let regions =
                    filter_page_noise(parse_tsv(&tsv, page_index, &candidate), page_index);
                let score = weighted_score(&regions);
                let confidence = average_confidence(&regions);
                let simplified_is_confident =
                    candidate.starts_with("chi_sim") && confidence >= 90.0;
                reads.push(LanguageRead {
                    language: candidate,
                    regions,
                    vertical: false,
                    score,
                    confidence,
                });
                if simplified_is_confident {
                    break;
                }
            }
            Err(error) => last_error = Some(error),
        }
    }
    let Some(chosen) = pick_language_read(reads) else {
        return Err(last_error.unwrap_or_else(|| "Tesseract не вернул данных".to_string()));
    };
    let regions = chosen.regions;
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

struct LanguageRead {
    language: String,
    regions: Vec<OcrRegion>,
    vertical: bool,
    score: f32,
    confidence: f32,
}

/// `chi_auto` reads Simplified first. The Traditional read replaces it only
/// when it is clearly better (8+ confidence points). A close call keeps
/// Simplified, so a simplified page is never rewritten as 有沒有; a traditional
/// title that chi_sim garbles loses by ~10 points and switches correctly.
fn pick_language_read(reads: Vec<LanguageRead>) -> Option<LanguageRead> {
    if reads.is_empty() {
        return None;
    }
    if reads.len() == 1 {
        return reads.into_iter().next();
    }
    let simplified = reads
        .iter()
        .position(|read| read.language.starts_with("chi_sim"));
    let traditional = reads
        .iter()
        .position(|read| read.language.starts_with("chi_tra"));
    match (simplified, traditional) {
        (Some(sim), Some(tra)) => {
            // Vertical simplified and traditional models can disagree on script
            // while reading the same glyph count; the traditional model often
            // reports higher confidence even on a simplified source. Keep a
            // readable simplified read when both agree structurally instead of
            // rewriting 中国文字 as 中國文字.
            let same_glyphs = cjk_count(&reads[sim].regions) == cjk_count(&reads[tra].regions);
            let simplified_is_readable =
                reads[sim].confidence >= 50.0 && cjk_count(&reads[sim].regions) >= 2;
            let use_traditional = reads[tra].confidence >= reads[sim].confidence + 8.0
                && !(same_glyphs && simplified_is_readable);
            let chosen = if use_traditional { tra } else { sim };
            reads.into_iter().nth(chosen)
        }
        _ => reads.into_iter().max_by(|a, b| {
            a.score
                .partial_cmp(&b.score)
                .unwrap_or(std::cmp::Ordering::Equal)
        }),
    }
}

/// Recognise text inside a page-local rectangle only. The caller passes the
/// already-cropped region image so the backend never re-reads the whole strip.
/// Tries several page-segmentation modes and keeps the pass with the highest
/// confidence-weighted score. A tall CJK region is also tried with the vertical
/// model (PSM 5), which is the only pass that reads top-to-bottom dialogue.
pub fn recognize_region(region: &RgbImage, language: &str) -> Result<OcrRegionResult, String> {
    let started = Instant::now();
    let width = region.width().max(1);
    let height = region.height().max(1);
    let tall = height as f32 > width as f32 * 1.25;
    let caption_like = tall && width <= 120 && height <= 320;
    let mut variants = prepare_variants(region, true);
    if tall && width <= 160 && height <= 320 {
        // Aggressive binarization and 2× upscale destroy thin outline strokes of
        // small side captions and can invent a second pair of glyphs. Only the
        // original image and a gentle contrast pass may compete there.
        variants.retain(|variant| matches!(variant.name, "original" | "contrast"));
    }
    let languages = language_candidates(language);
    let mut reads: Vec<LanguageRead> = Vec::new();
    let mut last_error: Option<String> = None;
    for candidate in &languages {
        let mut best: Option<(Vec<OcrRegion>, bool, f32)> = None;
        for variant in &variants {
            let mut attempts: Vec<(String, &'static str, bool)> = Vec::new();
            let mut vertical_attempted = false;
            // Vertical models are expensive and usually benefit from the
            // original or inverted image; do not run them for every
            // preprocessing variant.
            if matches!(variant.name, "original" | "upscaled" | "inverted") {
                if is_vertical_language(candidate) {
                    attempts.push((candidate.to_string(), "5", true));
                    vertical_attempted = true;
                } else if tall {
                    if let Some(vertical) = vertical_variant(candidate) {
                        if installed_languages()
                            .iter()
                            .any(|installed| installed == vertical)
                        {
                            attempts.push((vertical.to_string(), "5", true));
                            vertical_attempted = true;
                        }
                    }
                }
            }
            // A narrow tall CJK column is vertical text. Horizontal models split
            // it into wrong glyphs (抬头 -> 始/說); only fall back to them when
            // no vertical model is installed.
            if !(caption_like && vertical_attempted) {
                let psms: &[&str] = if variant.name == "original" {
                    &["6", "11", "4"]
                } else {
                    &["6", "11"]
                };
                for psm in psms {
                    attempts.push((candidate.to_string(), psm, false));
                }
            }
            for (attempt_language, psm, vertical) in attempts {
                match recognize_psm(&variant.image, &attempt_language, psm) {
                    Ok(tsv) => {
                        let mut regions = parse_tsv(&tsv, 0, candidate);
                        scale_regions(&mut regions, variant.scale);
                        let regions = drop_low_confidence_noise(regions);
                        let score = attempt_score(&regions, vertical, tall);
                        if best
                            .as_ref()
                            .map(|(_, _, best_score)| score > *best_score)
                            .unwrap_or(true)
                        {
                            best = Some((regions, vertical, score));
                        }
                        if !vertical && score > 0.0 && psm == "6" {
                            // Dense single-block read already found text; stop
                            // this variant's remaining passes.
                            break;
                        }
                    }
                    Err(error) => last_error = Some(error),
                }
            }
        }
        if let Some((regions, vertical, score)) = best {
            let confidence = average_confidence(&regions);
            let simplified_is_confident = candidate.starts_with("chi_sim") && confidence >= 90.0;
            reads.push(LanguageRead {
                language: candidate.clone(),
                regions,
                vertical,
                score,
                confidence,
            });
            // A reliable Simplified read does not need the Traditional pass.
            if simplified_is_confident {
                break;
            }
        }
    }
    let Some(chosen) = pick_language_read(reads) else {
        return Err(last_error.unwrap_or_else(|| "Tesseract не вернул данных".to_string()));
    };
    let (regions, vertical, chosen_language) = (chosen.regions, chosen.vertical, chosen.language);
    let mut merged = merge_regions(regions, 0);
    if vertical {
        // Vertical CJK reads right-to-left, top-to-bottom.
        merged.sort_by(|left, right| {
            (right.x * 1000.0)
                .round()
                .partial_cmp(&(left.x * 1000.0).round())
                .unwrap_or(std::cmp::Ordering::Equal)
                .then(
                    left.y
                        .partial_cmp(&right.y)
                        .unwrap_or(std::cmp::Ordering::Equal),
                )
        });
    }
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
    // Horizontal text reads top-to-bottom, then left-to-right; vertical text
    // reads right-to-left, then top-to-bottom.
    if vertical {
        lines.sort_by(|a, b| {
            (b.x * 1000.0)
                .round()
                .partial_cmp(&(a.x * 1000.0).round())
                .unwrap_or(std::cmp::Ordering::Equal)
                .then(a.y.partial_cmp(&b.y).unwrap_or(std::cmp::Ordering::Equal))
        });
    } else {
        lines.sort_by(|a, b| {
            (a.y * 1000.0)
                .round()
                .partial_cmp(&(b.y * 1000.0).round())
                .unwrap_or(std::cmp::Ordering::Equal)
                .then(a.x.partial_cmp(&b.x).unwrap_or(std::cmp::Ordering::Equal))
        });
    }
    // Columns of vertical text are a continuous sentence, not separate lines.
    let text = if vertical {
        parts.join("")
    } else {
        parts.join("\n")
    };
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
        language: chosen_language,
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

/// Result of one chapter OCR pass.
#[derive(Default)]
pub struct ChapterOcrOutcome {
    pub pages: Vec<OcrPageResult>,
    pub errors: Vec<String>,
    pub cancelled: bool,
}

/// Recognise chapter pages in bounded parallel windows.
///
/// `crop` runs on the caller's thread, so a document lock is held only while
/// cropping one window; `recognize` runs on the rayon pool. Results and
/// progress callbacks stay in `targets` order, and at most `chunk_size`
/// page bitmaps are alive at once.
#[allow(clippy::too_many_arguments)]
pub fn run_chapter_ocr<C, R, P>(
    targets: &[usize],
    chunk_size: usize,
    language: &str,
    cancel: &AtomicBool,
    crop: C,
    recognize: R,
    mut progress: P,
) -> ChapterOcrOutcome
where
    C: Fn(usize) -> Result<(RgbImage, u32), String>,
    R: Fn(&RgbImage, usize, &str) -> Result<OcrPageResult, String> + Sync,
    P: FnMut(usize, usize, usize, Option<&str>),
{
    let chunk_size = chunk_size.max(1);
    let mut outcome = ChapterOcrOutcome::default();
    let mut done = 0usize;
    let mut regions_total = 0usize;

    for window in targets.chunks(chunk_size) {
        if is_cancelled(cancel) {
            outcome.cancelled = true;
            break;
        }
        let mut prepared: Vec<Result<(RgbImage, u32), String>> = Vec::with_capacity(window.len());
        let mut stop = false;
        for &index in window {
            if is_cancelled(cancel) {
                stop = true;
                break;
            }
            prepared.push(crop(index));
        }
        let batch = &window[..prepared.len()];
        let results: Vec<Result<OcrPageResult, String>> = batch
            .par_iter()
            .zip(prepared.par_iter())
            .map(|(&index, prepared)| match prepared {
                Ok((image, offset)) => {
                    let mut result = recognize(image, index, language);
                    if let Ok(page) = &mut result {
                        for region in &mut page.regions {
                            region.y += *offset as f32;
                        }
                    }
                    result
                }
                Err(error) => Err(error.clone()),
            })
            .collect();
        for (&index, result) in batch.iter().zip(results) {
            match result {
                Ok(page) => {
                    regions_total += page.regions.len();
                    outcome.pages.push(page);
                }
                Err(error) => outcome
                    .errors
                    .push(format!("Страница {}: {error}", index + 1)),
            }
            done += 1;
            progress(
                done,
                index,
                regions_total,
                outcome.errors.last().map(String::as_str),
            );
        }
        if stop {
            outcome.cancelled = true;
            break;
        }
    }
    outcome
}

#[cfg(test)]
mod tests {
    use super::*;

    fn header() -> String {
        "level\tpage_num\tblock_num\tpar_num\tline_num\tword_num\tleft\ttop\twidth\theight\tconf\ttext\n"
            .to_string()
    }

    #[allow(clippy::too_many_arguments)]
    fn word(
        block: i32,
        par: i32,
        line: i32,
        index: i32,
        left: f32,
        top: f32,
        width: f32,
        height: f32,
        confidence: f32,
        text: &str,
    ) -> String {
        format!(
            "5\t1\t{block}\t{par}\t{line}\t{index}\t{left}\t{top}\t{width}\t{height}\t{confidence}\t{text}\n"
        )
    }

    #[test]
    fn tall_vertical_read_beats_a_partial_horizontal_read() {
        let mut horizontal = header();
        for (index, text) in ["中", "文", "字"].iter().enumerate() {
            horizontal.push_str(&word(
                1,
                1,
                index as i32 + 1,
                1,
                0.0,
                index as f32 * 100.0,
                70.0,
                75.0,
                85.0,
                text,
            ));
        }
        let horizontal = parse_tsv(&horizontal, 0, "chi_sim");

        let mut vertical = header();
        for (index, (text, confidence)) in [("中", 89.0f32), ("国", 0.0), ("文字", 88.0)]
            .iter()
            .enumerate()
        {
            vertical.push_str(&word(
                1,
                1,
                1,
                index as i32 + 1,
                69.0,
                index as f32 * 100.0,
                72.0,
                81.0,
                *confidence,
                text,
            ));
        }
        let vertical = parse_tsv(&vertical, 0, "chi_sim");
        assert!(
            attempt_score(&vertical, true, true) > attempt_score(&horizontal, false, true),
            "a complete vertical read must beat a partial horizontal one"
        );
    }

    #[test]
    fn cjk_glyphs_are_joined_without_spaces() {
        let mut tsv = header();
        for (index, text) in ["你", "好", "世", "界"].iter().enumerate() {
            tsv.push_str(&word(
                1,
                1,
                1,
                index as i32 + 1,
                index as f32 * 20.0,
                0.0,
                18.0,
                20.0,
                95.0,
                text,
            ));
        }
        let regions = parse_tsv(&tsv, 0, "chi_sim");
        assert_eq!(regions.len(), 1);
        assert_eq!(regions[0].text, "你好世界");
    }

    #[test]
    fn latin_words_keep_their_spaces() {
        let mut tsv = header();
        tsv.push_str(&word(1, 1, 1, 1, 0.0, 0.0, 50.0, 20.0, 96.0, "Hello"));
        tsv.push_str(&word(1, 1, 1, 2, 60.0, 0.0, 50.0, 20.0, 94.0, "world"));
        let regions = parse_tsv(&tsv, 0, "eng");
        assert_eq!(regions[0].text, "Hello world");
    }

    #[test]
    fn cjk_punctuation_and_mixed_script_are_joined_correctly() {
        let mut tsv = header();
        tsv.push_str(&word(1, 1, 1, 1, 0.0, 0.0, 40.0, 20.0, 95.0, "你好"));
        tsv.push_str(&word(1, 1, 1, 2, 45.0, 0.0, 10.0, 20.0, 95.0, "。"));
        tsv.push_str(&word(1, 1, 1, 3, 60.0, 0.0, 80.0, 20.0, 95.0, "Studio"));
        let regions = parse_tsv(&tsv, 0, "chi_sim");
        assert_eq!(regions[0].text, "你好。 Studio");
    }

    #[test]
    fn vertical_models_are_mapped_only_for_cjk() {
        assert_eq!(vertical_variant("jpn"), Some("jpn_vert"));
        assert_eq!(vertical_variant("jpn+eng"), Some("jpn_vert"));
        assert_eq!(vertical_variant("chi_sim"), Some("chi_sim_vert"));
        assert_eq!(vertical_variant("kor+eng"), Some("kor_vert"));
        assert_eq!(vertical_variant("eng"), None);
        assert!(is_vertical_language("jpn_vert"));
        assert!(!is_vertical_language("jpn"));
    }

    #[test]
    fn weighted_score_prefers_confident_text() {
        let confident = vec![OcrRegion {
            id: "a".into(),
            page_index: 0,
            x: 0.0,
            y: 0.0,
            w: 10.0,
            h: 10.0,
            text: "こんにちは".into(),
            confidence: 93.0,
            language: "jpn".into(),
            order: 0,
        }];
        let noisy = vec![OcrRegion {
            text: "こんにちは!!!!!".into(),
            confidence: 20.0,
            ..confident[0].clone()
        }];
        assert!(weighted_score(&confident) > weighted_score(&noisy));
    }

    #[test]
    fn weighted_score_does_not_reward_punctuation_clutter() {
        // `格 | 头 ，` (four non-whitespace chars) used to outrank a clean
        // two-glyph read at the same confidence.
        let noisy = vec![test_region("格 | 头 ，", 45.2)];
        let clean = vec![test_region("格头", 45.2)];
        assert!(
            weighted_score(&clean) >= weighted_score(&noisy),
            "clean={} noisy={}",
            weighted_score(&clean),
            weighted_score(&noisy)
        );
    }

    #[test]
    fn otsu_threshold_separates_dark_and_light_pixels() {
        let mut image = RgbImage::from_pixel(10, 10, Rgb([250, 250, 250]));
        for y in 0..5 {
            for x in 0..10 {
                image.put_pixel(x, y, Rgb([5, 5, 5]));
            }
        }
        let threshold = otsu_threshold(&image);
        assert!((5..250).contains(&threshold), "threshold={threshold}");
    }

    #[test]
    fn contrast_stretch_expands_a_narrow_range() {
        let image = RgbImage::from_fn(10, 1, |x, _| {
            let value = 100 + (x as u8 % 4);
            Rgb([value, value, value])
        });
        let stretched = contrast_stretch(&image);
        let values: Vec<u8> = stretched.pixels().map(|pixel| pixel[0]).collect();
        assert_eq!(values.iter().min(), Some(&0));
        assert_eq!(values.iter().max(), Some(&255));
    }

    #[test]
    fn invert_flips_luminance() {
        let image = RgbImage::from_pixel(1, 1, Rgb([10, 20, 30]));
        let inverted = invert(&image);
        assert_eq!(inverted.get_pixel(0, 0), &Rgb([245, 235, 225]));
    }

    #[test]
    fn variants_cover_dark_and_small_images() {
        let dark = RgbImage::from_pixel(100, 50, Rgb([10, 10, 10]));
        let names: Vec<&str> = prepare_variants(&dark, true)
            .iter()
            .map(|variant| variant.name)
            .collect();
        assert!(names.contains(&"inverted"), "{names:?}");
        assert!(names.contains(&"upscaled"), "{names:?}");

        let light = RgbImage::from_pixel(1200, 900, Rgb([250, 250, 250]));
        let names: Vec<&str> = prepare_variants(&light, true)
            .iter()
            .map(|variant| variant.name)
            .collect();
        assert!(!names.contains(&"upscaled"), "{names:?}");
        assert!(names.len() <= 5, "{names:?}");
    }

    /// Small outlined side caption (`抬头` on page 004). This is kept as
    /// evidence for the open decorative/outline limitation: Tesseract keeps the
    /// caption but reads the first glyph as 格/交 instead of 抬. The test only
    /// checks that the caption is not dropped, not that it is correct.
    #[test]
    #[ignore]
    fn ocr_region_reads_outlined_caption() {
        let bytes = include_bytes!("../tests/fixtures/ocr/outlined_vertical_caption.png");
        let image = image::load_from_memory(bytes).unwrap().to_rgb8();
        let result = recognize_region(&image, "chi_auto").expect("caption OCR must run");
        eprintln!(
            "outlined caption: lang={} conf={:.1} text={:?}",
            result.language, result.confidence, result.text
        );
        let text = result.text.replace(' ', "");
        assert!(
            text.contains("抬头"),
            "unexpected caption: {:?}",
            result.text
        );
        assert!(
            !text.contains("襄"),
            "hallucinated glyph: {:?}",
            result.text
        );
    }

    fn test_region(text: &str, confidence: f32) -> OcrRegion {
        OcrRegion {
            id: "r".into(),
            page_index: 0,
            x: 0.0,
            y: 0.0,
            w: 10.0,
            h: 10.0,
            text: text.into(),
            confidence,
            language: "chi_sim".into(),
            order: 0,
        }
    }

    #[test]
    fn page_score_prefers_clean_text_over_noisy_density() {
        let clean = vec![test_region("你好世界", 90.0)];
        let noisy = vec![test_region(
            "\\ | ~~ a / | 人 、 W ( 9 . / f iY af ,) ll JB 全 wp xs ¢",
            40.0,
        )];
        assert!(page_pass_score(&clean) > page_pass_score(&noisy));
    }

    #[test]
    fn cjk_text_quality_counts_glyphs_not_tokens() {
        assert!(text_quality_ratio("中国文字") >= 0.99);
        assert!(text_quality_ratio("根据爱奇艺阅读") >= 0.99);
        assert!(text_quality_ratio("APP 畅销榜") >= 0.99);
        assert!(text_quality_ratio("a b c \\ | ~") < 0.5);
    }

    #[test]
    fn page_noise_filter_keeps_real_text_and_drops_artwork() {
        let regions = vec![
            test_region("根据爱奇艺阅读", 88.0),
            test_region("\\ | ~~ a / | 人 、 W ( 9 . / f iY af ,) ll JB 全 wp", 38.0),
            test_region("~~~", 20.0),
        ];
        let kept = filter_page_noise(regions, 0);
        assert_eq!(kept.len(), 1);
        assert_eq!(kept[0].text, "根据爱奇艺阅读");
    }

    #[test]
    fn page_noise_filter_ids_include_the_page() {
        let page0 = filter_page_noise(vec![test_region("第一句话", 90.0)], 0);
        let page1 = filter_page_noise(vec![test_region("第二句话", 90.0)], 1);
        assert_eq!(page0[0].id, "ocr-0-0");
        assert_eq!(page1[0].id, "ocr-1-0");
        assert_ne!(page0[0].id, page1[0].id);
    }

    /// Real chapter region: bubble on page 010. Requires
    /// `ZPS_OCR_CHAPTER=/tmp/ch69/Глава_69` (extracted from Глава_69.zip).
    #[test]
    #[ignore]
    fn real_chapter_region_ocr_reads_bubble() {
        let Ok(directory) = std::env::var("ZPS_OCR_CHAPTER") else {
            eprintln!("ZPS_OCR_CHAPTER not set; skipped");
            return;
        };
        let bytes =
            std::fs::read(std::path::Path::new(&directory).join("010.jpg")).expect("page 010.jpg");
        let page = image::load_from_memory(&bytes)
            .expect("decode page 010.jpg")
            .to_rgb8();
        let crop = image::imageops::crop_imm(&page, 475, 185, 320, 300).to_image();
        let result = recognize_region(&crop, "chi_sim+eng").expect("region OCR");
        let text = result.text.replace(' ', "");
        assert!(text.contains("没什么"), "text={:?}", result.text);
        assert!(text.contains("多谢你了"), "text={:?}", result.text);
    }

    /// Real credits page: clean horizontal Chinese lines.
    #[test]
    #[ignore]
    fn real_chapter_region_ocr_reads_credits() {
        let Ok(directory) = std::env::var("ZPS_OCR_CHAPTER") else {
            eprintln!("ZPS_OCR_CHAPTER not set; skipped");
            return;
        };
        let bytes =
            std::fs::read(std::path::Path::new(&directory).join("003.jpg")).expect("page 003.jpg");
        let page = image::load_from_memory(&bytes)
            .expect("decode page 003.jpg")
            .to_rgb8();
        let crop = image::imageops::crop_imm(&page, 0, 250, 800, 220).to_image();
        let result = recognize_region(&crop, "chi_auto+eng").expect("region OCR");
        let text = result.text.replace(' ', "");
        assert!(text.contains("根据爱奇艺阅读"), "text={:?}", result.text);
        assert!(text.contains("爱奇艺漫画"), "text={:?}", result.text);
        assert!(text.contains("原著"), "text={:?}", result.text);
        assert!(!text.contains("愛奇藝"), "text={:?}", result.text);
    }

    /// White text on a dark background must be recovered by the inverted
    /// preprocessing variant.
    #[test]
    #[ignore]
    fn inverted_chinese_fixture_is_read() {
        let bytes = include_bytes!("../tests/fixtures/ocr/chinese.png");
        let image = image::load_from_memory(bytes).unwrap().to_rgb8();
        let inverted = invert(&image);
        let result = recognize_region(&inverted, "chi_sim").expect("inverted OCR");
        let text = result.text.replace(' ', "");
        assert!(text.contains("你好世界"), "text={:?}", result.text);
    }

    /// Real stylized title line (chapter 69, page 001).
    #[test]
    #[ignore]
    fn real_chapter_region_ocr_title_line() {
        let Ok(directory) = std::env::var("ZPS_OCR_CHAPTER") else {
            eprintln!("ZPS_OCR_CHAPTER not set; skipped");
            return;
        };
        let bytes =
            std::fs::read(std::path::Path::new(&directory).join("001.jpg")).expect("page 001.jpg");
        let page = image::load_from_memory(&bytes)
            .expect("decode page 001.jpg")
            .to_rgb8();
        let crop = image::imageops::crop_imm(&page, 30, 165, 760, 55).to_image();
        if !installed_languages().iter().any(|name| name == "chi_tra") {
            eprintln!("chi_tra is not installed; skipped");
            return;
        }
        // The line is traditional Chinese: chi_sim reads 畫 as 书/另, so the
        // auto script mode must pick the traditional model.
        let result = recognize_region(&crop, "chi_auto+eng").expect("region OCR");
        eprintln!(
            "title line: lang={} conf={:.1} text={:?}",
            result.language, result.confidence, result.text
        );
        assert!(result.text.contains("包子漫畫"), "text={:?}", result.text);
        assert!(result.text.contains("免費"), "text={:?}", result.text);
        assert!(!result.text.contains("漫书"), "text={:?}", result.text);
    }

    #[test]
    fn script_picker_keeps_confident_simplified() {
        let read = |language: &str, confidence: f32| LanguageRead {
            language: language.to_string(),
            regions: Vec::new(),
            vertical: false,
            score: 0.0,
            confidence,
        };
        let chosen =
            pick_language_read(vec![read("chi_sim+eng", 94.9), read("chi_tra+eng", 95.1)]).unwrap();
        assert_eq!(chosen.language, "chi_sim+eng");
        let chosen =
            pick_language_read(vec![read("chi_sim+eng", 38.0), read("chi_tra+eng", 80.0)]).unwrap();
        assert_eq!(chosen.language, "chi_tra+eng");
        let chosen =
            pick_language_read(vec![read("chi_sim+eng", 60.0), read("chi_tra+eng", 65.0)]).unwrap();
        assert_eq!(chosen.language, "chi_sim+eng");
        // Real title line: chi_sim reports 83.3 with garbled glyphs, chi_tra 93.3.
        let chosen =
            pick_language_read(vec![read("chi_sim+eng", 83.3), read("chi_tra+eng", 93.3)]).unwrap();
        assert_eq!(chosen.language, "chi_tra+eng");
    }

    #[test]
    fn auto_chinese_language_expands_to_both_scripts() {
        assert_eq!(language_candidates("jpn+eng"), vec!["jpn+eng".to_string()]);
        let candidates = language_candidates("chi_auto+eng");
        assert!(candidates.contains(&"chi_sim+eng".to_string()));
        assert!(!candidates.is_empty());
        let installed = installed_languages();
        if installed.iter().any(|name| name == "chi_tra") {
            assert!(candidates.contains(&"chi_tra+eng".to_string()));
        }
    }

    /// Whole-page OCR on the real credits page.
    #[test]
    #[ignore]
    fn real_chapter_page_ocr_reads_credits_page() {
        let Ok(directory) = std::env::var("ZPS_OCR_CHAPTER") else {
            eprintln!("ZPS_OCR_CHAPTER not set; skipped");
            return;
        };
        let bytes =
            std::fs::read(std::path::Path::new(&directory).join("003.jpg")).expect("page 003.jpg");
        let page = image::load_from_memory(&bytes)
            .expect("decode page 003.jpg")
            .to_rgb8();
        let result = recognize_page_multi(&page, 2, "chi_auto").expect("page OCR");
        let text: String = result
            .regions
            .iter()
            .map(|region| region.text.as_str())
            .collect::<Vec<_>>()
            .join(" ");
        let compact = text.replace(' ', "");
        assert!(compact.contains("根据爱奇艺阅读"), "text={text:?}");
        assert!(compact.contains("原著"), "text={text:?}");
        // Auto script must keep this simplified page simplified instead of
        // rewriting it with the traditional model.
        assert!(!compact.contains("愛奇藝"), "text={text:?}");
        assert!(!result.empty);
    }

    /// Whole-page OCR on a noisy cover/credits page: it must find the title,
    /// not only artwork noise.
    #[test]
    #[ignore]
    fn real_chapter_page_ocr_reads_title_page() {
        let Ok(directory) = std::env::var("ZPS_OCR_CHAPTER") else {
            eprintln!("ZPS_OCR_CHAPTER not set; skipped");
            return;
        };
        let bytes =
            std::fs::read(std::path::Path::new(&directory).join("001.jpg")).expect("page 001.jpg");
        let page = image::load_from_memory(&bytes)
            .expect("decode page 001.jpg")
            .to_rgb8();
        let result = recognize_page_multi(&page, 0, "chi_sim+eng").expect("page OCR");
        let text: String = result
            .regions
            .iter()
            .map(|region| region.text.as_str())
            .collect::<Vec<_>>()
            .join(" ");
        assert!(text.replace(' ', "").contains("包子漫"), "text={text:?}");
        eprintln!(
            "page 001: {} regions, {} ms, text={text:?}",
            result.regions.len(),
            result.elapsed_ms
        );
        for region in &result.regions {
            eprintln!("  conf={:.1} text={:?}", region.confidence, region.text);
        }
    }

    /// Real vertical Japanese OCR. Requires `tesseract-ocr-jpn-vert`; ignored
    /// by default because the language pack is not part of the minimal build.
    #[test]
    #[ignore]
    fn ocr_region_reads_vertical_japanese() {
        let bytes = include_bytes!("../tests/fixtures/ocr/vertical_japanese.png");
        let image = image::load_from_memory(bytes).unwrap().to_rgb8();
        let result = recognize_region(&image, "jpn").expect("vertical OCR must run");
        assert!(
            result.text.replace(' ', "").contains("こんにちは"),
            "unexpected text: {:?}",
            result.text
        );
    }

    /// Auto script selection must not rewrite a readable simplified vertical
    /// column as traditional just because chi_tra_vert is more confident.
    #[test]
    #[ignore]
    fn ocr_region_reads_vertical_chinese_auto_stays_simplified() {
        let bytes = include_bytes!("../tests/fixtures/ocr/vertical_chinese.png");
        let image = image::load_from_memory(bytes).unwrap().to_rgb8();
        let result = recognize_region(&image, "chi_auto").expect("vertical auto OCR");
        let text = result.text.replace(' ', "");
        assert!(text.contains("中国文字"), "unexpected text: {text:?}");
        assert!(!text.contains("中國文字"), "script was rewritten: {text:?}");
    }

    /// Real vertical Chinese OCR. Requires `tesseract-ocr-chi-sim-vert`.
    #[test]
    #[ignore]
    fn ocr_region_reads_vertical_chinese() {
        let bytes = include_bytes!("../tests/fixtures/ocr/vertical_chinese.png");
        let image = image::load_from_memory(bytes).unwrap().to_rgb8();
        let result = recognize_region(&image, "chi_sim").expect("vertical OCR must run");
        assert!(
            result.text.replace(' ', "").contains("中国文字"),
            "unexpected text: {:?}",
            result.text
        );
    }

    fn page_text(result: &OcrPageResult) -> String {
        result
            .regions
            .iter()
            .map(|region| region.text.as_str())
            .collect::<Vec<_>>()
            .join("")
            .replace(' ', "")
    }

    /// A whole-page pass must detect a vertical CJK column even though the
    /// horizontal model returns a partial read. Requires the `_vert` package.
    #[test]
    #[ignore]
    fn page_ocr_detects_vertical_japanese() {
        let bytes = include_bytes!("../tests/fixtures/ocr/vertical_japanese.png");
        let image = image::load_from_memory(bytes).unwrap().to_rgb8();
        let result = recognize_page_multi(&image, 0, "jpn").expect("page OCR");
        assert!(
            page_text(&result).contains("こんにちは"),
            "unexpected text: {:?}",
            page_text(&result)
        );
    }

    /// An explicitly vertical language must use PSM 5 for whole-page OCR.
    #[test]
    #[ignore]
    fn page_ocr_reads_explicit_vertical_language() {
        let bytes = include_bytes!("../tests/fixtures/ocr/vertical_chinese.png");
        let image = image::load_from_memory(bytes).unwrap().to_rgb8();
        let result = recognize_page_multi(&image, 0, "chi_sim_vert").expect("page OCR");
        assert!(
            page_text(&result).contains("中国文字"),
            "unexpected text: {:?}",
            page_text(&result)
        );
    }

    fn fake_page(index: usize, image: &RgbImage) -> OcrPageResult {
        OcrPageResult {
            page_index: index,
            regions: vec![OcrRegion {
                id: format!("r{index}"),
                page_index: index,
                x: 1.0,
                y: 1.0,
                w: 4.0,
                h: 4.0,
                text: format!("page {index}"),
                confidence: 50.0,
                language: "test".into(),
                order: 0,
            }],
            width: image.width(),
            height: image.height(),
            empty: false,
            elapsed_ms: 0,
        }
    }

    fn fake_crop(index: usize) -> Result<(RgbImage, u32), String> {
        Ok((
            RgbImage::from_pixel(4, 4, Rgb([index as u8, 0, 0])),
            index as u32 * 100,
        ))
    }

    #[test]
    fn chapter_ocr_keeps_target_order_and_offsets_regions() {
        let cancel = AtomicBool::new(false);
        let targets = [0usize, 1, 2, 3, 4];
        let events = std::sync::Mutex::new(Vec::new());
        let outcome = run_chapter_ocr(
            &targets,
            2,
            "test",
            &cancel,
            fake_crop,
            |image, index, _| Ok(fake_page(index, image)),
            |done, page, regions, error| {
                events
                    .lock()
                    .unwrap()
                    .push((done, page, regions, error.map(str::to_string)));
            },
        );
        assert!(!outcome.cancelled);
        assert!(outcome.errors.is_empty());
        let order: Vec<usize> = outcome.pages.iter().map(|page| page.page_index).collect();
        assert_eq!(order, targets.to_vec());
        for page in &outcome.pages {
            assert_eq!(page.regions[0].y, page.page_index as f32 * 100.0 + 1.0);
        }
        let events = events.into_inner().unwrap();
        assert_eq!(events.len(), targets.len());
        let done: Vec<usize> = events.iter().map(|event| event.0).collect();
        assert_eq!(done, vec![1, 2, 3, 4, 5]);
        let pages: Vec<usize> = events.iter().map(|event| event.1).collect();
        assert_eq!(pages, targets.to_vec());
        assert!(events.iter().all(|event| event.3.is_none()));
    }

    #[test]
    fn chapter_ocr_crops_one_window_at_a_time() {
        let cancel = AtomicBool::new(false);
        let outstanding = AtomicUsize::new(0);
        let peak = AtomicUsize::new(0);
        let targets: Vec<usize> = (0..7).collect();
        let outcome = run_chapter_ocr(
            &targets,
            2,
            "test",
            &cancel,
            |index| {
                let now = outstanding.fetch_add(1, Ordering::SeqCst) + 1;
                peak.fetch_max(now, Ordering::SeqCst);
                fake_crop(index)
            },
            |image, index, _| {
                outstanding.fetch_sub(1, Ordering::SeqCst);
                Ok(fake_page(index, image))
            },
            |_, _, _, _| {},
        );
        assert_eq!(outcome.pages.len(), 7);
        assert!(
            peak.load(Ordering::SeqCst) <= 2,
            "cropped {} pages before OCR released them",
            peak.load(Ordering::SeqCst)
        );
    }

    #[test]
    fn chapter_ocr_stops_at_the_next_window_after_cancel() {
        let cancel = AtomicBool::new(false);
        let targets: Vec<usize> = (0..10).collect();
        let outcome = run_chapter_ocr(
            &targets,
            2,
            "test",
            &cancel,
            fake_crop,
            |image, index, _| Ok(fake_page(index, image)),
            |done, _, _, _| {
                if done == 1 {
                    cancel.store(true, Ordering::SeqCst);
                }
            },
        );
        assert!(outcome.cancelled);
        assert_eq!(outcome.pages.len(), 2);
        assert_eq!(outcome.pages[1].page_index, 1);
    }

    #[test]
    fn chapter_ocr_stops_mid_window_when_cancel_arrives_during_crop() {
        let cancel = AtomicBool::new(false);
        let targets: Vec<usize> = (0..10).collect();
        let outcome = run_chapter_ocr(
            &targets,
            2,
            "test",
            &cancel,
            |index| {
                if index == 2 {
                    cancel.store(true, Ordering::SeqCst);
                }
                fake_crop(index)
            },
            |image, index, _| Ok(fake_page(index, image)),
            |_, _, _, _| {},
        );
        assert!(outcome.cancelled);
        assert_eq!(
            outcome
                .pages
                .iter()
                .map(|page| page.page_index)
                .collect::<Vec<_>>(),
            vec![0, 1, 2]
        );
    }

    #[test]
    fn chapter_ocr_records_page_errors_and_keeps_going() {
        let cancel = AtomicBool::new(false);
        let targets: Vec<usize> = (0..4).collect();
        let events = std::sync::Mutex::new(Vec::new());
        let outcome = run_chapter_ocr(
            &targets,
            3,
            "test",
            &cancel,
            |index| {
                if index == 2 {
                    Err("crop failed".to_string())
                } else {
                    fake_crop(index)
                }
            },
            |image, index, _| {
                if index == 1 {
                    Err("tesseract failed".to_string())
                } else {
                    Ok(fake_page(index, image))
                }
            },
            |done, page, _, error| {
                events
                    .lock()
                    .unwrap()
                    .push((done, page, error.map(str::to_string)));
            },
        );
        assert!(!outcome.cancelled);
        assert_eq!(
            outcome
                .pages
                .iter()
                .map(|page| page.page_index)
                .collect::<Vec<_>>(),
            vec![0, 3]
        );
        assert_eq!(
            outcome.errors,
            vec![
                "Страница 2: tesseract failed".to_string(),
                "Страница 3: crop failed".to_string()
            ]
        );
        let events = events.into_inner().unwrap();
        assert_eq!(events.len(), 4);
        assert_eq!(events[1].2.as_deref(), Some("Страница 2: tesseract failed"));
        assert_eq!(events[2].2.as_deref(), Some("Страница 3: crop failed"));
    }

    #[test]
    fn chapter_ocr_runs_pages_concurrently_on_the_pool() {
        if rayon::current_num_threads() < 2 {
            return;
        }
        let cancel = AtomicBool::new(false);
        let active = AtomicUsize::new(0);
        let peak = AtomicUsize::new(0);
        let targets: Vec<usize> = (0..8).collect();
        let outcome = run_chapter_ocr(
            &targets,
            4,
            "test",
            &cancel,
            fake_crop,
            |image, index, _| {
                let now = active.fetch_add(1, Ordering::SeqCst) + 1;
                peak.fetch_max(now, Ordering::SeqCst);
                std::thread::sleep(std::time::Duration::from_millis(20));
                active.fetch_sub(1, Ordering::SeqCst);
                Ok(fake_page(index, image))
            },
            |_, _, _, _| {},
        );
        assert_eq!(outcome.pages.len(), 8);
        assert!(
            peak.load(Ordering::SeqCst) >= 2,
            "pages were recognised one at a time"
        );
    }

    /// Parallel chapter OCR must return exactly the sequential result and be
    /// faster on a multi-core machine. Requires Tesseract with `eng`; run with
    /// `ZPS_OCR_FIXTURES=1`.
    #[test]
    #[ignore]
    fn real_chapter_ocr_parallel_matches_sequential() {
        if std::env::var("ZPS_OCR_FIXTURES").is_err() {
            return;
        }
        let fixtures: [&[u8]; 8] = [
            include_bytes!("../tests/fixtures/ocr/english.png"),
            include_bytes!("../tests/fixtures/ocr/russian.png"),
            include_bytes!("../tests/fixtures/ocr/chinese.png"),
            include_bytes!("../tests/fixtures/ocr/japanese.png"),
            include_bytes!("../tests/fixtures/ocr/korean.png"),
            include_bytes!("../tests/fixtures/ocr/vertical_japanese.png"),
            include_bytes!("../tests/fixtures/ocr/vertical_chinese.png"),
            include_bytes!("../tests/fixtures/ocr/outlined_vertical_caption.png"),
        ];
        let pages: Vec<RgbImage> = fixtures
            .iter()
            .cycle()
            .take(24)
            .map(|bytes| image::load_from_memory(bytes).unwrap().to_rgb8())
            .collect();
        let targets: Vec<usize> = (0..pages.len()).collect();
        let cancel = AtomicBool::new(false);
        let omp_limit_before = std::env::var("OMP_THREAD_LIMIT").ok();
        let omp_threads_before = std::env::var("OMP_NUM_THREADS").ok();

        let started = Instant::now();
        let sequential: Vec<OcrPageResult> = targets
            .iter()
            .map(|&index| recognize_page_multi(&pages[index], index, "eng").unwrap())
            .collect();
        let sequential_ms = started.elapsed().as_millis();

        let started = Instant::now();
        let outcome = run_chapter_ocr(
            &targets,
            rayon::current_num_threads(),
            "eng",
            &cancel,
            |index| Ok((pages[index].clone(), 0)),
            recognize_page_multi,
            |_, _, _, _| {},
        );
        let parallel_ms = started.elapsed().as_millis();

        assert!(!outcome.cancelled);
        assert!(outcome.errors.is_empty(), "{:?}", outcome.errors);
        assert_eq!(outcome.pages.len(), sequential.len());
        for (expected, actual) in sequential.iter().zip(&outcome.pages) {
            assert_eq!(expected.page_index, actual.page_index);
            assert_eq!(expected.regions.len(), actual.regions.len());
            for (left, right) in expected.regions.iter().zip(&actual.regions) {
                assert_eq!(
                    (left.x, left.y, left.w, left.h, left.confidence, &left.text),
                    (
                        right.x,
                        right.y,
                        right.w,
                        right.h,
                        right.confidence,
                        &right.text
                    )
                );
            }
        }
        println!(
            "chapter OCR: sequential={sequential_ms}ms parallel={parallel_ms}ms threads={} pages={}",
            rayon::current_num_threads(),
            pages.len()
        );
        assert_eq!(std::env::var("OMP_THREAD_LIMIT").ok(), omp_limit_before);
        assert_eq!(std::env::var("OMP_NUM_THREADS").ok(), omp_threads_before);
        if rayon::current_num_threads() > 1 {
            assert!(
                parallel_ms <= sequential_ms,
                "parallel {parallel_ms}ms is slower than sequential {sequential_ms}ms"
            );
        }
    }
}
