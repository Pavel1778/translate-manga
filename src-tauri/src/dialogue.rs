//! Logical dialogue reconstruction.
//!
//! OCR regions are physical boxes; a reply is a logical unit. This module
//! groups regions of one bubble and joins a sentence that continues on the next
//! page (the page boundary must not cut a line in the translation model).

use crate::glossary::{Glossary, GlossaryKind};
use crate::page_analysis::CropRect;
use crate::vision::RegionKind;
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DialogueRegion {
    pub id: String,
    pub page: usize,
    pub bbox: CropRect,
    pub text: String,
    pub kind: RegionKind,
    pub ocr_confidence: f32,
}

#[derive(Debug, Clone, Copy)]
pub struct PageSpan {
    pub page: usize,
    pub top: u32,
    pub bottom: u32,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DialogueUnit {
    pub id: String,
    pub region_ids: Vec<String>,
    pub page_start: usize,
    pub page_end: usize,
    pub text: String,
    pub kind: RegionKind,
    pub bbox: CropRect,
    pub speaker: Option<String>,
    pub order: usize,
    pub translation: String,
    pub status: String,
}

fn is_cjk(ch: char) -> bool {
    matches!(
        ch as u32,
        0x3400..=0x4DBF | 0x4E00..=0x9FFF | 0x3040..=0x30FF | 0xAC00..=0xD7AF
    )
}

fn join_text(left: &str, right: &str) -> String {
    let left = left.trim_end();
    let right = right.trim_start();
    if left.is_empty() {
        return right.to_string();
    }
    if right.is_empty() {
        return left.to_string();
    }
    let last = left.chars().last().unwrap_or(' ');
    let first = right.chars().next().unwrap_or(' ');
    if is_cjk(last) && is_cjk(first) {
        format!("{left}{right}")
    } else {
        format!("{left} {right}")
    }
}

fn continues_sentence(left: &str, right: &str) -> bool {
    let left = left.trim_end();
    let right = right.trim_start();
    if left.is_empty() || right.is_empty() {
        return false;
    }
    let last = left.chars().last().unwrap_or(' ');
    let first = right.chars().next().unwrap_or(' ');
    matches!(last, '，' | '、' | '…' | '—' | '-' | ',' | ':' | '；' | ';')
        || matches!(first, '，' | '、' | '…' | '。' | ',' | '.' | ')' | '）')
        || (first.is_lowercase() && left.chars().count() > 6)
}

fn horizontal_overlap(left: &CropRect, right: &CropRect) -> f32 {
    let start = left.x.max(right.x);
    let end = (left.x + left.w).min(right.x + right.w);
    (end.saturating_sub(start)) as f32 / left.w.min(right.w).max(1) as f32
}

fn same_page_neighbours(left: &DialogueRegion, right: &DialogueRegion) -> bool {
    if left.page != right.page {
        return false;
    }
    let gap = right.bbox.y as i32 - (left.bbox.y + left.bbox.h) as i32;
    let overlap = {
        let start = left.bbox.x.max(right.bbox.x);
        let end = (left.bbox.x + left.bbox.w).min(right.bbox.x + right.bbox.w);
        (end.saturating_sub(start)) as f32 / left.bbox.w.min(right.bbox.w).max(1) as f32
    };
    // Only the same bubble (overlapping boxes) or two stacked lines of one
    // narrow bubble may be joined. Two side-by-side bubbles must stay separate.
    (overlap > 0.35 || (overlap > 0.75 && gap.abs() <= 10))
        && continues_sentence(&left.text, &right.text)
}

fn cross_page_neighbours(
    left: &DialogueRegion,
    right: &DialogueRegion,
    pages: &[PageSpan],
) -> bool {
    if right.page != left.page + 1 {
        return false;
    }
    let Some(left_page) = pages.iter().find(|page| page.page == left.page) else {
        return false;
    };
    let Some(right_page) = pages.iter().find(|page| page.page == right.page) else {
        return false;
    };
    let at_bottom = left.bbox.y + left.bbox.h >= left_page.bottom.saturating_sub(10);
    let at_top = right.bbox.y <= right_page.top + 10;
    at_bottom && at_top && horizontal_overlap(&left.bbox, &right.bbox) > 0.20
}

fn guess_speaker(text: &str, glossary: &Glossary) -> Option<String> {
    glossary
        .entries
        .iter()
        .filter(|entry| entry.kind == GlossaryKind::Name || entry.kind == GlossaryKind::Address)
        .find(|entry| text.contains(&entry.source))
        .map(|entry| entry.target.clone())
}

/// Builds logical units in reading order. Consecutive regions are joined when
/// they are the same bubble, when the sentence clearly continues, or when a
/// bubble is cut by the page boundary.
pub fn build_units(
    regions: &[DialogueRegion],
    pages: &[PageSpan],
    language: &str,
    glossary: &Glossary,
) -> Vec<DialogueUnit> {
    let mut ordered = regions.to_vec();
    ordered.sort_by(|left, right| {
        left.page.cmp(&right.page).then_with(|| {
            let same_row = (left.bbox.y + left.bbox.h).min(right.bbox.y + right.bbox.h) as f32
                - left.bbox.y.max(right.bbox.y) as f32
                > 0.5 * left.bbox.h.min(right.bbox.h) as f32;
            if same_row {
                if language.starts_with("jpn") {
                    right.bbox.x.cmp(&left.bbox.x)
                } else {
                    left.bbox.x.cmp(&right.bbox.x)
                }
            } else {
                left.bbox.y.cmp(&right.bbox.y)
            }
        })
    });

    let mut units: Vec<DialogueUnit> = Vec::new();
    for region in ordered {
        let merge = units.last().map(|unit| {
            let Some(last_region) = regions.iter().find(|item| {
                unit.region_ids
                    .last()
                    .map(|id| id == &item.id)
                    .unwrap_or(false)
            }) else {
                return false;
            };
            same_page_neighbours(last_region, &region)
                || cross_page_neighbours(last_region, &region, pages)
        });
        if merge == Some(true) {
            let unit = units.last_mut().unwrap();
            unit.text = join_text(&unit.text, &region.text);
            unit.region_ids.push(region.id.clone());
            unit.page_end = region.page;
            let left = unit.bbox.x.min(region.bbox.x);
            let top = unit.bbox.y.min(region.bbox.y);
            let right = (unit.bbox.x + unit.bbox.w).max(region.bbox.x + region.bbox.w);
            let bottom = (unit.bbox.y + unit.bbox.h).max(region.bbox.y + region.bbox.h);
            unit.bbox = CropRect {
                x: left,
                y: top,
                w: right - left,
                h: bottom - top,
            };
            if unit.kind != region.kind {
                unit.kind = RegionKind::Unknown;
            }
        } else {
            units.push(DialogueUnit {
                id: format!("unit-{}", units.len()),
                region_ids: vec![region.id.clone()],
                page_start: region.page,
                page_end: region.page,
                text: region.text.clone(),
                kind: region.kind,
                bbox: region.bbox,
                speaker: guess_speaker(&region.text, glossary),
                order: units.len(),
                translation: String::new(),
                status: "new".into(),
            });
        }
    }
    for (index, unit) in units.iter_mut().enumerate() {
        unit.order = index;
        if unit.speaker.is_none() {
            unit.speaker = guess_speaker(&unit.text, glossary);
        }
    }
    units
}

fn cjk_len(text: &str) -> usize {
    text.chars().filter(|ch| is_cjk(*ch)).count()
}

pub fn text_similarity(left: &str, right: &str) -> f32 {
    let bigrams = |text: &str| -> std::collections::HashSet<String> {
        let chars: Vec<char> = text.chars().filter(|ch| !ch.is_whitespace()).collect();
        chars
            .windows(2)
            .map(|pair| pair.iter().collect::<String>())
            .collect()
    };
    let a = bigrams(left);
    let b = bigrams(right);
    if a.is_empty() || b.is_empty() {
        return 0.0;
    }
    a.intersection(&b).count() as f32 / a.union(&b).count().max(1) as f32
}

fn bbox_overlap(left: &CropRect, right: &CropRect) -> f32 {
    let x0 = left.x.max(right.x);
    let y0 = left.y.max(right.y);
    let x1 = (left.x + left.w).min(right.x + right.w);
    let y1 = (left.y + left.h).min(right.y + right.h);
    if x1 <= x0 || y1 <= y0 {
        return 0.0;
    }
    let inter = (x1 - x0) as u64 * (y1 - y0) as u64;
    inter as f32 / left.area().min(right.area()).max(1) as f32
}

/// Merges/drops duplicate units from overlapping OCR boxes. Two partial reads of
/// one bubble are joined; two reads of the same text keep the longer one.
pub fn dedupe_units(mut units: Vec<DialogueUnit>) -> Vec<DialogueUnit> {
    let mut kept: Vec<DialogueUnit> = Vec::new();
    for unit in units.drain(..) {
        let mut merged = false;
        for existing in kept.iter_mut() {
            let adjacent = existing.page_start == unit.page_start
                || (existing.page_end + 1 >= unit.page_start
                    && unit.page_end + 1 >= existing.page_start);
            if !adjacent || bbox_overlap(&existing.bbox, &unit.bbox) < 0.35 {
                continue;
            }
            let similarity = text_similarity(&existing.text, &unit.text);
            if similarity > 0.55
                || existing.text.contains(&unit.text)
                || unit.text.contains(&existing.text)
            {
                if cjk_len(&unit.text) > cjk_len(&existing.text) {
                    existing.text = unit.text.clone();
                    existing.kind = unit.kind;
                }
                existing.region_ids.extend(unit.region_ids.iter().cloned());
                existing.page_end = existing.page_end.max(unit.page_end);
                merged = true;
                break;
            }
            if bbox_overlap(&existing.bbox, &unit.bbox) > 0.55 {
                existing.text = join_text(&existing.text, &unit.text);
                existing.region_ids.extend(unit.region_ids.iter().cloned());
                existing.page_end = existing.page_end.max(unit.page_end);
                merged = true;
                break;
            }
        }
        if !merged {
            kept.push(unit);
        }
    }
    kept.sort_by_key(|unit| (unit.page_start, unit.order));
    for (index, unit) in kept.iter_mut().enumerate() {
        unit.order = index;
        unit.id = format!("unit-{index}");
    }
    kept
}

/// Compact context for the translator: previous and next units plus speaker.
pub fn unit_context(units: &[DialogueUnit], index: usize) -> String {
    let mut parts = Vec::new();
    if index > 0 {
        parts.push(format!("Предыдущая реплика: {}", units[index - 1].text));
    }
    if index + 1 < units.len() {
        parts.push(format!("Следующая реплика: {}", units[index + 1].text));
    }
    if let Some(speaker) = units.get(index).and_then(|unit| unit.speaker.as_ref()) {
        parts.push(format!("Говорящий: {speaker}"));
    }
    parts.join("\n")
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::glossary::GlossaryEntry;

    fn region(id: &str, page: usize, x: u32, y: u32, text: &str) -> DialogueRegion {
        DialogueRegion {
            id: id.into(),
            page,
            bbox: CropRect {
                x,
                y,
                w: 120,
                h: 50,
            },
            text: text.into(),
            kind: RegionKind::Speech,
            ocr_confidence: 90.0,
        }
    }

    #[test]
    fn cross_page_sentence_is_one_unit() {
        let pages = vec![
            PageSpan {
                page: 0,
                top: 0,
                bottom: 500,
            },
            PageSpan {
                page: 1,
                top: 500,
                bottom: 1000,
            },
        ];
        let regions = vec![
            region("a", 0, 50, 455, "你这么貌美的女孩子，"),
            region("b", 1, 50, 0, "以后出门一定要当心。"),
        ];
        let units = build_units(&regions, &pages, "chi_sim", &Glossary::default());
        assert_eq!(units.len(), 1);
        assert!(units[0].text.contains("以后出门"));
    }

    #[test]
    fn separate_bubbles_stay_separate() {
        let pages = vec![PageSpan {
            page: 0,
            top: 0,
            bottom: 500,
        }];
        let regions = vec![
            region("a", 0, 20, 40, "第一句。"),
            region("b", 0, 300, 40, "第二句。"),
        ];
        let units = build_units(&regions, &pages, "chi_sim", &Glossary::default());
        assert_eq!(units.len(), 2);
    }

    #[test]
    fn glossary_name_becomes_speaker() {
        let mut glossary = Glossary::default();
        glossary
            .upsert(GlossaryEntry {
                source: "阿城".into(),
                target: "А Чэн".into(),
                kind: GlossaryKind::Name,
                locked: true,
                chapter: None,
            })
            .unwrap();
        let pages = vec![PageSpan {
            page: 0,
            top: 0,
            bottom: 500,
        }];
        let regions = vec![region("a", 0, 20, 40, "阿城，你来了。")];
        let units = build_units(&regions, &pages, "chi_sim", &glossary);
        assert_eq!(units[0].speaker.as_deref(), Some("А Чэн"));
    }
}
