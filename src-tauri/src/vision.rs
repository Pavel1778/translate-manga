//! Lightweight manga-vision classification for detected text regions.
//!
//! This is deliberately a heuristic layer on top of the image and OCR, not a
//! second neural network: it decides whether a region is dialogue, narration,
//! a message, a sign, SFX, a watermark or decoration, and whether it should be
//! translated. It is fast on CPU, deterministic and easy to audit.

use crate::page_analysis::CropRect;
use image::{Rgb, RgbImage};
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum RegionKind {
    Speech,
    Thought,
    Narration,
    Message,
    Sign,
    Sfx,
    Decoration,
    Watermark,
    Logo,
    Unknown,
}

impl RegionKind {
    pub fn is_translatable(self) -> bool {
        matches!(
            self,
            Self::Speech | Self::Thought | Self::Narration | Self::Message
        )
    }

    pub fn should_clean(self) -> bool {
        self.is_translatable()
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Classification {
    pub kind: RegionKind,
    pub confidence: f32,
    pub translatable: bool,
    pub reasons: Vec<String>,
}

#[derive(Debug, Clone, Copy)]
pub struct RegionView<'a> {
    pub image: &'a RgbImage,
    pub bbox: CropRect,
    pub text: &'a str,
    pub ocr_confidence: f32,
    pub page_index: usize,
    pub page_count: usize,
    pub language: &'a str,
}

fn luma(pixel: &Rgb<u8>) -> f32 {
    0.299 * pixel[0] as f32 + 0.587 * pixel[1] as f32 + 0.114 * pixel[2] as f32
}

fn saturation(pixel: &Rgb<u8>) -> f32 {
    let max = pixel[0].max(pixel[1]).max(pixel[2]) as f32;
    if max <= 1.0 {
        return 0.0;
    }
    let min = pixel[0].min(pixel[1]).min(pixel[2]) as f32;
    (max - min) / max
}

fn cjk_count(text: &str) -> usize {
    text.chars()
        .filter(|ch| {
            matches!(
                *ch as u32,
                0x3400..=0x4DBF | 0x4E00..=0x9FFF | 0x3040..=0x30FF | 0xAC00..=0xD7AF
            )
        })
        .count()
}

fn watermark_marker(text: &str) -> bool {
    const MARKERS: [&str; 24] = [
        "漫云",
        "雲數據",
        "ACloud",
        "aclou",
        "http",
        "www",
        ".com",
        "包子",
        "漫畫",
        "漫画",
        "汉化",
        "漢化",
        "工作室",
        "版权",
        "版權",
        "著作权",
        "著作權",
        "翻译",
        "翻譯",
        "剧本",
        "主笔",
        "平台编辑",
        "BIANYUE",
        "变月",
    ];
    MARKERS.iter().any(|marker| text.contains(marker))
}

fn bbox_inside(bbox: CropRect, width: u32, height: u32) -> CropRect {
    let x = bbox.x.min(width.saturating_sub(1));
    let y = bbox.y.min(height.saturating_sub(1));
    let w = bbox.w.min(width - x).max(1);
    let h = bbox.h.min(height - y).max(1);
    CropRect { x, y, w, h }
}

fn visual_stats(image: &RgbImage, bbox: CropRect) -> (f32, f32, f32, f32) {
    let bbox = bbox_inside(bbox, image.width(), image.height());
    let mut light = 0u32;
    let mut dark = 0u32;
    let mut saturated = 0u32;
    let mut total = 0u32;
    for y in bbox.y..bbox.y + bbox.h {
        for x in bbox.x..bbox.x + bbox.w {
            let pixel = image.get_pixel(x, y);
            let value = luma(pixel);
            if value >= 205.0 {
                light += 1;
            }
            if value <= 95.0 {
                dark += 1;
            }
            if saturation(pixel) > 0.35 {
                saturated += 1;
            }
            total += 1;
        }
    }
    let total = total.max(1) as f32;
    (
        light as f32 / total,
        dark as f32 / total,
        saturated as f32 / total,
        bbox.w as f32 / bbox.h.max(1) as f32,
    )
}

fn elliptical_light_fill(image: &RgbImage, bbox: CropRect) -> f32 {
    let bbox = bbox_inside(bbox, image.width(), image.height());
    let cx = bbox.x as f32 + bbox.w as f32 / 2.0;
    let cy = bbox.y as f32 + bbox.h as f32 / 2.0;
    let rx = (bbox.w as f32 / 2.0).max(1.0);
    let ry = (bbox.h as f32 / 2.0).max(1.0);
    let mut inside = 0u32;
    let mut light_inside = 0u32;
    for y in bbox.y..bbox.y + bbox.h {
        for x in bbox.x..bbox.x + bbox.w {
            let nx = (x as f32 - cx) / rx;
            let ny = (y as f32 - cy) / ry;
            if nx * nx + ny * ny <= 1.0 {
                inside += 1;
                if luma(image.get_pixel(x, y)) >= 205.0 {
                    light_inside += 1;
                }
            }
        }
    }
    light_inside as f32 / inside.max(1) as f32
}

/// Classifies a region using its text, OCR confidence, page position and the
/// local image statistics. The rules are intentionally conservative: uncertain
/// regions become `Unknown` and are left for a reviewer rather than erased.
pub fn classify(view: RegionView<'_>) -> Classification {
    let text = view.text.trim();
    let cjk = cjk_count(text);
    let glyphs = text.chars().filter(|ch| !ch.is_whitespace()).count();
    let (light, dark, saturated, aspect) = visual_stats(view.image, view.bbox);
    let ellipse = elliptical_light_fill(view.image, view.bbox);
    let page_area = (view.image.width() as u64 * view.image.height() as u64).max(1);
    let area_fraction = view.bbox.area() as f32 / page_area as f32;
    let near_top = view.bbox.y < view.image.height() / 8;
    let near_bottom = view.bbox.y + view.bbox.h > view.image.height() * 7 / 8;
    let near_edge = near_top || near_bottom;
    let mut reasons = Vec::new();

    if watermark_marker(text) {
        reasons.push("known watermark/credit marker".into());
        return Classification {
            kind: RegionKind::Watermark,
            confidence: 0.98,
            translatable: false,
            reasons,
        };
    }
    if glyphs <= 2 && area_fraction > 0.02 && saturated > 0.25 {
        reasons.push("small colourful icon-like region".into());
        return Classification {
            kind: RegionKind::Logo,
            confidence: 0.62,
            translatable: false,
            reasons,
        };
    }
    let bubble_like = light >= 0.52 && ellipse >= 0.45;
    if bubble_like {
        if ellipse >= 0.70 && text.contains('…') && glyphs <= 24 {
            reasons.push("light elliptical region with a hesitant/question line".into());
            return Classification {
                kind: RegionKind::Thought,
                confidence: 0.48,
                translatable: true,
                reasons,
            };
        }
        if aspect > 1.35 && ellipse < 0.55 && light >= 0.72 {
            reasons.push("light rectangular block".into());
            return Classification {
                kind: RegionKind::Message,
                confidence: 0.58,
                translatable: true,
                reasons,
            };
        }
        reasons.push("light enclosed area with dark strokes".into());
        return Classification {
            kind: RegionKind::Speech,
            confidence: 0.82,
            translatable: true,
            reasons,
        };
    }
    if light >= 0.55 && near_edge && glyphs >= 8 && aspect > 1.2 {
        reasons.push("light block at the page edge with a long line".into());
        return Classification {
            kind: RegionKind::Narration,
            confidence: 0.60,
            translatable: true,
            reasons,
        };
    }
    if cjk <= 6 && glyphs <= 6 && dark + light < 1.1 {
        if view.ocr_confidence >= 70.0 && area_fraction > 0.004 {
            reasons.push("short isolated strokes on artwork".into());
            return Classification {
                kind: RegionKind::Sfx,
                confidence: 0.66,
                translatable: false,
                reasons,
            };
        }
        reasons.push("short low-confidence fragment on artwork".into());
        return Classification {
            kind: RegionKind::Decoration,
            confidence: 0.52,
            translatable: false,
            reasons,
        };
    }
    if cjk >= 2 && area_fraction < 0.10 && (near_edge || light >= 0.35) {
        reasons.push("text on a background element, not a bubble".into());
        return Classification {
            kind: RegionKind::Sign,
            confidence: 0.48,
            translatable: false,
            reasons,
        };
    }
    reasons.push("ambiguous region".into());
    Classification {
        kind: RegionKind::Unknown,
        confidence: 0.30,
        translatable: view.ocr_confidence >= 55.0 && cjk >= 3,
        reasons,
    }
}

/// Detects light speech-bubble candidates: a light connected region enclosed
/// by a dark outline. Pure white panels are also returned, so the caller must
/// OCR the crop and drop empty/very short results. This is a CPU heuristic, not
/// the ML detector from PR #15.
pub fn detect_bubbles(image: &RgbImage) -> Vec<CropRect> {
    let (width, height) = (image.width() as usize, image.height() as usize);
    let count = width * height;
    if count == 0 {
        return Vec::new();
    }
    let mut light = vec![false; count];
    for y in 0..height {
        for x in 0..width {
            light[y * width + x] = luma(image.get_pixel(x as u32, y as u32)) >= 205.0;
        }
    }
    // Close text holes so one bubble is one component.
    let mut closed = light.clone();
    for y in 2..height.saturating_sub(2) {
        for x in 2..width.saturating_sub(2) {
            let mut all = true;
            'window: for dy in -2i32..=2 {
                for dx in -2i32..=2 {
                    if !light[(y as i32 + dy) as usize * width + (x as i32 + dx) as usize] {
                        all = false;
                        break 'window;
                    }
                }
            }
            if all {
                closed[y * width + x] = true;
            }
        }
    }
    let mut visited = vec![false; count];
    let mut stack: Vec<usize> = Vec::new();
    let mut cells: Vec<usize> = Vec::new();
    let page_area = count as u64;
    let mut bubbles: Vec<CropRect> = Vec::new();
    for start in 0..count {
        if !closed[start] || visited[start] {
            continue;
        }
        stack.clear();
        cells.clear();
        stack.push(start);
        visited[start] = true;
        let (mut x0, mut y0, mut x1, mut y1) = (width, height, 0usize, 0usize);
        while let Some(index) = stack.pop() {
            cells.push(index);
            let x = index % width;
            let y = index / width;
            x0 = x0.min(x);
            x1 = x1.max(x);
            y0 = y0.min(y);
            y1 = y1.max(y);
            let mut push = |nx: usize, ny: usize, stack: &mut Vec<usize>| {
                let other = ny * width + nx;
                if closed[other] && !visited[other] {
                    visited[other] = true;
                    stack.push(other);
                }
            };
            if x > 0 {
                push(x - 1, y, &mut stack);
            }
            if x + 1 < width {
                push(x + 1, y, &mut stack);
            }
            if y > 0 {
                push(x, y - 1, &mut stack);
            }
            if y + 1 < height {
                push(x, y + 1, &mut stack);
            }
        }
        let bw = x1 - x0 + 1;
        let bh = y1 - y0 + 1;
        let area = cells.len() as u64;
        if area < page_area / 500 || area > page_area * 2 / 5 {
            continue;
        }
        if bw < 50 || bh < 40 || bw as f32 > width as f32 * 0.92 || bh as f32 > height as f32 * 0.92
        {
            continue;
        }
        let fill = area as f32 / (bw * bh) as f32;
        let aspect = bw as f32 / bh as f32;
        if fill < 0.35 || !(0.2..=5.0).contains(&aspect) {
            continue;
        }
        // Dark outline around the candidate. A cut bubble may touch the edge.
        let mut perimeter = 0u32;
        let mut dark = 0u32;
        for x in x0..=x1 {
            for y in [y0.saturating_sub(2), y1 + 2] {
                if y < height {
                    perimeter += 1;
                    if luma(image.get_pixel(x as u32, y as u32)) < 120.0 {
                        dark += 1;
                    }
                }
            }
        }
        for y in y0..=y1 {
            for x in [x0.saturating_sub(2), x1 + 2] {
                if x < width {
                    perimeter += 1;
                    if luma(image.get_pixel(x as u32, y as u32)) < 120.0 {
                        dark += 1;
                    }
                }
            }
        }
        let touches_edge = x0 == 0 || y0 == 0 || x1 + 1 == width || y1 + 1 == height;
        if !touches_edge && perimeter > 0 && (dark as f32 / perimeter as f32) < 0.08 {
            continue;
        }
        bubbles.push(CropRect {
            x: x0.saturating_sub(2) as u32,
            y: y0.saturating_sub(2) as u32,
            w: (bw + 4).min(width - x0) as u32,
            h: (bh + 4).min(height - y0) as u32,
        });
    }
    // Keep the larger of heavily overlapping candidates.
    bubbles.sort_by_key(|rect| std::cmp::Reverse(rect.area()));
    let mut kept: Vec<CropRect> = Vec::new();
    for rect in bubbles {
        let overlap = kept.iter().any(|other| {
            let x0 = rect.x.max(other.x);
            let y0 = rect.y.max(other.y);
            let x1 = (rect.x + rect.w).min(other.x + other.w);
            let y1 = (rect.y + rect.h).min(other.y + other.h);
            if x1 <= x0 || y1 <= y0 {
                return false;
            }
            let inter = (x1 - x0) as u64 * (y1 - y0) as u64;
            inter as f32 / rect.area().min(other.area()).max(1) as f32 > 0.7
        });
        if !overlap {
            kept.push(rect);
        }
    }
    kept
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct OrderedRegion {
    pub id: String,
    pub page: usize,
    pub bbox: CropRect,
    pub kind: RegionKind,
    pub order: usize,
}

/// Reading order for CJK comics: top-to-bottom, then right-to-left for
/// Japanese and left-to-right for Chinese/Korean. Regions on the same visual
/// row are ordered by x; a row break is a vertical overlap below 50%.
pub fn reading_order(regions: &mut [OrderedRegion], language: &str) {
    let right_to_left = language.starts_with("jpn");
    regions.sort_by(|a, b| {
        let a_center = a.bbox.y as f32 + a.bbox.h as f32 / 2.0;
        let b_center = b.bbox.y as f32 + b.bbox.h as f32 / 2.0;
        let overlap =
            (a.bbox.y + a.bbox.h).min(b.bbox.y + b.bbox.h) as f32 - a.bbox.y.max(b.bbox.y) as f32;
        let same_row = overlap > 0.5 * a.bbox.h.min(b.bbox.h) as f32;
        if same_row {
            if right_to_left {
                b.bbox.x.cmp(&a.bbox.x)
            } else {
                a.bbox.x.cmp(&b.bbox.x)
            }
        } else {
            a_center
                .partial_cmp(&b_center)
                .unwrap_or(std::cmp::Ordering::Equal)
        }
    });
    for (index, region) in regions.iter_mut().enumerate() {
        region.order = index;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn white(width: u32, height: u32) -> RgbImage {
        RgbImage::from_pixel(width, height, Rgb([252, 252, 252]))
    }

    #[test]
    fn white_bubble_with_dark_strokes_is_speech() {
        let mut image = white(200, 120);
        for y in 55..75 {
            for x in 90..130 {
                image.put_pixel(x, y, Rgb([20, 20, 20]));
            }
        }
        let view = RegionView {
            image: &image,
            bbox: CropRect {
                x: 80,
                y: 45,
                w: 60,
                h: 40,
            },
            text: "你好，世界。",
            ocr_confidence: 90.0,
            page_index: 0,
            page_count: 1,
            language: "chi_sim",
        };
        assert_eq!(classify(view).kind, RegionKind::Speech);
    }

    #[test]
    fn known_watermark_is_not_translated() {
        let image = white(200, 200);
        let view = RegionView {
            image: &image,
            bbox: CropRect {
                x: 10,
                y: 180,
                w: 100,
                h: 15,
            },
            text: "ACloudMerge.com",
            ocr_confidence: 95.0,
            page_index: 3,
            page_count: 10,
            language: "chi_sim",
        };
        let result = classify(view);
        assert_eq!(result.kind, RegionKind::Watermark);
        assert!(!result.translatable);
    }

    #[test]
    fn short_sfx_on_artwork_is_not_translated() {
        let mut image = RgbImage::from_pixel(200, 200, Rgb([40, 40, 50]));
        for y in 94..106 {
            for x in 94..106 {
                image.put_pixel(x, y, Rgb([250, 250, 250]));
            }
        }
        let view = RegionView {
            image: &image,
            bbox: CropRect {
                x: 75,
                y: 75,
                w: 50,
                h: 50,
            },
            text: "咚",
            ocr_confidence: 80.0,
            page_index: 1,
            page_count: 10,
            language: "chi_sim",
        };
        assert_eq!(classify(view).kind, RegionKind::Sfx);
    }

    #[test]
    fn bubble_detector_finds_a_white_bubble_with_an_outline() {
        let mut image = RgbImage::from_pixel(200, 160, Rgb([80, 80, 80]));
        for y in 30..130 {
            for x in 40..160 {
                let dx = x as f32 - 100.0;
                let dy = y as f32 - 80.0;
                let distance = (dx * dx + dy * dy).sqrt();
                if distance <= 48.0 {
                    image.put_pixel(x, y, Rgb([252, 252, 252]));
                } else if distance <= 51.0 {
                    image.put_pixel(x, y, Rgb([10, 10, 10]));
                }
            }
        }
        let bubbles = detect_bubbles(&image);
        assert!(!bubbles.is_empty(), "expected a bubble candidate");
        assert!(bubbles[0].w > 60 && bubbles[0].h > 60);
    }

    #[test]
    fn bubble_detector_ignores_a_full_white_page() {
        let image = RgbImage::from_pixel(200, 200, Rgb([255, 255, 255]));
        assert!(detect_bubbles(&image).is_empty());
    }

    #[test]
    fn reading_order_is_right_to_left_for_japanese() {
        let mut regions = vec![
            OrderedRegion {
                id: "left".into(),
                page: 0,
                bbox: CropRect {
                    x: 20,
                    y: 20,
                    w: 60,
                    h: 40,
                },
                kind: RegionKind::Speech,
                order: 0,
            },
            OrderedRegion {
                id: "right".into(),
                page: 0,
                bbox: CropRect {
                    x: 120,
                    y: 20,
                    w: 60,
                    h: 40,
                },
                kind: RegionKind::Speech,
                order: 1,
            },
        ];
        reading_order(&mut regions, "jpn");
        assert_eq!(regions[0].id, "right");
        reading_order(&mut regions, "chi_sim");
        assert_eq!(regions[0].id, "left");
    }
}
