//! Chapter assembly: one logical chapter space while preserving every original
//! page's coordinates.
//!
//! The chapter is *not* processed as one giant bitmap. `ChapterMap` records the
//! strip offset of each page and converts between chapter-strip coordinates and
//! page-local coordinates, so OCR/layout can stay local while dialogue can be
//! reasoned about across pages.

use image::RgbImage;
use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum PageKind {
    Cover,
    Credits,
    Comic,
    Illustration,
    Unknown,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ReadingDirection {
    LeftToRight,
    RightToLeft,
}

#[derive(Clone, Copy, Debug, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PageStats {
    pub mean_luma: f32,
    pub std_luma: f32,
    pub dark_ratio: f32,
    pub light_ratio: f32,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PageNode {
    pub page_id: usize,
    pub original_index: usize,
    pub width: u32,
    pub height: u32,
    /// Top of this page in the vertical chapter strip.
    pub strip_y: u32,
    pub kind: PageKind,
    pub kind_confidence: f32,
    pub reading_order: usize,
    pub adjacent_prev: Option<usize>,
    pub adjacent_next: Option<usize>,
}

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ChapterMap {
    pub pages: Vec<PageNode>,
    pub strip_width: u32,
    pub strip_height: u32,
    pub reading_direction: ReadingDirection,
}

impl Default for ReadingDirection {
    fn default() -> Self {
        ReadingDirection::LeftToRight
    }
}

/// Basic image statistics used for page classification. Kept image-only so it
/// does not depend on OCR.
pub fn page_stats(image: &RgbImage) -> PageStats {
    let total = (image.width() as u64 * image.height() as u64).max(1);
    let mut sum = 0f64;
    let mut sum_sq = 0f64;
    let mut dark = 0u64;
    let mut light = 0u64;
    for pixel in image.pixels() {
        let luma = 0.299 * pixel[0] as f64 + 0.587 * pixel[1] as f64 + 0.114 * pixel[2] as f64;
        sum += luma;
        sum_sq += luma * luma;
        if luma < 64.0 {
            dark += 1;
        }
        if luma > 220.0 {
            light += 1;
        }
    }
    let mean = sum / total as f64;
    let variance = (sum_sq / total as f64 - mean * mean).max(0.0);
    PageStats {
        mean_luma: mean as f32,
        std_luma: variance.sqrt() as f32,
        dark_ratio: dark as f32 / total as f32,
        light_ratio: light as f32 / total as f32,
    }
}

/// Heuristic page kind. Only used for composition rules (crop/credits), never
/// for dropping content; low confidence stays `Comic`.
pub fn classify_page(original_index: usize, total: usize, stats: &PageStats) -> (PageKind, f32) {
    if total > 4 && original_index == 0 && stats.dark_ratio > 0.15 {
        return (PageKind::Cover, 0.75);
    }
    let mostly_light = stats.light_ratio > 0.72;
    let some_ink = stats.dark_ratio > 0.005 && stats.dark_ratio < 0.22;
    let low_variation = stats.std_luma < 70.0;
    if mostly_light && some_ink && low_variation && original_index < 8 {
        return (PageKind::Credits, 0.6);
    }
    let busy = stats.std_luma > 55.0 && stats.dark_ratio > 0.08;
    if busy && !mostly_light && stats.light_ratio < 0.35 {
        return (PageKind::Illustration, 0.45);
    }
    (PageKind::Comic, 0.5)
}

impl ChapterMap {
    /// Structural validation: unique ids, non-zero sizes, monotonic and
    /// non-overlapping strip ranges, and no arithmetic overflow.
    pub fn validate(&self) -> Result<(), String> {
        if self.pages.is_empty() {
            return Err("chapter has no pages".into());
        }
        let mut seen = std::collections::HashSet::new();
        let mut previous_bottom: u64 = 0;
        for (index, page) in self.pages.iter().enumerate() {
            if page.page_id != index || page.reading_order != index {
                return Err(format!("page {index}: id/order mismatch"));
            }
            if !seen.insert(page.page_id) {
                return Err(format!("page {index}: duplicate page_id"));
            }
            if page.width == 0 || page.height == 0 {
                return Err(format!("page {index}: zero size"));
            }
            let bottom = page.strip_y as u64 + page.height as u64;
            if bottom > u32::MAX as u64 {
                return Err(format!("page {index}: strip range overflows u32"));
            }
            if (page.strip_y as u64) < previous_bottom {
                return Err(format!("page {index}: overlaps the previous page"));
            }
            if (page.strip_y as u64) > previous_bottom {
                return Err(format!(
                    "page {index}: gap of {} px before the page",
                    page.strip_y as u64 - previous_bottom
                ));
            }
            previous_bottom = bottom;
        }
        if self.strip_height < previous_bottom as u32 {
            return Err("strip_height is smaller than the last page".into());
        }
        Ok(())
    }

    pub fn page(&self, page_id: usize) -> Option<&PageNode> {
        self.pages.iter().find(|page| page.page_id == page_id)
    }

    /// Page whose strip range contains `y`.
    pub fn page_at_strip_y(&self, y: f32) -> Option<&PageNode> {
        self.pages
            .iter()
            .find(|page| y >= page.strip_y as f32 && y < (page.strip_y + page.height) as f32)
    }

    /// Chapter-strip y -> (page_id, page-local y). Clamps the local y into the
    /// page so a dialogue box that slightly crosses a cut still maps.
    pub fn chapter_to_page(&self, y: f32) -> Option<(usize, f32)> {
        let page = self.page_at_strip_y(y)?;
        Some((
            page.page_id,
            (y - page.strip_y as f32).clamp(0.0, page.height as f32),
        ))
    }

    /// Page-local y -> chapter-strip y.
    pub fn page_to_chapter(&self, page_id: usize, local_y: f32) -> Option<f32> {
        self.page(page_id)
            .map(|page| page.strip_y as f32 + local_y.clamp(0.0, page.height as f32))
    }

    /// Split a chapter-strip rectangle across the pages it covers. Used to draw
    /// a cross-page logical reply on each original page.
    pub fn split_rect_across_pages(
        &self,
        x: f32,
        y: f32,
        w: f32,
        h: f32,
    ) -> Vec<(usize, (f32, f32, f32, f32))> {
        let mut parts = Vec::new();
        for page in &self.pages {
            let top = page.strip_y as f32;
            let bottom = top + page.height as f32;
            let part_top = y.max(top);
            let part_bottom = (y + h).min(bottom);
            if part_bottom > part_top {
                parts.push((page.page_id, (x, part_top - top, w, part_bottom - part_top)));
            }
        }
        parts
    }
}

/// Build a chapter map from `(original_index, width, height, strip_y)` plus
/// per-page statistics. `pages` is expected in reading order.
pub fn build_chapter_map(
    pages: &[(usize, u32, u32, u32)],
    stats: &[PageStats],
    direction: ReadingDirection,
) -> ChapterMap {
    let total = pages.len();
    let mut nodes = Vec::with_capacity(total);
    for (order, (original_index, width, height, strip_y)) in pages.iter().enumerate() {
        let page_stats = stats.get(order).copied().unwrap_or_default();
        let (kind, kind_confidence) = classify_page(*original_index, total, &page_stats);
        nodes.push(PageNode {
            page_id: order,
            original_index: *original_index,
            width: *width,
            height: *height,
            strip_y: *strip_y,
            kind,
            kind_confidence,
            reading_order: order,
            adjacent_prev: if order > 0 { Some(order - 1) } else { None },
            adjacent_next: if order + 1 < total {
                Some(order + 1)
            } else {
                None
            },
        });
    }
    let strip_width = nodes.iter().map(|page| page.width).max().unwrap_or(0);
    let strip_height = nodes
        .iter()
        .map(|page| page.strip_y.saturating_add(page.height))
        .max()
        .unwrap_or(0);
    ChapterMap {
        pages: nodes,
        strip_width,
        strip_height,
        reading_direction: direction,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn chapter_and_page_coordinates_round_trip() {
        let pages = [(0, 800, 500, 0), (1, 800, 600, 500), (2, 800, 400, 1100)];
        let stats = vec![PageStats::default(); 3];
        let map = build_chapter_map(&pages, &stats, ReadingDirection::LeftToRight);
        let (page, local) = map.chapter_to_page(700.0).unwrap();
        assert_eq!(page, 1);
        assert!((local - 200.0).abs() < 1e-3);
        let strip = map.page_to_chapter(page, local).unwrap();
        assert!((strip - 700.0).abs() < 1e-3);
    }

    #[test]
    fn split_cross_page_rect_maps_to_both_pages() {
        let pages = [(0, 800, 500, 0), (1, 800, 500, 500)];
        let map = build_chapter_map(
            &pages,
            &[PageStats::default(); 2],
            ReadingDirection::LeftToRight,
        );
        let parts = map.split_rect_across_pages(100.0, 450.0, 200.0, 100.0);
        assert_eq!(parts.len(), 2);
        assert_eq!(parts[0].0, 0);
        assert!((parts[0].1 .3 - 50.0).abs() < 1e-3);
        assert_eq!(parts[1].0, 1);
        assert!((parts[1].1 .1 - 0.0).abs() < 1e-3);
    }

    #[test]
    fn light_credits_page_is_classified() {
        let stats = PageStats {
            mean_luma: 245.0,
            std_luma: 20.0,
            dark_ratio: 0.04,
            light_ratio: 0.9,
        };
        let (kind, confidence) = classify_page(2, 85, &stats);
        assert_eq!(kind, PageKind::Credits);
        assert!(confidence > 0.5);
    }

    #[test]
    fn chapter_map_validation_rejects_overlap_and_zero_size() {
        let map = build_chapter_map(
            &[(0, 800, 500, 0), (1, 800, 500, 500)],
            &[PageStats::default(); 2],
            ReadingDirection::LeftToRight,
        );
        assert!(map.validate().is_ok());

        let overlapping = build_chapter_map(
            &[(0, 800, 500, 0), (1, 800, 500, 300)],
            &[PageStats::default(); 2],
            ReadingDirection::LeftToRight,
        );
        assert!(overlapping.validate().is_err());

        let zero = build_chapter_map(
            &[(0, 0, 500, 0)],
            &[PageStats::default(); 1],
            ReadingDirection::LeftToRight,
        );
        assert!(zero.validate().is_err());

        let gap = build_chapter_map(
            &[(0, 800, 500, 0), (1, 800, 500, 700)],
            &[PageStats::default(); 2],
            ReadingDirection::LeftToRight,
        );
        assert!(gap.validate().is_err());
    }

    #[test]
    fn chapter_map_strip_height_saturates_instead_of_overflowing() {
        let map = build_chapter_map(
            &[(0, 800, 500, u32::MAX - 10)],
            &[PageStats::default(); 1],
            ReadingDirection::LeftToRight,
        );
        assert_eq!(map.strip_height, u32::MAX);
        assert!(map.validate().is_err());
    }

    #[test]
    fn page_stats_are_reasonable() {
        let image = RgbImage::from_pixel(10, 10, image::Rgb([255, 255, 255]));
        let stats = page_stats(&image);
        assert!(stats.mean_luma > 250.0);
        assert!(stats.light_ratio > 0.99);
    }
}
