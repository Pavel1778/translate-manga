//! Machine-translation providers that are not LLMs.
//!
//! The editor's main translation path goes through chat models, which is good
//! for manga dialogue but needs a provider, a key and a model. A translator
//! panel also wants a plain "source text → target text" call: LibreTranslate
//! (self-hostable, free) and DeepL (paid, high quality). Both are implemented
//! here without touching the LLM pipeline.

use reqwest::Client;
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "lowercase")]
pub enum MtProvider {
    Libretranslate,
    Deepl,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct MtRequest {
    pub provider: MtProvider,
    /// Base URL, e.g. `https://libretranslate.com` or `https://api-free.deepl.com`.
    pub endpoint: String,
    pub api_key: Option<String>,
    /// ISO code of the source language, `auto` when the provider supports it.
    pub source: String,
    pub target: String,
    pub text: String,
}

/// LibreTranslate language codes differ from ISO-639 for a few languages.
pub fn libretranslate_code(code: &str) -> &str {
    match code {
        "zh" => "zh",
        "pt-BR" => "pt",
        other => other,
    }
}

/// DeepL wants upper-case codes and `ZH` rather than `zh-CN`.
pub fn deepl_code(code: &str) -> String {
    match code {
        "zh" | "zh-CN" | "zh-Hans" => "ZH".to_string(),
        "pt-BR" => "PT-BR".to_string(),
        "en" => "EN".to_string(),
        other => other.to_uppercase(),
    }
}

fn client() -> Result<Client, String> {
    Client::builder()
        .timeout(std::time::Duration::from_secs(60))
        .build()
        .map_err(|error| format!("HTTP-клиент недоступен: {error}"))
}

/// Provider document limits. DeepL rejects requests whose combined text exceeds
/// 128 KiB; LibreTranslate instances commonly reject anything above ~5000 chars.
const LIBRETRANSLATE_CHUNK: usize = 4_000;
const DEEPL_CHUNK: usize = 100_000;

/// One request-sized piece of a longer text.
///
/// `paragraph_break` records that the original text had a blank line before
/// this piece. Chunking must not invent one: a paragraph that was split only
/// because of the provider limit has to be joined back without a blank line,
/// otherwise a single manga bubble becomes two paragraphs in the translation.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TextChunk {
    pub text: String,
    pub paragraph_break: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
struct Unit {
    text: String,
    break_before: bool,
}

/// Cut one over-long paragraph into pieces no longer than `limit` characters.
/// Sentence ends are preferred; a single sentence that is still too long is
/// hard-cut on character boundaries so UTF-8 is never split.
fn split_paragraph(paragraph: &str, limit: usize) -> Vec<String> {
    if paragraph.chars().count() <= limit {
        return vec![paragraph.to_string()];
    }
    let mut pieces = Vec::new();
    for sentence in paragraph.split_inclusive(['.', '!', '?', '\u{3002}', '\u{ff01}', '\u{ff1f}']) {
        if sentence.chars().count() <= limit {
            pieces.push(sentence.to_string());
            continue;
        }
        let mut buffer = String::new();
        for ch in sentence.chars() {
            if buffer.chars().count() == limit {
                pieces.push(std::mem::take(&mut buffer));
            }
            buffer.push(ch);
        }
        if !buffer.is_empty() {
            pieces.push(buffer);
        }
    }
    pieces
}

fn text_units(text: &str, limit: usize) -> Vec<Unit> {
    let mut units = Vec::new();
    for (index, paragraph) in text.split("\n\n").enumerate() {
        let mut first = true;
        for piece in split_paragraph(paragraph, limit) {
            units.push(Unit {
                text: piece,
                break_before: first && index > 0,
            });
            first = false;
        }
    }
    units
}

/// Split `text` into chunks no longer than `limit` characters, breaking on
/// blank lines first and on sentence ends when a single paragraph is too long.
/// Chunk boundaries never split a UTF-8 character.
pub fn chunk_text_with_breaks(text: &str, limit: usize) -> Vec<TextChunk> {
    if text.trim().is_empty() {
        return Vec::new();
    }
    let limit = limit.max(1);
    if text.chars().count() <= limit {
        return vec![TextChunk {
            text: text.to_string(),
            paragraph_break: false,
        }];
    }
    let mut chunks: Vec<TextChunk> = Vec::new();
    let mut current = String::new();
    let mut current_break = false;
    for unit in text_units(text, limit) {
        let separator = if current.is_empty() {
            ""
        } else if unit.break_before {
            "\n\n"
        } else {
            ""
        };
        let candidate_len =
            current.chars().count() + separator.chars().count() + unit.text.chars().count();
        if !current.is_empty() && candidate_len > limit {
            chunks.push(TextChunk {
                text: std::mem::take(&mut current),
                paragraph_break: current_break,
            });
            current_break = unit.break_before;
        } else if current.is_empty() {
            current_break = unit.break_before;
        } else if unit.break_before {
            current.push_str("\n\n");
        }
        current.push_str(&unit.text);
    }
    if !current.is_empty() {
        chunks.push(TextChunk {
            text: current,
            paragraph_break: current_break,
        });
    }
    chunks
}

/// Text-only view of [`chunk_text_with_breaks`].
pub fn chunk_text(text: &str, limit: usize) -> Vec<String> {
    chunk_text_with_breaks(text, limit)
        .into_iter()
        .map(|chunk| chunk.text)
        .collect()
}

/// Join translated pieces back with the separators the source had.
///
/// A blank line is restored only where the source had one. Inside a paragraph
/// a single space is inserted when both sides are space-delimited scripts, and
/// no space when either side is CJK (a space between Chinese characters is
/// wrong and leaks into the translation).
pub fn join_translations(chunks: &[TextChunk], pieces: &[String]) -> String {
    let mut output = String::new();
    for (index, chunk) in chunks.iter().enumerate() {
        let piece = pieces.get(index).map(String::as_str).unwrap_or("").trim();
        if piece.is_empty() {
            continue;
        }
        if !output.is_empty() {
            if chunk.paragraph_break {
                output.push_str("\n\n");
            } else if needs_space_between(&output, piece) {
                output.push(' ');
            }
        }
        output.push_str(piece);
    }
    output
}

fn is_cjk(ch: char) -> bool {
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

fn needs_space_between(previous: &str, next: &str) -> bool {
    let left = previous.chars().last();
    let right = next.chars().next();
    match (left, right) {
        (Some(left), Some(right)) => {
            if left == '\n' {
                return false;
            }
            !(is_cjk_like(left) && is_cjk_like(right))
        }
        _ => false,
    }
}

fn endpoint_or_default(endpoint: &str, fallback: &str) -> String {
    let trimmed = endpoint.trim().trim_end_matches('/');
    if trimmed.is_empty() {
        fallback.to_string()
    } else {
        trimmed.to_string()
    }
}

#[derive(Debug, Clone)]
struct MtFailure {
    message: String,
    retryable: bool,
}

impl MtFailure {
    fn permanent(message: impl Into<String>) -> Self {
        Self {
            message: message.into(),
            retryable: false,
        }
    }

    fn transient(message: impl Into<String>) -> Self {
        Self {
            message: message.into(),
            retryable: true,
        }
    }
}

fn network_failure(provider: &str, error: &reqwest::Error) -> MtFailure {
    if error.is_timeout() {
        MtFailure::transient(format!("{provider} не ответил вовремя: {error}"))
    } else {
        MtFailure::transient(format!("{provider} недоступен: {error}"))
    }
}

async fn translate_libretranslate(http: &Client, request: &MtRequest) -> Result<String, MtFailure> {
    let base = endpoint_or_default(&request.endpoint, "https://libretranslate.com");
    let has_key = request
        .api_key
        .as_deref()
        .map(|key| !key.trim().is_empty())
        .unwrap_or(false);
    // The public instance now answers 400 "get an API key" for anonymous
    // requests. Explain the free alternative instead of showing that opaque
    // provider error.
    if !has_key && base.contains("libretranslate.com") {
        return Err(MtFailure::permanent(
            "Публичный LibreTranslate требует API-ключ. Бесплатный вариант — \
             офлайн-модели в разделе «Переводчик» или свой сервер LibreTranslate.",
        ));
    }
    let source = if request.source.trim().is_empty() || request.source == "auto" {
        "auto".to_string()
    } else {
        libretranslate_code(&request.source).to_string()
    };
    let mut body = serde_json::json!({
        "q": request.text,
        "source": source,
        "target": libretranslate_code(&request.target),
        "format": "text",
    });
    if let Some(key) = request
        .api_key
        .as_ref()
        .filter(|key| !key.trim().is_empty())
    {
        body["api_key"] = serde_json::Value::String(key.clone());
    }
    let response = http
        .post(format!("{base}/translate"))
        .json(&body)
        .send()
        .await
        .map_err(|error| network_failure("LibreTranslate", &error))?;
    let status = response.status();
    let text = response.text().await.unwrap_or_default();
    if !status.is_success() {
        let message = format!(
            "LibreTranslate вернул {status}: {}",
            text.chars().take(300).collect::<String>()
        );
        return Err(if status.as_u16() == 429 || status.is_server_error() {
            MtFailure::transient(message)
        } else {
            MtFailure::permanent(message)
        });
    }
    let parsed: serde_json::Value = serde_json::from_str(&text).map_err(|error| {
        MtFailure::permanent(format!("Некорректный ответ LibreTranslate: {error}"))
    })?;
    parsed
        .get("translatedText")
        .and_then(|value| value.as_str())
        .map(|value| value.to_string())
        .ok_or_else(|| MtFailure::permanent("LibreTranslate не вернул translatedText"))
}

async fn translate_deepl(http: &Client, request: &MtRequest) -> Result<String, MtFailure> {
    let key = request
        .api_key
        .as_deref()
        .filter(|key| !key.trim().is_empty())
        .ok_or_else(|| MtFailure::permanent("Для DeepL нужен API-ключ"))?;
    let base = endpoint_or_default(&request.endpoint, "https://api-free.deepl.com");
    let mut form = vec![
        ("text".to_string(), request.text.clone()),
        ("target_lang".to_string(), deepl_code(&request.target)),
    ];
    let source = deepl_code(&request.source);
    if source != "AUTO" && !request.source.trim().is_empty() {
        form.push(("source_lang".to_string(), source));
    }
    let response = http
        .post(format!("{base}/v2/translate"))
        .header("Authorization", format!("DeepL-Auth-Key {key}"))
        .form(&form)
        .send()
        .await
        .map_err(|error| network_failure("DeepL", &error))?;
    let status = response.status();
    let text = response.text().await.unwrap_or_default();
    if status.as_u16() == 403 {
        return Err(MtFailure::permanent(
            "DeepL отклонил ключ (403). Проверьте ключ и план (free/paid endpoint).",
        ));
    }
    if !status.is_success() {
        let message = format!(
            "DeepL вернул {status}: {}",
            text.chars().take(300).collect::<String>()
        );
        return Err(if status.as_u16() == 429 || status.is_server_error() {
            MtFailure::transient(message)
        } else {
            MtFailure::permanent(message)
        });
    }
    let parsed: serde_json::Value = serde_json::from_str(&text)
        .map_err(|error| MtFailure::permanent(format!("Некорректный ответ DeepL: {error}")))?;
    parsed
        .get("translations")
        .and_then(|value| value.as_array())
        .and_then(|list| list.first())
        .and_then(|entry| entry.get("text"))
        .and_then(|value| value.as_str())
        .map(|value| value.to_string())
        .ok_or_else(|| MtFailure::permanent("DeepL не вернул перевод"))
}

/// Provider calls are retried on rate limits, server errors and network
/// failures. A wrong key or malformed payload is reported immediately: retrying
/// cannot fix it and only delays the error.
const MT_ATTEMPTS: usize = 3;

async fn translate_chunk(http: &Client, request: &MtRequest) -> Result<String, String> {
    let mut last_error = String::new();
    for attempt in 0..MT_ATTEMPTS {
        let result = match request.provider {
            MtProvider::Libretranslate => translate_libretranslate(http, request).await,
            MtProvider::Deepl => translate_deepl(http, request).await,
        };
        match result {
            Ok(text) => return Ok(text),
            Err(failure) => {
                last_error = failure.message;
                if !failure.retryable || attempt + 1 == MT_ATTEMPTS {
                    return Err(last_error);
                }
                tokio::time::sleep(std::time::Duration::from_millis(
                    250u64.saturating_mul(1u64 << attempt.min(4)),
                ))
                .await;
            }
        }
    }
    Err(last_error)
}

/// Translate text with an explicit client. Long input is chunked to the
/// provider's request limit, translated piece by piece and joined back with the
/// original separators, so a long manga page still translates and a paragraph
/// split only by the limit does not gain an invented blank line.
pub async fn translate_with(http: &Client, request: MtRequest) -> Result<String, String> {
    if request.text.trim().is_empty() {
        return Ok(String::new());
    }
    let limit = match request.provider {
        MtProvider::Libretranslate => LIBRETRANSLATE_CHUNK,
        MtProvider::Deepl => DEEPL_CHUNK,
    };
    let chunks = chunk_text_with_breaks(&request.text, limit);
    if chunks.len() <= 1 {
        return translate_chunk(http, &request).await;
    }
    let mut translated = Vec::with_capacity(chunks.len());
    for chunk in &chunks {
        let part = MtRequest {
            text: chunk.text.clone(),
            ..request.clone()
        };
        translated.push(translate_chunk(http, &part).await?);
    }
    Ok(join_translations(&chunks, &translated))
}

/// Translate one block of text using the default client.
pub async fn translate(request: MtRequest) -> Result<String, String> {
    let http = client()?;
    translate_with(&http, request).await
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn libretranslate_codes_are_mapped() {
        assert_eq!(libretranslate_code("zh"), "zh");
        assert_eq!(libretranslate_code("pt-BR"), "pt");
        assert_eq!(libretranslate_code("ru"), "ru");
    }

    #[test]
    fn deepl_codes_are_uppercased_and_normalised() {
        assert_eq!(deepl_code("en"), "EN");
        assert_eq!(deepl_code("zh-CN"), "ZH");
        assert_eq!(deepl_code("pt-BR"), "PT-BR");
        assert_eq!(deepl_code("ja"), "JA");
    }

    #[test]
    fn short_text_is_one_chunk() {
        assert_eq!(chunk_text("Hello", 100), vec!["Hello".to_string()]);
        assert!(chunk_text("   ", 100).is_empty());
    }

    #[test]
    fn long_text_is_split_on_paragraphs_without_loss() {
        let paragraph = "a".repeat(60);
        let text = format!("{paragraph}\n\n{paragraph}\n\n{paragraph}");
        let chunks = chunk_text(&text, 100);
        assert!(chunks.len() >= 2, "expected several chunks, got {chunks:?}");
        for chunk in &chunks {
            assert!(
                chunk.chars().count() <= 100,
                "chunk too long: {}",
                chunk.len()
            );
        }
        // Nothing is dropped: concatenating the chunks keeps every character.
        let joined: String = chunks.join("");
        assert_eq!(joined.chars().filter(|c| *c == 'a').count(), 180);
    }

    #[test]
    fn a_single_huge_paragraph_is_hard_cut_and_keeps_utf8_whole() {
        let text = "Привет, мир! ".repeat(40);
        let chunks = chunk_text(&text, 50);
        assert!(chunks.len() > 1);
        for chunk in &chunks {
            assert!(chunk.chars().count() <= 50);
            // Every chunk is valid UTF-8 by construction.
            assert!(std::str::from_utf8(chunk.as_bytes()).is_ok());
        }
        assert!(chunks.join("").chars().count() >= text.chars().count() - 4);
    }

    #[test]
    fn empty_endpoint_falls_back_to_provider_default() {
        assert_eq!(
            endpoint_or_default("   ", "https://api-free.deepl.com"),
            "https://api-free.deepl.com"
        );
        assert_eq!(
            endpoint_or_default("https://deepl.example/api/", "x"),
            "https://deepl.example/api"
        );
    }

    #[test]
    fn chunks_inside_one_paragraph_do_not_gain_a_blank_line() {
        // One paragraph, longer than the limit: every piece after the first
        // must be marked as a continuation, not as a new paragraph.
        let text = "Слово ".repeat(40);
        let chunks = chunk_text_with_breaks(&text, 50);
        assert!(chunks.len() > 1);
        assert!(!chunks[0].paragraph_break);
        assert!(
            chunks.iter().skip(1).all(|chunk| !chunk.paragraph_break),
            "no chunk may invent a paragraph break: {chunks:?}"
        );
        for chunk in &chunks {
            assert!(chunk.text.chars().count() <= 50);
        }
    }

    #[test]
    fn paragraph_breaks_are_preserved_across_chunks() {
        let first = "a".repeat(60);
        let second = "b".repeat(60);
        let text = format!("{first}\n\n{second}");
        let chunks = chunk_text_with_breaks(&text, 70);
        assert_eq!(chunks.len(), 2, "{chunks:?}");
        assert!(
            chunks[1].paragraph_break,
            "second paragraph keeps its break"
        );
        assert!(chunks[1].text.starts_with('b'));
    }

    #[test]
    fn join_translations_restores_a_space_inside_a_paragraph() {
        let chunks = vec![
            TextChunk {
                text: "Hello.".into(),
                paragraph_break: false,
            },
            TextChunk {
                text: "World.".into(),
                paragraph_break: false,
            },
        ];
        let joined = join_translations(&chunks, &["Привет.".to_string(), "Мир.".to_string()]);
        assert_eq!(joined, "Привет. Мир.");
    }

    #[test]
    fn join_translations_restores_a_blank_line_between_paragraphs() {
        let chunks = vec![
            TextChunk {
                text: "Hello.".into(),
                paragraph_break: false,
            },
            TextChunk {
                text: "World.".into(),
                paragraph_break: true,
            },
        ];
        let joined = join_translations(&chunks, &["Привет.".into(), "Мир.".into()]);
        assert_eq!(joined, "Привет.\n\nМир.");
    }

    #[test]
    fn join_translations_never_inserts_spaces_between_cjk() {
        let chunks = vec![
            TextChunk {
                text: "你好。".into(),
                paragraph_break: false,
            },
            TextChunk {
                text: "世界。".into(),
                paragraph_break: false,
            },
        ];
        let joined = join_translations(&chunks, &["你好。".into(), "世界。".into()]);
        assert_eq!(joined, "你好。世界。");
    }

    #[test]
    fn cjk_and_latin_keep_a_separating_space() {
        let chunks = vec![
            TextChunk {
                text: "漫画".into(),
                paragraph_break: false,
            },
            TextChunk {
                text: "Studio".into(),
                paragraph_break: false,
            },
        ];
        let joined = join_translations(&chunks, &["漫画".into(), "Studio".into()]);
        assert_eq!(joined, "漫画 Studio");
    }
}
