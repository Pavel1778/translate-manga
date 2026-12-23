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

/// Final state of the cleaning pass per region.
///
/// A region that was erased and then restored from the original counts as
/// `rolled_back`, never as `succeeded`: the score must describe the pixels that
/// ended up in the output, not the intent of the cleaner.
#[derive(Debug, Clone, Copy, Serialize, Deserialize, Default, PartialEq, Eq)]
pub struct CleaningStats {
    pub attempted: usize,
    pub succeeded: usize,
    pub incomplete: usize,
    pub rejected: usize,
    pub rolled_back: usize,
}

impl CleaningStats {
    /// Regions that were erased and kept erased.
    pub fn effective(&self) -> usize {
        self.succeeded
    }

    fn unfinished(&self) -> usize {
        self.incomplete + self.rejected + self.rolled_back
    }

    fn denominator(&self) -> usize {
        self.attempted.max(self.succeeded + self.unfinished())
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct ChapterQa {
    pub pages: Vec<PageQa>,
    pub regions: Vec<RegionQa>,
    pub translated: usize,
    pub rendered: usize,
    pub skipped: usize,
    pub untranslated_cjk: usize,
    pub truncated: usize,
    pub fragment: usize,
    pub missing_glyphs: usize,
    pub overflow: usize,
    pub lettering_skipped: usize,
    pub cleaning: CleaningStats,
    pub cleaning_rejected: usize,
    /// OCR regions kept for review but not translated (single-glyph noise).
    pub ocr_fragments: usize,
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
        cleaning: CleaningStats,
        missing_glyphs: usize,
        order_notes: Vec<String>,
    ) -> Self {
        let mut qa = Self {
            pages,
            regions,
            cleaning,
            cleaning_rejected: cleaning.rejected,
            missing_glyphs,
            order_notes,
            ..Default::default()
        };
        for region in &qa.regions {
            let translated = !region.translation.trim().is_empty();
            if translated {
                qa.translated += 1;
                if region.fits {
                    qa.rendered += 1;
                } else {
                    qa.overflow += 1;
                }
            } else {
                qa.skipped += 1;
                qa.lettering_skipped += 1;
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
        let cleaning_denominator = self.cleaning.denominator();
        let cleaning = if cleaning_denominator == 0 {
            1.0
        } else {
            self.cleaning.succeeded as f32 / cleaning_denominator as f32
        };
        self.scores.insert(
            "cleaning".into(),
            Score {
                score: cleaning.clamp(0.0, 1.0),
                basis: if cleaning_denominator == 0 {
                    "0 regions needed cleaning".to_string()
                } else {
                    format!(
                        "{} of {} regions cleaned and kept; {} rolled back to original, {} rejected, {} incomplete",
                        self.cleaning.succeeded,
                        cleaning_denominator,
                        self.cleaning.rolled_back,
                        self.cleaning.rejected,
                        self.cleaning.incomplete
                    )
                },
            },
        );
        let lettering = if self.translated == 0 {
            0.0
        } else {
            self.rendered as f32 / self.translated as f32
        };
        self.scores.insert(
            "lettering".into(),
            Score {
                score: lettering.clamp(0.0, 1.0),
                basis: format!(
                    "{} of {} translated regions lettered without overflow; {} overflow, {} skipped (no translation), {} missing glyphs",
                    self.rendered,
                    self.translated,
                    self.overflow,
                    self.lettering_skipped,
                    self.missing_glyphs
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
        if self.cleaning.rejected > 0 {
            self.problems.push(format!(
                "{} cleaning boxes need manual review",
                self.cleaning.rejected
            ));
        }
        if self.cleaning.rolled_back > 0 {
            self.problems.push(format!(
                "{} cleaning boxes were rolled back to the original pixels",
                self.cleaning.rolled_back
            ));
        }
        if self.cleaning.incomplete > 0 {
            self.problems.push(format!(
                "{} regions were not fully cleaned",
                self.cleaning.incomplete
            ));
        }
        if self.rendered < self.translated {
            self.problems.push(format!(
                "{} translated regions were not lettered",
                self.translated - self.rendered
            ));
        }
        if !self.order_notes.is_empty() {
            self.problems
                .push(format!("page order: {}", self.order_notes.join("; ")));
        }
    }

    /// Fragments are reported, never silently dropped, and never translated.
    pub fn with_ocr_fragments(mut self, count: usize) -> Self {
        self.ocr_fragments = count;
        if count > 0 {
            self.problems.push(format!(
                "{count} OCR fragments need review (kept, not translated)"
            ));
        }
        self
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

    fn page(regions: usize, translated: usize) -> PageQa {
        PageQa {
            page: 0,
            width: 100,
            height: 100,
            kind: PageKind::Content,
            blank: false,
            crop: None,
            duplicate_of: None,
            regions,
            translated,
        }
    }

    #[test]
    fn cjk_issue_lowers_translation_score() {
        let regions = vec![region("a", vec![QualityIssue::UntranslatedCjk], true)];
        let qa = ChapterQa::from_parts(
            vec![page(1, 1)],
            regions,
            CleaningStats::default(),
            0,
            vec![],
        );
        assert!(qa.blocking());
        assert!(qa.scores["translation"].score < 1.0);
        assert!(qa.scores["translation"].basis.contains("untranslated"));
    }

    #[test]
    fn clean_chapter_has_no_blockers() {
        let qa = ChapterQa::from_parts(
            vec![page(1, 1)],
            vec![region("a", vec![], true)],
            CleaningStats::default(),
            0,
            vec![],
        );
        assert!(!qa.blocking());
        assert!(qa.problems.is_empty());
    }

    #[test]
    fn rolled_back_cleaning_never_scores_one() {
        let stats = CleaningStats {
            attempted: 10,
            succeeded: 7,
            incomplete: 0,
            rejected: 0,
            rolled_back: 3,
        };
        let qa = ChapterQa::from_parts(
            vec![page(1, 1)],
            vec![region("a", vec![], true)],
            stats,
            0,
            vec![],
        );
        assert!((qa.scores["cleaning"].score - 0.7).abs() < 1e-6);
        assert!(qa.scores["cleaning"].basis.contains("rolled back"));
        assert!(qa
            .problems
            .iter()
            .any(|problem| problem.contains("rolled back")));
    }

    #[test]
    fn untranslated_regions_are_not_reported_as_overflow() {
        let regions = vec![
            region("a", vec![], true),
            RegionQa {
                translation: String::new(),
                fits: false,
                ..region("b", vec![], false)
            },
        ];
        let qa = ChapterQa::from_parts(
            vec![page(2, 1)],
            regions,
            CleaningStats::default(),
            0,
            vec![],
        );
        assert_eq!(qa.translated, 1);
        assert_eq!(qa.rendered, 1);
        assert_eq!(qa.skipped, 1);
        assert_eq!(qa.lettering_skipped, 1);
        assert_eq!(qa.overflow, 0);
        assert!((qa.scores["lettering"].score - 1.0).abs() < 1e-6);
        assert!(qa.scores["lettering"].basis.contains("skipped"));
    }

    #[test]
    fn nothing_translated_means_zero_lettering_score() {
        let qa = ChapterQa::from_parts(
            vec![page(1, 0)],
            vec![region("a", vec![], false)],
            CleaningStats::default(),
            0,
            vec![],
        );
        assert_eq!(qa.scores["lettering"].score, 0.0);
        assert_eq!(qa.scores["cleaning"].score, 1.0);
        assert!(qa.scores["cleaning"].basis.contains("0 regions"));
    }

    #[test]
    fn fragments_are_reported_not_dropped() {
        let qa = ChapterQa::from_parts(
            vec![page(1, 1)],
            vec![region("a", vec![], true)],
            CleaningStats::default(),
            0,
            vec![],
        )
        .with_ocr_fragments(3);
        assert_eq!(qa.ocr_fragments, 3);
        assert!(qa
            .problems
            .iter()
            .any(|problem| problem.contains("OCR fragments")));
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
