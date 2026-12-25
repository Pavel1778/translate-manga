//! Content-aware page analysis and smart cropping.
//!
//! The crop is driven by a foreground mask measured against the page's own
//! border colour. It removes only outer margins that are uniform background;
//! a full-bleed page, a cover, credits or a blank sheet keeps its original size.
//! The module also reports blank pages, duplicates, split-page candidates,
//! page kind and a small skew estimate.

use image::{Rgb, RgbImage};
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum CropMode {
    Original,
    Auto,
    Smart,
    Manual,
}

impl CropMode {
    pub fn parse(value: &str) -> Option<Self> {
        match value.to_ascii_lowercase().as_str() {
            "original" | "none" => Some(Self::Original),
            "auto" => Some(Self::Auto),
            "smart" => Some(Self::Smart),
            "manual" => Some(Self::Manual),
            _ => None,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum PageKind {
    Cover,
    Title,
    Credits,
    Content,
    Blank,
    Unknown,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct CropRect {
    pub x: u32,
    pub y: u32,
    pub w: u32,
    pub h: u32,
}

impl CropRect {
    pub fn full(width: u32, height: u32) -> Self {
        Self {
            x: 0,
            y: 0,
            w: width,
            h: height,
        }
    }

    pub fn area(self) -> u64 {
        self.w as u64 * self.h as u64
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PageAnalysis {
    pub index: usize,
    pub width: u32,
    pub height: u32,
    pub kind: PageKind,
    pub blank: bool,
    pub mode: CropMode,
    pub crop: Option<CropRect>,
    pub content: CropRect,
    pub confidence: f32,
    pub skew_degrees: f32,
    pub duplicate_of: Option<usize>,
    /// Perceptually similar page that is *not* an exact copy. Reported only:
    /// its OCR and translation are never reused, because small text changes
    /// would otherwise leak the canonical page's dialogue.
    #[serde(default)]
    pub similar_to: Option<usize>,
    pub split_candidate: bool,
    pub notes: Vec<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AnalyzeOptions {
    pub mode: CropMode,
    pub margin: u32,
    pub blank_fraction: f32,
    pub max_auto_fraction: f32,
    pub max_smart_fraction: f32,
    pub detect_skew: bool,
    pub apply_deskew: bool,
}

impl Default for AnalyzeOptions {
    fn default() -> Self {
        Self {
            mode: CropMode::Smart,
            margin: 4,
            blank_fraction: 0.002,
            max_auto_fraction: 0.20,
            max_smart_fraction: 0.30,
            detect_skew: true,
            apply_deskew: false,
        }
    }
}

fn luma(pixel: &Rgb<u8>) -> f32 {
    0.299 * pixel[0] as f32 + 0.587 * pixel[1] as f32 + 0.114 * pixel[2] as f32
}

fn median(mut values: Vec<u8>) -> u8 {
    if values.is_empty() {
        return 255;
    }
    values.sort_unstable();
    values[values.len() / 2]
}

#[derive(Debug, Clone, Copy)]
struct Background {
    color: [u8; 3],
    uniform: f32,
}

fn estimate_background(image: &RgbImage) -> Background {
    let (width, height) = (image.width(), image.height());
    let ring_x = (width / 50).max(2).min(width / 3);
    let ring_y = (height / 50).max(2).min(height / 3);
    let mut channels = [Vec::new(), Vec::new(), Vec::new()];
    let mut border = Vec::new();
    for y in 0..height {
        for x in 0..width {
            if x < ring_x || y < ring_y || x + ring_x >= width || y + ring_y >= height {
                let pixel = image.get_pixel(x, y);
                for channel in 0..3 {
                    channels[channel].push(pixel[channel]);
                }
                border.push(*pixel);
            }
        }
    }
    let color = [
        median(std::mem::take(&mut channels[0])),
        median(std::mem::take(&mut channels[1])),
        median(std::mem::take(&mut channels[2])),
    ];
    let close = border
        .iter()
        .filter(|pixel| {
            (pixel[0] as i32 - color[0] as i32).abs() <= 18
                && (pixel[1] as i32 - color[1] as i32).abs() <= 18
                && (pixel[2] as i32 - color[2] as i32).abs() <= 18
        })
        .count();
    let uniform = close as f32 / border.len().max(1) as f32;
    Background { color, uniform }
}

fn foreground_mask(image: &RgbImage, background: Background) -> Vec<bool> {
    let (width, height) = (image.width() as usize, image.height() as usize);
    let mut mask = vec![false; width * height];
    let mut gray = vec![0f32; width * height];
    for y in 0..height {
        for x in 0..width {
            let pixel = image.get_pixel(x as u32, y as u32);
            gray[y * width + x] = luma(pixel);
            let distance = (pixel[0] as i32 - background.color[0] as i32)
                .abs()
                .max((pixel[1] as i32 - background.color[1] as i32).abs())
                .max((pixel[2] as i32 - background.color[2] as i32).abs());
            mask[y * width + x] = distance > 22;
        }
    }
    for y in 1..height.saturating_sub(1) {
        for x in 1..width.saturating_sub(1) {
            let index = y * width + x;
            let gx = (gray[index + 1] - gray[index - 1]).abs();
            let gy = (gray[index + width] - gray[index - width]).abs();
            if gx + gy > 46.0 {
                mask[index] = true;
            }
        }
    }
    mask
}

fn dense_band(counts: &[u32], threshold: u32, gap: usize) -> Option<(usize, usize)> {
    let mut first = None;
    let mut last = 0usize;
    let mut gaps = 0usize;
    for (index, count) in counts.iter().enumerate() {
        if *count >= threshold {
            first.get_or_insert(index);
            last = index;
            gaps = 0;
        } else if first.is_some() {
            gaps += 1;
            if gaps > gap {
                break;
            }
        }
    }
    first.map(|start| (start, last))
}

fn content_bbox(image: &RgbImage, mask: &[bool]) -> Option<CropRect> {
    let (width, height) = (image.width() as usize, image.height() as usize);
    let mut rows = vec![0u32; height];
    let mut columns = vec![0u32; width];
    for y in 0..height {
        for x in 0..width {
            if mask[y * width + x] {
                rows[y] += 1;
                columns[x] += 1;
            }
        }
    }
    let smooth = |values: &[u32]| -> Vec<u32> {
        values
            .iter()
            .enumerate()
            .map(|(index, _)| {
                let start = index.saturating_sub(2);
                let end = (index + 3).min(values.len());
                values[start..end].iter().sum::<u32>() / (end - start) as u32
            })
            .collect()
    };
    let rows = smooth(&rows);
    let columns = smooth(&columns);
    let row_threshold = ((width as u32) / 250).max(2);
    let column_threshold = ((height as u32) / 250).max(2);
    let row_gap = (height / 12).max(4);
    let column_gap = (width / 12).max(4);
    let (top, bottom) = dense_band(&rows, row_threshold, row_gap)?;
    let (left, right) = dense_band(&columns, column_threshold, column_gap)?;
    Some(CropRect {
        x: left as u32,
        y: top as u32,
        w: (right - left + 1) as u32,
        h: (bottom - top + 1) as u32,
    })
}

fn foreground_fraction(mask: &[bool]) -> f32 {
    if mask.is_empty() {
        return 0.0;
    }
    mask.iter().filter(|value| **value).count() as f32 / mask.len() as f32
}

pub fn average_hash(image: &RgbImage) -> u64 {
    let small = image::imageops::resize(image, 8, 8, image::imageops::FilterType::Triangle);
    let values: Vec<f32> = small.pixels().map(luma).collect();
    let mean = values.iter().sum::<f32>() / values.len().max(1) as f32;
    let mut hash = 0u64;
    for (index, value) in values.iter().enumerate() {
        if *value >= mean {
            hash |= 1u64 << index;
        }
    }
    hash
}

pub fn hash_distance(left: u64, right: u64) -> u32 {
    (left ^ right).count_ones()
}

fn mean_abs_difference(left: &RgbImage, right: &RgbImage) -> f32 {
    let left = image::imageops::resize(left, 32, 32, image::imageops::FilterType::Triangle);
    let right = image::imageops::resize(right, 32, 32, image::imageops::FilterType::Triangle);
    let mut sum = 0f64;
    for (a, b) in left.pixels().zip(right.pixels()) {
        sum += (luma(a) - luma(b)).abs() as f64;
    }
    (sum / (32.0 * 32.0)) as f32
}

fn projection_score(image: &RgbImage, mask: &image::GrayImage, angle: f32) -> f32 {
    let (width, height) = (image.width() as usize, image.height() as usize);
    let radians = angle.to_radians();
    let (sin, cos) = radians.sin_cos();
    let cx = width as f32 / 2.0;
    let cy = height as f32 / 2.0;
    let mut rows = vec![0u32; height];
    for (y, row) in rows.iter_mut().enumerate() {
        for x in 0..width {
            let dx = x as f32 - cx;
            let dy = y as f32 - cy;
            let sx = (dx * cos - dy * sin + cx).round() as i32;
            let sy = (dx * sin + dy * cos + cy).round() as i32;
            if sx < 0 || sy < 0 || sx >= width as i32 || sy >= height as i32 {
                continue;
            }
            if mask.get_pixel(sx as u32, sy as u32)[0] > 100 {
                *row += 1;
            }
        }
    }
    let mean = rows.iter().sum::<u32>() as f32 / rows.len().max(1) as f32;
    rows.iter()
        .map(|value| (*value as f32 - mean).powi(2))
        .sum::<f32>()
}

fn skew_angle(image: &RgbImage, mask: &[bool]) -> f32 {
    let (width, height) = (image.width() as usize, image.height() as usize);
    if width < 40 || height < 40 {
        return 0.0;
    }
    let scale = (640.0 / width.max(height) as f32).min(1.0);
    let sample_width = (width as f32 * scale).max(32.0) as u32;
    let sample_height = (height as f32 * scale).max(32.0) as u32;
    let small = image::imageops::resize(
        image,
        sample_width,
        sample_height,
        image::imageops::FilterType::Triangle,
    );
    let gray = image::GrayImage::from_fn(width as u32, height as u32, |x, y| {
        image::Luma([if mask[y as usize * width + x as usize] {
            255
        } else {
            0
        }])
    });
    let small_mask = image::imageops::resize(
        &gray,
        sample_width,
        sample_height,
        image::imageops::FilterType::Triangle,
    );
    let mut best_angle = 0.0f32;
    let mut best_score = projection_score(&small, &small_mask, 0.0);
    for step in -6..=6 {
        let angle = step as f32 * 0.5;
        if angle.abs() < 0.25 {
            continue;
        }
        let score = projection_score(&small, &small_mask, angle);
        if score > best_score * 1.03 {
            best_score = score;
            best_angle = angle;
        }
    }
    best_angle
}

fn rotate_rgb(image: &RgbImage, angle: f32, background: [u8; 3]) -> RgbImage {
    let (width, height) = (image.width(), image.height());
    let radians = angle.to_radians();
    let (sin, cos) = radians.sin_cos();
    let cx = width as f32 / 2.0;
    let cy = height as f32 / 2.0;
    let mut out = RgbImage::from_pixel(width, height, Rgb(background));
    for y in 0..height {
        for x in 0..width {
            let dx = x as f32 - cx;
            let dy = y as f32 - cy;
            let sx = dx * cos - dy * sin + cx;
            let sy = dx * sin + dy * cos + cy;
            if sx < 0.0 || sy < 0.0 || sx >= width as f32 - 1.0 || sy >= height as f32 - 1.0 {
                continue;
            }
            let x0 = sx.floor() as u32;
            let y0 = sy.floor() as u32;
            let fx = sx - x0 as f32;
            let fy = sy - y0 as f32;
            let p00 = image.get_pixel(x0, y0);
            let p10 = image.get_pixel(x0 + 1, y0);
            let p01 = image.get_pixel(x0, y0 + 1);
            let p11 = image.get_pixel(x0 + 1, y0 + 1);
            let mut pixel = [0u8; 3];
            for channel in 0..3 {
                let top = p00[channel] as f32 * (1.0 - fx) + p10[channel] as f32 * fx;
                let bottom = p01[channel] as f32 * (1.0 - fx) + p11[channel] as f32 * fx;
                pixel[channel] = (top * (1.0 - fy) + bottom * fy).round().clamp(0.0, 255.0) as u8;
            }
            out.put_pixel(x, y, Rgb(pixel));
        }
    }
    out
}

fn classify_page(
    index: usize,
    image: &RgbImage,
    mask: &[bool],
    content: CropRect,
    blank: bool,
) -> PageKind {
    if blank {
        return PageKind::Blank;
    }
    // The first page of a manga chapter is the cover, regardless of how much
    // artwork it contains. Cropping it as a normal panel destroys the cover.
    if index == 0 {
        return PageKind::Cover;
    }
    let (width, height) = (image.width(), image.height());
    let fraction = foreground_fraction(mask);
    let mut light = 0u32;
    let mut total = 0u32;
    for pixel in image.pixels() {
        if luma(pixel) >= 225.0 {
            light += 1;
        }
        total += 1;
    }
    let light_fraction = light as f32 / total.max(1) as f32;
    let content_fraction = content.area() as f64 / (width as u64 * height as u64).max(1) as f64;
    let centered = content.x > width / 10
        && content.y > height / 10
        && content.x + content.w < width - width / 10
        && content.y + content.h < height - height / 10;
    if index == 0 {
        if light_fraction > 0.55 && fraction < 0.30 && centered {
            return PageKind::Cover;
        }
        if fraction > 0.6 {
            return PageKind::Cover;
        }
    }
    if light_fraction > 0.72 && content_fraction < 0.55 && fraction < 0.12 {
        if centered && index <= 4 {
            return PageKind::Credits;
        }
        if centered {
            return PageKind::Title;
        }
    }
    PageKind::Content
}

pub fn analyze_page(image: &RgbImage, index: usize, options: &AnalyzeOptions) -> PageAnalysis {
    let background = estimate_background(image);
    let mask = foreground_mask(image, background);
    let fraction = foreground_fraction(&mask);
    let blank = fraction < options.blank_fraction;
    let full = CropRect::full(image.width(), image.height());
    let content = content_bbox(image, &mask).unwrap_or(full);
    let kind = classify_page(index, image, &mask, content, blank);
    let mut notes = Vec::new();
    if background.uniform < 0.60 {
        notes.push("border is not uniform: full-bleed page".to_string());
    }
    if blank {
        notes.push("blank page".to_string());
    }

    let mut crop = None;
    let mut confidence = 0.0f32;
    let mode = options.mode;
    let size_guard = matches!(
        kind,
        PageKind::Cover | PageKind::Title | PageKind::Credits | PageKind::Blank
    );
    if !size_guard && !matches!(mode, CropMode::Original) && background.uniform >= 0.60 {
        let allowed = if matches!(mode, CropMode::Auto) {
            options.max_auto_fraction
        } else {
            options.max_smart_fraction
        };
        let left = content.x as f32 / image.width().max(1) as f32;
        let top = content.y as f32 / image.height().max(1) as f32;
        let right = (image.width() - (content.x + content.w)) as f32 / image.width().max(1) as f32;
        let bottom =
            (image.height() - (content.y + content.h)) as f32 / image.height().max(1) as f32;
        let largest = left.max(top).max(right).max(bottom);
        if largest <= allowed {
            let margin = options.margin;
            let x = content.x.saturating_sub(margin);
            let y = content.y.saturating_sub(margin);
            let w = (content.w + margin * 2).min(image.width() - x);
            let h = (content.h + margin * 2).min(image.height() - y);
            let rect = CropRect { x, y, w, h };
            // Never remove a band that still contains artwork. Sparse speed
            // lines are not caught by the dense projection, so check every
            // removed margin explicitly.
            let margin_has_art = {
                let check = |x0: u32, y0: u32, x1: u32, y1: u32| -> bool {
                    let mut foreground = 0u64;
                    let mut total = 0u64;
                    for py in y0..y1 {
                        for px in x0..x1 {
                            let index = (py * image.width() + px) as usize;
                            if mask.get(index).copied().unwrap_or(false) {
                                foreground += 1;
                            }
                            total += 1;
                        }
                    }
                    total > 0 && foreground as f32 / total as f32 > 0.001
                };
                check(0, 0, rect.x, image.height())
                    || check(rect.x + rect.w, 0, image.width(), image.height())
                    || check(0, 0, image.width(), rect.y)
                    || check(0, rect.y + rect.h, image.width(), image.height())
            };
            if margin_has_art {
                notes.push("crop refused: removed margin still contains artwork".to_string());
            } else if rect.w > 8 && rect.h > 8 && rect.area() < full.area() {
                crop = Some(rect);
                confidence = (background.uniform * (1.0 - largest.min(1.0))).clamp(0.0, 1.0);
            }
        } else {
            notes.push(format!(
                "crop refused: one side would remove {:.0}% (allowed {:.0}%)",
                largest * 100.0,
                allowed * 100.0
            ));
        }
    }

    let mut skew_degrees = 0.0;
    if options.detect_skew && matches!(kind, PageKind::Content) {
        skew_degrees = skew_angle(image, &mask);
        if skew_degrees.abs() > 0.4 {
            notes.push(format!("skew estimate {skew_degrees:.1}°"));
        }
    }

    let mut split_candidate = false;
    if image.height() > image.width().saturating_mul(2) {
        let row_threshold = (image.width() / 250).max(2);
        let mut row_counts = vec![0u32; image.height() as usize];
        for y in 0..image.height() as usize {
            for x in 0..image.width() as usize {
                if mask[y * image.width() as usize + x] {
                    row_counts[y] += 1;
                }
            }
        }
        let mut blank_run = 0usize;
        let last_row = image.height() as usize * 7 / 8;
        let first_row = image.height() as usize / 8;
        for row_count in row_counts.iter().take(last_row).skip(first_row) {
            if *row_count < row_threshold {
                blank_run += 1;
                if blank_run >= (image.height() as usize / 30).max(8) {
                    split_candidate = true;
                    break;
                }
            } else {
                blank_run = 0;
            }
        }
    }
    if split_candidate {
        notes.push("wide empty band: split-page candidate".to_string());
    }

    PageAnalysis {
        index,
        width: image.width(),
        height: image.height(),
        kind,
        blank,
        mode,
        crop,
        content,
        confidence,
        skew_degrees,
        duplicate_of: None,
        similar_to: None,
        split_candidate,
        notes,
    }
}

pub fn analyze_pages(images: &[RgbImage], options: &AnalyzeOptions) -> Vec<PageAnalysis> {
    let mut analyses: Vec<PageAnalysis> = images
        .iter()
        .enumerate()
        .map(|(index, image)| analyze_page(image, index, options))
        .collect();
    let hashes: Vec<u64> = images.iter().map(average_hash).collect();
    for index in 0..analyses.len() {
        for other in 0..index {
            let same_size = (analyses[index].width as i32 - analyses[other].width as i32).abs()
                <= 2
                && (analyses[index].height as i32 - analyses[other].height as i32).abs() <= 2;
            if !same_size {
                continue;
            }
            if images[index].as_raw() == images[other].as_raw() {
                analyses[index].duplicate_of = Some(other);
                analyses[index]
                    .notes
                    .push(format!("exact duplicate of page {}", other + 1));
                break;
            }
            if analyses[index].similar_to.is_none()
                && hash_distance(hashes[index], hashes[other]) <= 6
                && mean_abs_difference(&images[index], &images[other]) < 2.5
            {
                analyses[index].similar_to = Some(other);
                analyses[index]
                    .notes
                    .push(format!("similar to page {} (not reused)", other + 1));
            }
        }
    }
    analyses
}

pub fn apply_crop(image: &RgbImage, analysis: &PageAnalysis) -> RgbImage {
    let Some(rect) = analysis.crop else {
        return image.clone();
    };
    let x = rect.x.min(image.width().saturating_sub(1));
    let y = rect.y.min(image.height().saturating_sub(1));
    let w = rect.w.min(image.width() - x).max(1);
    let h = rect.h.min(image.height() - y).max(1);
    image::imageops::crop_imm(image, x, y, w, h).to_image()
}

pub fn deskew_image(image: &RgbImage, analysis: &PageAnalysis) -> (RgbImage, f32) {
    if analysis.skew_degrees.abs() < 0.6 {
        return (image.clone(), 0.0);
    }
    let background = estimate_background(image).color;
    (
        rotate_rgb(image, analysis.skew_degrees, background),
        analysis.skew_degrees,
    )
}

pub fn validate_page_order(names: &[String]) -> Vec<String> {
    let mut notes = Vec::new();
    let mut numbers = Vec::new();
    for name in names {
        let digits: String = name.chars().filter(|ch| ch.is_ascii_digit()).collect();
        if let Ok(number) = digits.trim_start_matches('0').parse::<u32>() {
            numbers.push(number);
        }
    }
    for window in numbers.windows(2) {
        if window[1] == window[0] {
            notes.push(format!("duplicate page number {}", window[0]));
        }
    }
    notes
}

/// A rectangle in continuous page coordinates (OCR boxes, bubbles, masks).
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct RectF {
    pub x: f32,
    pub y: f32,
    pub w: f32,
    pub h: f32,
}

impl RectF {
    pub fn new(x: f32, y: f32, w: f32, h: f32) -> Self {
        Self { x, y, w, h }
    }

    pub fn from_crop(rect: CropRect) -> Self {
        Self {
            x: rect.x as f32,
            y: rect.y as f32,
            w: rect.w as f32,
            h: rect.h as f32,
        }
    }

    pub fn is_valid(&self) -> bool {
        [self.x, self.y, self.w, self.h]
            .iter()
            .all(|value| value.is_finite())
            && self.w > 0.0
            && self.h > 0.0
    }

    pub fn right(&self) -> f32 {
        self.x + self.w
    }

    pub fn bottom(&self) -> f32 {
        self.y + self.h
    }

    pub fn intersect(&self, other: &RectF) -> Option<RectF> {
        let x = self.x.max(other.x);
        let y = self.y.max(other.y);
        let right = self.right().min(other.right());
        let bottom = self.bottom().min(other.bottom());
        if right <= x || bottom <= y {
            return None;
        }
        Some(RectF::new(x, y, right - x, bottom - y))
    }
}

/// Maps page coordinates through a crop (and an optional uniform resize).
///
/// The editor keeps every entity in original page coordinates; OCR runs on the
/// cropped pixels. Without this transform a crop silently shifts every box, so
/// the mapping is stored next to the analysis and applied explicitly.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct PageTransform {
    pub source: (u32, u32),
    pub output: (u32, u32),
    pub offset: (f32, f32),
    pub scale: f32,
}

impl PageTransform {
    pub fn identity(width: u32, height: u32) -> Self {
        Self {
            source: (width, height),
            output: (width, height),
            offset: (0.0, 0.0),
            scale: 1.0,
        }
    }

    pub fn from_analysis(analysis: &PageAnalysis) -> Self {
        match analysis.crop {
            Some(crop) => Self {
                source: (analysis.width, analysis.height),
                output: (crop.w.max(1), crop.h.max(1)),
                offset: (crop.x as f32, crop.y as f32),
                scale: 1.0,
            },
            None => Self::identity(analysis.width, analysis.height),
        }
    }

    /// Resizes the cropped page to `target_width`; scale follows.
    pub fn with_target_width(mut self, target_width: u32) -> Self {
        if target_width == 0 {
            return self;
        }
        self.scale = target_width as f32 / self.output.0.max(1) as f32;
        self.output.0 = target_width;
        self.output.1 = (self.output.1 as f32 * self.scale).round().max(1.0) as u32;
        self
    }

    /// Cropped pixels -> original page coordinates.
    pub fn to_source(&self, rect: RectF) -> RectF {
        RectF::new(
            self.offset.0 + rect.x / self.scale,
            self.offset.1 + rect.y / self.scale,
            rect.w / self.scale,
            rect.h / self.scale,
        )
    }

    /// Original page coordinates -> cropped pixels, clipped to the output.
    pub fn to_output(&self, rect: RectF) -> Option<RectF> {
        if !rect.is_valid() || self.scale <= 0.0 {
            return None;
        }
        let local = RectF::new(
            (rect.x - self.offset.0) * self.scale,
            (rect.y - self.offset.1) * self.scale,
            rect.w * self.scale,
            rect.h * self.scale,
        );
        local.intersect(&RectF::new(
            0.0,
            0.0,
            self.output.0 as f32,
            self.output.1 as f32,
        ))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn white(width: u32, height: u32) -> RgbImage {
        RgbImage::from_pixel(width, height, Rgb([255, 255, 255]))
    }

    fn black_rect(image: &mut RgbImage, x: u32, y: u32, w: u32, h: u32) {
        for py in y..y + h {
            for px in x..x + w {
                image.put_pixel(px, py, Rgb([10, 10, 10]));
            }
        }
    }

    #[test]
    fn smart_crop_removes_uniform_margins() {
        let mut image = white(200, 300);
        black_rect(&mut image, 40, 50, 120, 200);
        let options = AnalyzeOptions {
            mode: CropMode::Auto,
            ..Default::default()
        };
        let analysis = analyze_page(&image, 3, &options);
        let crop = analysis.crop.expect("margins should be cropped");
        assert!(crop.x <= 40 && crop.y <= 50);
        assert!(crop.x + crop.w >= 160 && crop.y + crop.h >= 250);
        let cropped = apply_crop(&image, &analysis);
        assert!(cropped.width() < image.width());
        assert!(cropped.height() < image.height());
    }

    #[test]
    fn smart_crop_keeps_a_full_bleed_page() {
        let mut image = white(160, 160);
        for y in 0..160 {
            for x in 0..160 {
                let value = ((x * 7 + y * 11) % 255) as u8;
                image.put_pixel(x, y, Rgb([value, value / 2, 255 - value]));
            }
        }
        let analysis = analyze_page(&image, 2, &AnalyzeOptions::default());
        assert!(analysis.crop.is_none());
        assert!(analysis
            .notes
            .iter()
            .any(|note| note.contains("full-bleed")));
    }

    #[test]
    fn smart_crop_does_not_cut_a_white_bubble() {
        let mut image = white(160, 160);
        for y in 0..160 {
            for x in 0..160 {
                let dx = x as f32 - 80.0;
                let dy = y as f32 - 80.0;
                let distance = (dx * dx + dy * dy).sqrt();
                if (38.0..=42.0).contains(&distance) {
                    image.put_pixel(x, y, Rgb([10, 10, 10]));
                }
            }
        }
        let analysis = analyze_page(&image, 4, &AnalyzeOptions::default());
        if let Some(crop) = analysis.crop {
            assert!(
                crop.x <= 42 && crop.y <= 42,
                "bubble outline must stay: {crop:?}"
            );
        }
    }

    #[test]
    fn blank_page_is_detected() {
        let image = white(120, 200);
        let analysis = analyze_page(&image, 0, &AnalyzeOptions::default());
        assert!(analysis.blank);
        assert_eq!(analysis.kind, PageKind::Blank);
        assert!(analysis.crop.is_none());
    }

    #[test]
    fn credits_page_keeps_its_size() {
        let mut image = white(240, 320);
        for line in 0..6 {
            black_rect(&mut image, 70, 90 + line * 18, 100, 6);
        }
        let analysis = analyze_page(&image, 3, &AnalyzeOptions::default());
        assert!(matches!(analysis.kind, PageKind::Credits | PageKind::Title));
        assert!(analysis.crop.is_none());
    }

    #[test]
    fn duplicate_pages_are_reported() {
        let mut first = white(100, 140);
        black_rect(&mut first, 20, 30, 50, 70);
        let images = vec![first.clone(), first];
        let analyses = analyze_pages(&images, &AnalyzeOptions::default());
        assert_eq!(analyses[1].duplicate_of, Some(0));
    }

    #[test]
    fn pages_that_differ_in_small_text_are_not_duplicates() {
        let mut first = white(400, 600);
        black_rect(&mut first, 50, 100, 300, 40);
        let mut second = first.clone();
        black_rect(&mut second, 60, 300, 24, 6);
        let analyses = analyze_pages(&[first, second], &AnalyzeOptions::default());
        assert_eq!(
            analyses[1].duplicate_of, None,
            "a page with different text must not reuse another page's OCR"
        );
    }

    #[test]
    fn deskew_estimate_detects_a_small_rotation() {
        let mut image = white(300, 300);
        for line in 0..8 {
            for x in 40..260 {
                let y = 80 + line * 18;
                image.put_pixel(x, y, Rgb([0, 0, 0]));
            }
        }
        let rotated = rotate_rgb(&image, 2.0, [255, 255, 255]);
        let mask = foreground_mask(&rotated, estimate_background(&rotated));
        let angle = skew_angle(&rotated, &mask);
        assert!(angle.abs() > 0.4, "expected a skew estimate, got {angle}");
    }

    #[test]
    fn page_order_reports_duplicate_numbers() {
        let names = vec![
            "001.jpg".to_string(),
            "002.jpg".to_string(),
            "002.jpg".to_string(),
        ];
        assert!(validate_page_order(&names)
            .iter()
            .any(|note| note.contains("duplicate")));
    }

    #[test]
    fn transform_round_trips_a_cropped_box() {
        let transform = PageTransform {
            source: (800, 1200),
            output: (700, 1100),
            offset: (50.0, 100.0),
            scale: 1.0,
        };
        let source = RectF::new(120.0, 260.0, 200.0, 90.0);
        let output = transform.to_output(source).unwrap();
        assert_eq!(output, RectF::new(70.0, 160.0, 200.0, 90.0));
        assert_eq!(transform.to_source(output), source);
    }

    #[test]
    fn transform_clips_boxes_outside_the_crop() {
        let transform = PageTransform {
            source: (800, 1200),
            output: (700, 1100),
            offset: (50.0, 100.0),
            scale: 1.0,
        };
        assert!(transform
            .to_output(RectF::new(0.0, 0.0, 40.0, 40.0))
            .is_none());
        let clipped = transform
            .to_output(RectF::new(40.0, 90.0, 40.0, 40.0))
            .unwrap();
        assert_eq!(clipped, RectF::new(0.0, 0.0, 30.0, 30.0));
    }

    #[test]
    fn transform_rejects_degenerate_input() {
        let transform = PageTransform::identity(800, 1200);
        assert!(transform
            .to_output(RectF::new(10.0, 10.0, 0.0, 40.0))
            .is_none());
        assert!(transform
            .to_output(RectF::new(f32::NAN, 10.0, 10.0, 10.0))
            .is_none());
        let zero_scale = PageTransform {
            scale: 0.0,
            ..PageTransform::identity(10, 10)
        };
        assert!(zero_scale
            .to_output(RectF::new(0.0, 0.0, 5.0, 5.0))
            .is_none());
    }

    #[test]
    fn transform_handles_resized_pages() {
        let transform = PageTransform {
            source: (1600, 2400),
            output: (700, 1100),
            offset: (100.0, 200.0),
            scale: 1.0,
        }
        .with_target_width(1400);
        assert!((transform.scale - 2.0).abs() < 1e-6);
        let output = transform
            .to_output(RectF::new(150.0, 250.0, 100.0, 50.0))
            .unwrap();
        assert_eq!(output, RectF::new(100.0, 100.0, 200.0, 100.0));
        let back = transform.to_source(output);
        assert!((back.x - 150.0).abs() < 1e-3 && (back.w - 100.0).abs() < 1e-3);
    }

    #[test]
    fn rect_intersection_is_empty_for_disjoint_boxes() {
        let a = RectF::new(0.0, 0.0, 10.0, 10.0);
        let b = RectF::new(20.0, 20.0, 5.0, 5.0);
        assert!(a.intersect(&b).is_none());
        assert_eq!(a.intersect(&a), Some(a));
    }
}
