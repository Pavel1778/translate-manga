//! Manga-specific understanding: classify OCR regions, order them for reading,
//! and link replies split across page boundaries.
//!
//! The classifier is heuristic and image-agnostic by design: it uses geometry,
//! text content and page position, and exposes confidence so the pipeline can
//! send low-confidence bubble-like regions to a second pass instead of silently
//! dropping them. A real bubble/panel detector can override the kind later.

use crate::ocr::OcrRegion;
use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum TextKind {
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

#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct TextClass {
    pub kind: TextKind,
    /// Probability that the region really contains text.
    pub is_text: f32,
    /// Probability that the region is a speech bubble (geometry-based).
    pub is_bubble: f32,
    pub ocr_confidence: f32,
    /// Whether the pipeline should translate this region.
    pub translate: bool,
    pub reason: &'static str,
}

pub fn is_cjk(ch: char) -> bool {
    matches!(ch as u32, 0x4E00..=0x9FFF | 0x3400..=0x4DBF | 0x3040..=0x30FF | 0xAC00..=0xD7AF)
}

fn cjk_count(text: &str) -> usize {
    text.chars().filter(|ch| is_cjk(*ch)).count()
}

fn latin_count(text: &str) -> usize {
    text.chars().filter(|ch| ch.is_ascii_alphabetic()).count()
}

fn has_terminal_punctuation(text: &str) -> bool {
    text.trim_end()
        .chars()
        .last()
        .map(|ch| matches!(ch, '。' | '！' | '？' | '…' | '!' | '?' | '.' | '”' | '»'))
        .unwrap_or(false)
}

fn has_watermark_marker(text: &str) -> bool {
    const MARKERS: [&str; 26] = [
        "包子",
        "漫画",
        "漫畫",
        "汉化",
        "漢化",
        "翻译",
        "翻譯",
        "著作权",
        "著作權",
        "版权",
        "版權",
        "改编",
        "改編",
        "出品",
        "作者",
        "工作室",
        "爱奇艺",
        "iQIYI",
        "BIANYUE",
        "CULTURE",
        "http",
        "www",
        ".com",
        "acloudmerge",
        "cloudmerge",
        "版权所有",
    ];
    let upper = text.to_uppercase();
    MARKERS
        .iter()
        .any(|marker| text.contains(marker) || upper.contains(&marker.to_uppercase()))
}

/// Classify one OCR region. `page_top`/`page_height` are page-local, so the
/// function can tell whether the region touches a page edge.
pub fn classify(region: &OcrRegion, page_top: u32, page_height: u32) -> TextClass {
    let text = region.text.trim();
    let cjk = cjk_count(text);
    let latin = latin_count(text);
    let aspect = if region.h > 0.0 {
        region.w / region.h
    } else {
        1.0
    };
    let local_top = (region.y - page_top as f32).max(0.0);
    let local_bottom = local_top + region.h.max(1.0);
    let near_top = local_top <= page_height as f32 * 0.12;
    let near_bottom = local_bottom >= page_height as f32 * 0.88;
    let near_edge = region.x <= 8.0 || region.w >= 760.0;
    let bubble_like = (0.35..=3.5).contains(&aspect) && region.w >= 30.0 && region.h >= 24.0;

    let base = TextClass {
        kind: TextKind::Unknown,
        is_text: if cjk > 0 { 0.95 } else { 0.4 },
        is_bubble: if bubble_like { 0.65 } else { 0.25 },
        ocr_confidence: region.confidence,
        translate: false,
        reason: "no CJK",
    };
    if text.is_empty() {
        return base;
    }
    if cjk == 0 {
        let kind = if near_top || latin >= 6 {
            TextKind::Logo
        } else {
            TextKind::Decoration
        };
        return TextClass {
            kind,
            translate: false,
            reason: "no CJK",
            ..base
        };
    }
    if has_watermark_marker(text) {
        return TextClass {
            kind: TextKind::Watermark,
            translate: false,
            reason: "watermark/credit marker",
            ..base
        };
    }
    let visible = text.chars().filter(|ch| !ch.is_whitespace()).count().max(1);
    let cjk_ratio = cjk as f32 / visible as f32;
    // Mostly Latin/symbols with a few CJK glyphs is artwork, not dialogue.
    if cjk_ratio < 0.4 && cjk < 6 {
        return TextClass {
            kind: TextKind::Decoration,
            translate: false,
            reason: "low CJK ratio",
            ..base
        };
    }
    if region.confidence < 50.0 && cjk < 4 {
        return TextClass {
            kind: TextKind::Decoration,
            translate: false,
            reason: "low-confidence short region",
            ..base
        };
    }
    // Short symbol-like blobs with extreme aspect are SFX, not dialogue.
    if cjk <= 2 && !has_terminal_punctuation(text) && (aspect > 2.5 || aspect < 0.4) {
        return TextClass {
            kind: TextKind::Sfx,
            translate: false,
            reason: "short symbol blob",
            ..base
        };
    }
    // A wide, unpunctuated line at the very top/bottom is usually narration or
    // a caption box.
    if (near_top || near_bottom) && aspect > 3.0 && !has_terminal_punctuation(text) {
        return TextClass {
            kind: TextKind::Narration,
            translate: true,
            reason: "wide edge caption",
            ..base
        };
    }
    if near_edge && !has_terminal_punctuation(text) && aspect > 2.0 {
        return TextClass {
            kind: TextKind::Sign,
            translate: true,
            reason: "edge sign",
            ..base
        };
    }
    let kind = if text.contains('…') && !has_terminal_punctuation(text) {
        TextKind::Thought
    } else {
        TextKind::Speech
    };
    TextClass {
        kind,
        translate: true,
        reason: "CJK dialogue",
        ..base
    }
}

/// Reading order: page, then top-to-bottom, then left-to-right (Chinese/Korean)
/// or right-to-left (Japanese).
pub fn sort_reading_order(regions: &mut [OcrRegion], right_to_left: bool) {
    regions.sort_by(|left, right| {
        left.page_index
            .cmp(&right.page_index)
            .then((left.y as i32).cmp(&(right.y as i32)))
            .then(if right_to_left {
                (right.x as i32).cmp(&(left.x as i32))
            } else {
                (left.x as i32).cmp(&(right.x as i32))
            })
    });
    for (index, region) in regions.iter_mut().enumerate() {
        region.order = index;
    }
}

/// One logical reply. A reply can own several physical OCR regions when a
/// bubble crosses a page boundary.
#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct LogicalReply {
    pub ids: Vec<String>,
    pub text: String,
    pub x: f32,
    pub y: f32,
    pub w: f32,
    pub h: f32,
    pub page_start: usize,
    pub page_end: usize,
    pub confidence: f32,
}

/// One dialogue unit as the rest of the system sees it: a single reply, its
/// translation, kind, QA state and page span. `region_ids` has more than one
/// entry when the reply continues across a page boundary.
#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct DialogueUnit {
    pub id: String,
    pub region_ids: Vec<String>,
    pub page_start: usize,
    pub page_end: usize,
    pub x: f32,
    pub y: f32,
    pub w: f32,
    pub h: f32,
    pub text: String,
    pub translation: String,
    pub kind: String,
    pub confidence: f32,
    pub cross_page: bool,
    pub qa_flags: Vec<String>,
    pub status: String,
}

impl DialogueUnit {
    /// Build a unit from a linked logical reply. `qa_flags` is filled by the
    /// caller after translation, because QA needs both source and target.
    pub fn from_reply(
        reply: LogicalReply,
        kind: impl Into<String>,
        translation: impl Into<String>,
        status: impl Into<String>,
    ) -> Self {
        Self {
            id: reply.ids.first().cloned().unwrap_or_default(),
            cross_page: reply.ids.len() > 1 || reply.page_start != reply.page_end,
            region_ids: reply.ids,
            page_start: reply.page_start,
            page_end: reply.page_end,
            x: reply.x,
            y: reply.y,
            w: reply.w,
            h: reply.h,
            text: reply.text,
            translation: translation.into(),
            kind: kind.into(),
            confidence: reply.confidence,
            qa_flags: Vec::new(),
            status: status.into(),
        }
    }
}

fn joined_text(first: &str, second: &str) -> String {
    let left = first.trim_end();
    let right = second.trim_start();
    if left.is_empty() {
        return right.to_string();
    }
    if right.is_empty() {
        return left.to_string();
    }
    let left_char = left.chars().last().unwrap();
    let right_char = right.chars().next().unwrap();
    let cjk_boundary = is_cjk(left_char) || is_cjk(right_char);
    if cjk_boundary {
        format!("{left}{right}")
    } else {
        format!("{left} {right}")
    }
}

/// Link replies that continue across a page boundary. A pair is linked only if
/// the first region touches the bottom of its page, the second touches the top
/// of the next page, they overlap horizontally, and at least one side looks
/// unfinished (no terminal punctuation, or starts with an ellipsis).
pub fn link_cross_page(
    regions: Vec<OcrRegion>,
    pages: &[(usize, u32, u32)],
    overlap: f32,
) -> (Vec<LogicalReply>, Vec<String>) {
    let mut sorted = regions;
    sorted.sort_by_key(|region| (region.page_index, region.order));
    let page_bounds = |page_index: usize| -> Option<(u32, u32)> {
        pages
            .iter()
            .find(|(index, _, _)| *index == page_index)
            .map(|(_, top, height)| (*top, *height))
    };
    let mut used = vec![false; sorted.len()];
    let mut merged_away = Vec::new();
    let mut replies = Vec::new();
    for index in 0..sorted.len() {
        if used[index] {
            continue;
        }
        let first = &sorted[index];
        let mut ids = vec![first.id.clone()];
        let mut text = first.text.clone();
        let mut x = first.x;
        let mut y = first.y;
        let mut w = first.w;
        let mut h = first.h;
        let page_start = first.page_index;
        let mut page_end = first.page_index;
        if let Some((top, height)) = page_bounds(first.page_index) {
            let at_bottom = first.y + first.h >= top as f32 + height as f32 - overlap;
            if at_bottom {
                let next_page = first.page_index + 1;
                if let Some((next_top, _)) = page_bounds(next_page) {
                    let mut best: Option<usize> = None;
                    for (other_index, other) in sorted.iter().enumerate() {
                        if used[other_index] || other.page_index != next_page {
                            continue;
                        }
                        let at_top = other.y <= next_top as f32 + overlap;
                        let horizontal_overlap =
                            first.x.max(other.x) < (first.x + first.w).min(other.x + other.w);
                        if !at_top || !horizontal_overlap {
                            continue;
                        }
                        let unfinished = !has_terminal_punctuation(&first.text)
                            || other.text.trim_start().starts_with('…')
                            || other.text.trim_start().starts_with("...");
                        if !unfinished {
                            continue;
                        }
                        best = Some(other_index);
                        break;
                    }
                    if let Some(other_index) = best {
                        let other = &sorted[other_index];
                        used[other_index] = true;
                        merged_away.push(other.id.clone());
                        ids.push(other.id.clone());
                        text = joined_text(&text, &other.text);
                        let right = (x + w).max(other.x + other.w);
                        let bottom = (y + h).max(other.y + other.h);
                        x = x.min(other.x);
                        y = y.min(other.y);
                        w = right - x;
                        h = bottom - y;
                        page_end = next_page;
                    }
                }
            }
        }
        used[index] = true;
        replies.push(LogicalReply {
            ids,
            text,
            x,
            y,
            w,
            h,
            page_start,
            page_end,
            confidence: first.confidence,
        });
    }
    (replies, merged_away)
}

/// Quality flags for one translated reply. The pipeline uses these to retry or
/// to mark a region for manual review; it never rewrites silently.
pub fn qa_flags(source: &str, target: &str) -> Vec<&'static str> {
    let mut flags = Vec::new();
    let source_trim = source.trim();
    let target_trim = target.trim();
    if target_trim.is_empty() {
        flags.push("empty");
        return flags;
    }
    if cjk_count(target_trim) > 0 {
        flags.push("untranslated_cjk");
    }
    let source_ellipsis = source_trim.contains("...") || source_trim.contains('…');
    let target_ellipsis = target_trim.ends_with("...") || target_trim.ends_with('…');
    if target_ellipsis && !source_ellipsis {
        flags.push("truncated");
    }
    let first = target_trim.chars().next().unwrap_or(' ');
    if first.is_lowercase() {
        flags.push("fragment");
    }
    let words = target_trim.split_whitespace().count();
    if cjk_count(source_trim) >= 6 && words < 2 {
        flags.push("too_short");
    }
    if target_trim.contains('|') || target_trim.contains('\\') {
        flags.push("ocr_noise");
    }
    let lower = source_trim;
    if (lower.contains("嫁给我") || lower.contains("嫁給")) && !target_trim.contains("замуж")
    {
        flags.push("idiom_miss");
    }
    flags
}

#[cfg(test)]
mod tests {
    use super::*;

    fn region(id: &str, page: usize, text: &str, x: f32, y: f32, w: f32, h: f32) -> OcrRegion {
        OcrRegion {
            id: id.to_string(),
            page_index: page,
            x,
            y,
            w,
            h,
            text: text.to_string(),
            confidence: 80.0,
            language: "chi_sim".to_string(),
            order: 0,
        }
    }

    #[test]
    fn bubble_dialogue_is_translated() {
        let class = classify(
            &region("a", 0, "你好吗？", 100.0, 100.0, 120.0, 80.0),
            0,
            500,
        );
        assert_eq!(class.kind, TextKind::Speech);
        assert!(class.translate);
    }

    #[test]
    fn watermark_is_not_translated() {
        let class = classify(
            &region("a", 0, "本漫画由包子漫画收集整理", 10.0, 400.0, 700.0, 30.0),
            0,
            500,
        );
        assert_eq!(class.kind, TextKind::Watermark);
        assert!(!class.translate);
    }

    #[test]
    fn latin_logo_is_not_translated() {
        let class = classify(
            &region("a", 0, "BIANYUE CULTURE", 10.0, 5.0, 300.0, 40.0),
            0,
            500,
        );
        assert_eq!(class.kind, TextKind::Logo);
        assert!(!class.translate);
    }

    #[test]
    fn short_symbol_is_sfx() {
        let class = classify(&region("a", 0, "一一", 10.0, 200.0, 300.0, 40.0), 0, 500);
        assert_eq!(class.kind, TextKind::Sfx);
        assert!(!class.translate);
    }

    #[test]
    fn reading_order_is_ltr_and_rtl() {
        let mut regions = vec![
            region("a", 0, "左", 10.0, 10.0, 50.0, 50.0),
            region("b", 0, "右", 200.0, 10.0, 50.0, 50.0),
            region("c", 1, "下", 10.0, 300.0, 50.0, 50.0),
        ];
        sort_reading_order(&mut regions, false);
        assert_eq!(regions[0].id, "a");
        assert_eq!(regions[1].id, "b");
        sort_reading_order(&mut regions, true);
        assert_eq!(regions[0].id, "b");
    }

    #[test]
    fn cross_page_reply_is_linked() {
        let regions = vec![
            region("a", 0, "只是……可能要委", 100.0, 450.0, 200.0, 50.0),
            region("b", 1, "屈一下你。", 100.0, 510.0, 200.0, 50.0),
        ];
        let pages = vec![(0usize, 0u32, 500u32), (1usize, 500u32, 500u32)];
        let (replies, merged) = link_cross_page(regions, &pages, 20.0);
        assert_eq!(replies.len(), 1);
        assert_eq!(replies[0].ids, vec!["a", "b"]);
        assert_eq!(replies[0].page_end, 1);
        assert_eq!(merged, vec!["b"]);
        assert!(replies[0].text.contains("委屈"));
    }

    #[test]
    fn finished_sentence_is_not_linked() {
        let regions = vec![
            region("a", 0, "结束了。", 100.0, 450.0, 200.0, 50.0),
            region("b", 1, "新的。", 100.0, 510.0, 200.0, 50.0),
        ];
        let pages = vec![(0usize, 0u32, 500u32), (1usize, 500u32, 500u32)];
        let (replies, _) = link_cross_page(regions, &pages, 20.0);
        assert_eq!(replies.len(), 2);
    }

    #[test]
    fn qa_flags_detect_truncation_and_cjk() {
        let flags = qa_flags("你好吗？", "Как дела?…");
        assert!(flags.contains(&"truncated"));
        let flags = qa_flags("你好吗？", "你好");
        assert!(flags.contains(&"untranslated_cjk"));
        let flags = qa_flags("嫁给我吧", "Выходи за меня");
        assert!(flags.contains(&"idiom_miss"));
    }
    #[test]
    fn dialogue_unit_keeps_the_cross_page_link() {
        let reply = LogicalReply {
            ids: vec!["a".into(), "b".into()],
            text: "продолжение".into(),
            x: 1.0,
            y: 2.0,
            w: 3.0,
            h: 4.0,
            page_start: 5,
            page_end: 6,
            confidence: 90.0,
        };
        let unit = DialogueUnit::from_reply(reply, "Speech", "продолжение", "translated");
        assert!(unit.cross_page);
        assert_eq!(unit.region_ids.len(), 2);
        assert_eq!(unit.page_start, 5);
        assert_eq!(unit.page_end, 6);
        assert_eq!(unit.translation, "продолжение");
    }
}
