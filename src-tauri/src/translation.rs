//! Translation prompt construction and independent quality checks.
//!
//! The network call stays in `ai::translate_batch`; this module owns the
//! deterministic parts: the literary instruction, the reviewer instruction and
//! the issue scanner used before an item is allowed into the final image.

use crate::vision::RegionKind;
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum QualityIssue {
    Empty,
    UntranslatedCjk,
    Truncated,
    Fragment,
    TooShort,
    TooLong,
    RepeatedWord,
    SameAsSource,
    MixedPoliteness,
    ReviewerNote,
    OnlyPunctuation,
    OcrNoise,
}

fn has_cjk(text: &str) -> bool {
    text.chars().any(|ch| {
        matches!(
            ch as u32,
            0x3400..=0x4DBF | 0x4E00..=0x9FFF | 0x3040..=0x30FF | 0xAC00..=0xD7AF
        )
    })
}

fn source_has_ellipsis(text: &str) -> bool {
    text.contains("...") || text.contains('…') || text.contains("……")
}

fn ends_with_ellipsis(text: &str) -> bool {
    let trimmed = text.trim_end();
    trimmed.ends_with("...") || trimmed.ends_with('…')
}

fn starts_lowercase(text: &str) -> bool {
    text.trim_start()
        .chars()
        .find(|ch| ch.is_alphabetic())
        .map(|ch| ch.is_lowercase())
        .unwrap_or(false)
}

fn words(text: &str) -> Vec<String> {
    text.split(|ch: char| !ch.is_alphanumeric() && ch != '-')
        .filter(|word| !word.is_empty())
        .map(|word| word.to_lowercase())
        .collect()
}

fn has_mixed_politeness(text: &str) -> bool {
    let lower = text.to_lowercase();
    let formal = ["вы", "вас", "вам", "ваш", "ваша", "ваше", "ваши"]
        .iter()
        .any(|word| {
            lower
                .split(|ch: char| !ch.is_alphabetic())
                .any(|token| token == *word)
        });
    let informal = ["ты", "тебя", "тебе", "твой", "твоя", "твоё", "твои"]
        .iter()
        .any(|word| {
            lower
                .split(|ch: char| !ch.is_alphabetic())
                .any(|token| token == *word)
        });
    formal && informal
}

fn has_ocr_noise(text: &str) -> bool {
    if text.contains('[') || text.contains(']') || text.contains('|') || text.contains('~') {
        return true;
    }
    let chars: Vec<char> = text.chars().filter(|ch| !ch.is_whitespace()).collect();
    let mut run = 1usize;
    for pair in chars.windows(2) {
        if pair[0] == pair[1] && (pair[0].is_alphanumeric()) {
            run += 1;
            if run >= 3 {
                return true;
            }
        } else {
            run = 1;
        }
    }
    // A spaced dash is an OCR separator, not a natural dialogue mark.
    text.contains(" - ") || text.contains("- ") || text.contains(" -")
}

fn ends_with_function_word(text: &str) -> bool {
    let trimmed = text.trim_end_matches(|ch: char| !ch.is_alphabetic());
    let last = trimmed
        .split(|ch: char| !ch.is_alphabetic())
        .filter(|word| !word.is_empty())
        .last()
        .unwrap_or("")
        .to_lowercase();
    matches!(
        last.as_str(),
        "и" | "в"
            | "во"
            | "на"
            | "с"
            | "со"
            | "к"
            | "ко"
            | "о"
            | "об"
            | "от"
            | "до"
            | "из"
            | "за"
            | "по"
            | "у"
            | "не"
            | "ни"
            | "что"
            | "как"
            | "это"
            | "этот"
            | "эта"
            | "уже"
            | "ещё"
            | "еще"
            | "же"
            | "ли"
            | "бы"
            | "или"
            | "а"
            | "но"
    )
}

/// Issues that must be fixed (or explicitly accepted by a reviewer).
fn json_text(value: &serde_json::Value) -> Option<String> {
    match value {
        serde_json::Value::String(text) => Some(text.clone()),
        serde_json::Value::Array(items) => items.iter().find_map(json_text),
        serde_json::Value::Object(map) => map
            .get("text")
            .or_else(|| map.get("translation"))
            .and_then(json_text),
        _ => None,
    }
}

/// Models sometimes wrap a reply in JSON, quotes or a markdown fence. Extract
/// the actual translation before the quality scanner runs.
pub fn clean_model_output(text: &str) -> String {
    let trimmed = text.trim();
    let mut value = trimmed;
    if value.starts_with('[') || value.starts_with('{') {
        if let Ok(parsed) = serde_json::from_str::<serde_json::Value>(value) {
            if let Some(inner) = json_text(&parsed) {
                return inner.trim().to_string();
            }
        }
    }
    if value.starts_with("```") {
        value = value.trim_start_matches("```").trim();
        if let Some(rest) = value.strip_prefix("json") {
            value = rest.trim();
        }
        value = value.trim_end_matches("```").trim();
    }
    for prefix in ["Перевод:", "перевод:", "Вот перевод:", "вот перевод:"]
    {
        if let Some(rest) = value.strip_prefix(prefix) {
            value = rest.trim();
        }
    }
    let value =
        value.trim_matches(|ch| ch == '"' || ch == '«' || ch == '»' || ch == '“' || ch == '”');
    value.trim().to_string()
}

pub fn quality_issues(source: &str, target: &str, max_chars: Option<usize>) -> Vec<QualityIssue> {
    let target = target.trim();
    let mut issues = Vec::new();
    if target.is_empty() {
        issues.push(QualityIssue::Empty);
        return issues;
    }
    if has_cjk(target) {
        issues.push(QualityIssue::UntranslatedCjk);
    }
    if has_ocr_noise(source) {
        issues.push(QualityIssue::OcrNoise);
    }
    if target == source.trim() && has_cjk(source) {
        issues.push(QualityIssue::SameAsSource);
    }
    if target.chars().all(|ch| !ch.is_alphanumeric()) {
        issues.push(QualityIssue::OnlyPunctuation);
    }
    if ends_with_ellipsis(target) && !source_has_ellipsis(source) && source.chars().count() > 6 {
        issues.push(QualityIssue::Truncated);
    }
    if starts_lowercase(target) && source.chars().count() > 4 {
        issues.push(QualityIssue::Fragment);
    }
    let last_token = target
        .trim_end_matches(|ch: char| !ch.is_alphanumeric())
        .split(|ch: char| !ch.is_alphanumeric())
        .filter(|word| !word.is_empty())
        .last()
        .unwrap_or("");
    let no_terminal_punctuation = !target.ends_with('.')
        && !target.ends_with('!')
        && !target.ends_with('?')
        && !target.ends_with('…')
        && !target.ends_with(')');
    let trailing_capital_after_period = {
        let bytes = target.as_bytes();
        let mut found = false;
        for index in 0..bytes.len() {
            if bytes[index] == b'.' {
                let rest = target[index + 1..].trim();
                if !rest.is_empty()
                    && rest
                        .chars()
                        .next()
                        .map(|ch| ch.is_uppercase())
                        .unwrap_or(false)
                    && !rest.ends_with('.')
                    && !rest.ends_with('!')
                    && !rest.ends_with('?')
                {
                    found = true;
                }
            }
        }
        found
    };
    if no_terminal_punctuation
        && (ends_with_function_word(target)
            || trailing_capital_after_period
            || (last_token.chars().count() <= 3
                && !last_token.is_empty()
                && !matches!(last_token, "да" | "нет" | "ну" | "вот")))
    {
        issues.push(QualityIssue::Fragment);
    }
    let source_len = source.chars().filter(|ch| !ch.is_whitespace()).count();
    let target_len = target.chars().filter(|ch| !ch.is_whitespace()).count();
    if source_len > 10 && target_len * 5 < source_len {
        issues.push(QualityIssue::TooShort);
    }
    if let Some(limit) = max_chars {
        if target_len > limit {
            issues.push(QualityIssue::TooLong);
        }
    }
    let lower_words = words(target);
    let mut repeated = false;
    for window in lower_words.windows(3) {
        if window[0] == window[1] && window[1] == window[2] && window[0].len() > 2 {
            repeated = true;
            break;
        }
    }
    if repeated {
        issues.push(QualityIssue::RepeatedWord);
    }
    if has_mixed_politeness(target) {
        issues.push(QualityIssue::MixedPoliteness);
    }
    // A model sometimes wraps the answer in an explanation or a markdown block.
    let lower = target.to_lowercase();
    if lower.starts_with("перевод:")
        || lower.starts_with("вариант")
        || lower.contains("```")
        || lower.starts_with("вот перевод")
    {
        issues.push(QualityIssue::ReviewerNote);
    }
    issues
}

pub fn blocking(issues: &[QualityIssue]) -> bool {
    issues.iter().any(|issue| {
        matches!(
            issue,
            QualityIssue::Empty
                | QualityIssue::UntranslatedCjk
                | QualityIssue::Truncated
                | QualityIssue::Fragment
                | QualityIssue::TooShort
                | QualityIssue::SameAsSource
                | QualityIssue::OnlyPunctuation
                | QualityIssue::ReviewerNote
                | QualityIssue::OcrNoise
        )
    })
}

pub fn kind_label(kind: RegionKind) -> &'static str {
    match kind {
        RegionKind::Speech => "реплика персонажа",
        RegionKind::Thought => "мысль персонажа",
        RegionKind::Narration => "повествование",
        RegionKind::Message => "сообщение/записка",
        RegionKind::Sign => "надпись на фоне",
        RegionKind::Sfx => "звуковой эффект",
        RegionKind::Decoration => "декоративная надпись",
        RegionKind::Watermark => "водяной знак",
        RegionKind::Logo => "логотип",
        RegionKind::Unknown => "неизвестный текст",
    }
}

pub fn build_instructions(
    kind: RegionKind,
    speaker: Option<&str>,
    glossary: &[(String, String)],
) -> String {
    let mut text = String::from(
        "Переведи текст китайской/японской/корейской манги на естественный литературный русский. \
         Переводи реплику целиком, не обрывай предложение и не добавляй многоточие, если его нет \
         в оригинале. Не оставляй иероглифы: имена транслитерируй кириллицей. Сохраняй смысл, \
         эмоцию и характер персонажа. Не добавляй пояснений, кавычек и вариантов перевода: \
         верни только готовую реплику.",
    );
    text.push_str(&format!("\nТип текста: {}.", kind_label(kind)));
    if let Some(speaker) = speaker {
        text.push_str(&format!("\nГоворящий: {speaker}."));
    }
    if !glossary.is_empty() {
        text.push_str("\nГлоссарий (обязательные соответствия):");
        for (source, target) in glossary.iter().take(32) {
            text.push_str(&format!("\n- {source} → {target}"));
        }
    }
    text
}

pub fn review_instructions() -> &'static str {
    "Ты независимый редактор русского перевода манги. Сравни исходник и черновик. \
     Проверь смысл, грамматику, естественность, род/число, обращение (ты/вы), \
     терминологию и полноту. Если черновик хорош — верни его без изменений. \
     Если есть ошибка — верни только исправленную русскую реплику, без пояснений, \
     без кавычек, без иероглифов и без списка замечаний."
}

pub fn review_context(
    source: &str,
    draft: &str,
    scene_context: &str,
    glossary: &[(String, String)],
) -> String {
    let mut context = format!("Исходник: {source}\nЧерновик: {draft}");
    if !scene_context.trim().is_empty() {
        context.push_str(&format!("\nСцена: {scene_context}"));
    }
    if !glossary.is_empty() {
        context.push_str("\nГлоссарий:");
        for (source, target) in glossary.iter().take(32) {
            context.push_str(&format!("\n- {source} → {target}"));
        }
    }
    context
}

/// A compact rewrite hint used when the lettering box is too small.
pub fn compact_hint(target: &str, max_chars: usize) -> String {
    let current = target.chars().count();
    format!(
        "Перевод не помещается в облачко ({current} символов, доступно около {max_chars}). \
         Сократи формулировку, сохранив смысл, без потери важных деталей и без иероглифов."
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn cjk_and_same_as_source_are_blocking() {
        let issues = quality_issues("你好", "你好", None);
        assert!(issues.contains(&QualityIssue::UntranslatedCjk));
        assert!(issues.contains(&QualityIssue::SameAsSource));
        assert!(blocking(&issues));
    }

    #[test]
    fn truncated_and_fragment_are_detected() {
        let issues = quality_issues("他说明天会来。", "завтра...", None);
        assert!(issues.contains(&QualityIssue::Truncated));
        assert!(issues.contains(&QualityIssue::Fragment));
    }

    #[test]
    fn mixed_politeness_is_detected() {
        let issues = quality_issues("你来了。", "Вы пришли, а ты остался.", None);
        assert!(issues.contains(&QualityIssue::MixedPoliteness));
    }

    #[test]
    fn clean_translation_has_no_blockers() {
        let issues = quality_issues("你来了。", "Ты пришёл.", None);
        assert!(!blocking(&issues), "{issues:?}");
    }

    #[test]
    fn ocr_noise_and_trailing_fragment_are_blocking() {
        let noise = quality_issues("人和- 人 [一一人医饱吧。", "Люди и человечество.", None);
        assert!(noise.contains(&QualityIssue::OcrNoise));
        let fragment = quality_issues("他们不是这", "Они не из эт", None);
        assert!(fragment.contains(&QualityIssue::Fragment));
        assert!(blocking(&fragment));
    }

    #[test]
    fn complete_sentence_is_not_fragment() {
        let issues = quality_issues("你来了。", "Ты пришёл.", None);
        assert!(!issues.contains(&QualityIssue::Fragment));
    }

    #[test]
    fn instructions_include_glossary_and_speaker() {
        let text = build_instructions(
            RegionKind::Speech,
            Some("А Чэн"),
            &[("阿城".into(), "А Чэн".into())],
        );
        assert!(text.contains("А Чэн"));
        assert!(text.contains("阿城 → А Чэн"));
        assert!(text.contains("реплика персонажа"));
    }
}
