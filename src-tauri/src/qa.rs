//! Visual and structural quality assurance for a translated chapter.
//!
//! The report keeps every dimension separate. A chapter is not "good" because a
//! PDF exists: translation issues, missing glyphs, rejected cleaning and page
//! composition each get their own score and their own explanation.

use crate::page_analysis::{CropRect, PageKind};
use crate::translation::QualityIssue;
use image::{Rgb, RgbImage};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct RegionQa {
    pub id: String,
    pub page: usize,
    pub kind: String,
    pub source: String,
    pub translation: String,
    pub issues: Vec<QualityIssue>,
    pub font_size: f32,
    pub detection_confidence: f32,
    pub fits: bool,
    pub cleaned: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PageQa {
    pub page: usize,
    pub width: u32,
    pub height: u32,
    pub kind: PageKind,
    pub blank: bool,
    pub crop: Option<CropRect>,
    pub duplicate_of: Option<usize>,
    pub regions: usize,
    pub translated: usize,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct Score {
    pub score: f32,
    pub basis: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct ChapterQa {
    pub pages: Vec<PageQa>,
    pub regions: Vec<RegionQa>,
    pub translated: usize,
    pub skipped: usize,
    pub untranslated_cjk: usize,
    pub truncated: usize,
    pub fragment: usize,
    pub missing_glyphs: usize,
    pub overflow: usize,
    pub cleaning_rejected: usize,
    pub duplicate_pages: Vec<usize>,
    pub blank_pages: Vec<usize>,
    pub order_notes: Vec<String>,
    pub scores: BTreeMap<String, Score>,
    pub problems: Vec<String>,
}

impl ChapterQa {
    pub fn from_parts(
        pages: Vec<PageQa>,
        regions: Vec<RegionQa>,
        cleaning_rejected: usize,
        missing_glyphs: usize,
        order_notes: Vec<String>,
    ) -> Self {
        let mut qa = Self {
            pages,
            regions,
            cleaning_rejected,
            missing_glyphs,
            order_notes,
            ..Default::default()
        };
        for region in &qa.regions {
            if !region.translation.trim().is_empty() {
                qa.translated += 1;
            } else {
                qa.skipped += 1;
            }
            for issue in &region.issues {
                match issue {
                    QualityIssue::UntranslatedCjk | QualityIssue::SameAsSource => {
                        qa.untranslated_cjk += 1
                    }
                    QualityIssue::Truncated => qa.truncated += 1,
                    QualityIssue::Fragment => qa.fragment += 1,
                    QualityIssue::TooLong => qa.overflow += 1,
                    _ => {}
                }
            }
            if !region.fits {
                qa.overflow += 1;
            }
        }
        qa.duplicate_pages = qa
            .pages
            .iter()
            .filter_map(|page| page.duplicate_of.map(|other| other + 1))
            .collect();
        qa.blank_pages = qa
            .pages
            .iter()
            .filter(|page| page.blank)
            .map(|page| page.page + 1)
            .collect();
        qa.compute_scores();
        qa
    }

    fn compute_scores(&mut self) {
        let text_pages = self
            .pages
            .iter()
            .filter(|page| page.regions > 0)
            .count()
            .max(1);
        let detection = if self.regions.is_empty() {
            0.0
        } else {
            self.regions
                .iter()
                .map(|region| region.detection_confidence.clamp(0.0, 1.0))
                .sum::<f32>()
                / self.regions.len() as f32
        };
        self.scores.insert(
            "detection".into(),
            Score {
                score: detection,
                basis: format!(
                    "{} regions on {} pages with text; mean detection confidence {:.2}; heuristic vision, not a ground-truth detector",
                    self.regions.len(),
                    text_pages,
                    detection
                ),
            },
        );
        let translated_ratio = if self.regions.is_empty() {
            0.0
        } else {
            self.translated as f32 / self.regions.len() as f32
        };
        let clean_translation = if self.regions.is_empty() || self.translated == 0 {
            0.0
        } else {
            (1.0 - (self.untranslated_cjk + self.truncated + self.fragment) as f32
                / self.regions.len() as f32)
                * (self.translated as f32 / self.regions.len() as f32)
        };
        self.scores.insert(
            "translation".into(),
            Score {
                score: (translated_ratio * 0.4 + clean_translation * 0.6).clamp(0.0, 1.0),
                basis: format!(
                    "{} translated, {} untranslated CJK, {} truncated, {} fragments",
                    self.translated, self.untranslated_cjk, self.truncated, self.fragment
                ),
            },
        );
        let cleaning = if self.regions.is_empty() {
            0.0
        } else {
            1.0 - self.cleaning_rejected as f32 / self.regions.len() as f32
        };
        self.scores.insert(
            "cleaning".into(),
            Score {
                score: cleaning.clamp(0.0, 1.0),
                basis: format!(
                    "{} cleaning boxes rejected for manual review",
                    self.cleaning_rejected
                ),
            },
        );
        let lettering = if self.regions.is_empty() {
            0.0
        } else {
            1.0 - self.overflow as f32 / self.regions.len() as f32
        };
        self.scores.insert(
            "lettering".into(),
            Score {
                score: lettering.clamp(0.0, 1.0),
                basis: format!(
                    "{} overflowing items, {} missing glyphs",
                    self.overflow, self.missing_glyphs
                ),
            },
        );
        let order_ok = self.order_notes.is_empty();
        let blank_ratio = if self.pages.is_empty() {
            0.0
        } else {
            self.blank_pages.len() as f32 / self.pages.len() as f32
        };
        self.scores.insert(
            "composition".into(),
            Score {
                score: if order_ok {
                    1.0 - blank_ratio * 0.5
                } else {
                    0.5
                },
                basis: format!(
                    "{} pages, {} blank, {} order notes",
                    self.pages.len(),
                    self.blank_pages.len(),
                    self.order_notes.len()
                ),
            },
        );
        if self.missing_glyphs > 0 {
            self.problems.push(format!(
                "{} characters have no glyph in the selected font",
                self.missing_glyphs
            ));
        }
        if self.untranslated_cjk > 0 {
            self.problems.push(format!(
                "{} regions still contain CJK",
                self.untranslated_cjk
            ));
        }
        if self.skipped > 0 {
            self.problems.push(format!(
                "{} translatable regions have no translation",
                self.skipped
            ));
        }
        if self.truncated > 0 {
            self.problems.push(format!(
                "{} translations end with an ellipsis not present in the source",
                self.truncated
            ));
        }
        if self.fragment > 0 {
            self.problems.push(format!(
                "{} translations start as a fragment",
                self.fragment
            ));
        }
        if self.cleaning_rejected > 0 {
            self.problems.push(format!(
                "{} cleaning boxes need manual review",
                self.cleaning_rejected
            ));
        }
        if !self.order_notes.is_empty() {
            self.problems
                .push(format!("page order: {}", self.order_notes.join("; ")));
        }
    }

    pub fn blocking(&self) -> bool {
        self.missing_glyphs > 0
            || self.untranslated_cjk > 0
            || self.truncated > 0
            || self.fragment > 0
            || !self.order_notes.is_empty()
    }
}

pub fn draw_rect(image: &mut RgbImage, rect: CropRect, color: [u8; 3], thickness: u32) {
    let x0 = rect.x.min(image.width().saturating_sub(1));
    let y0 = rect.y.min(image.height().saturating_sub(1));
    let x1 = (rect.x + rect.w).min(image.width());
    let y1 = (rect.y + rect.h).min(image.height());
    for t in 0..thickness {
        let y = y0 + t;
        if y < image.height() {
            for x in x0..x1 {
                image.put_pixel(x, y, Rgb(color));
            }
        }
        let y = y1.saturating_sub(t + 1);
        if y < image.height() {
            for x in x0..x1 {
                image.put_pixel(x, y, Rgb(color));
            }
        }
        let x = x0 + t;
        if x < image.width() {
            for y in y0..y1 {
                image.put_pixel(x, y, Rgb(color));
            }
        }
        let x = x1.saturating_sub(t + 1);
        if x < image.width() {
            for y in y0..y1 {
                image.put_pixel(x, y, Rgb(color));
            }
        }
    }
}

pub fn mask_preview(mask: &[u8], width: u32, height: u32) -> RgbImage {
    RgbImage::from_fn(width, height, |x, y| {
        let index = (y * width + x) as usize;
        if mask.get(index).copied().unwrap_or(0) != 0 {
            Rgb([255, 40, 40])
        } else {
            Rgb([30, 30, 30])
        }
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn region(id: &str, issues: Vec<QualityIssue>, translated: bool) -> RegionQa {
        RegionQa {
            id: id.into(),
            page: 0,
            kind: "speech".into(),
            source: "你好".into(),
            translation: if translated {
                "Привет".into()
            } else {
                String::new()
            },
            issues,
            font_size: 36.0,
            detection_confidence: 0.9,
            fits: true,
            cleaned: true,
        }
    }

    #[test]
    fn cjk_issue_lowers_translation_score() {
        let pages = vec![PageQa {
            page: 0,
            width: 100,
            height: 100,
            kind: PageKind::Content,
            blank: false,
            crop: None,
            duplicate_of: None,
            regions: 1,
            translated: 1,
        }];
        let regions = vec![region("a", vec![QualityIssue::UntranslatedCjk], true)];
        let qa = ChapterQa::from_parts(pages, regions, 0, 0, vec![]);
        assert!(qa.blocking());
        assert!(qa.scores["translation"].score < 1.0);
        assert!(qa.scores["translation"].basis.contains("untranslated"));
    }

    #[test]
    fn clean_chapter_has_no_blockers() {
        let pages = vec![PageQa {
            page: 0,
            width: 100,
            height: 100,
            kind: PageKind::Content,
            blank: false,
            crop: None,
            duplicate_of: None,
            regions: 1,
            translated: 1,
        }];
        let qa = ChapterQa::from_parts(pages, vec![region("a", vec![], true)], 0, 0, vec![]);
        assert!(!qa.blocking());
        assert!(qa.problems.is_empty());
    }

    #[test]
    fn draw_rect_changes_pixels() {
        let mut image = RgbImage::from_pixel(50, 50, Rgb([0, 0, 0]));
        draw_rect(
            &mut image,
            CropRect {
                x: 10,
                y: 10,
                w: 20,
                h: 20,
            },
            [255, 0, 0],
            2,
        );
        assert_eq!(*image.get_pixel(10, 10), Rgb([255, 0, 0]));
        assert_eq!(*image.get_pixel(0, 0), Rgb([0, 0, 0]));
    }
}
