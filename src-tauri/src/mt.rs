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

/// Split `text` into chunks no longer than `limit` bytes, breaking on blank
/// lines first and on sentence ends when a single paragraph is too long. Chunk
/// boundaries never split a UTF-8 character.
pub fn chunk_text(text: &str, limit: usize) -> Vec<String> {
    if text.trim().is_empty() {
        return Vec::new();
    }
    if text.chars().count() <= limit {
        return vec![text.to_string()];
    }
    let mut chunks = Vec::new();
    let mut current = String::new();
    for paragraph in text.split("\n\n") {
        let candidate = if current.is_empty() {
            paragraph.to_string()
        } else {
            format!("{current}\n\n{paragraph}")
        };
        if candidate.chars().count() <= limit {
            current = candidate;
            continue;
        }
        if !current.is_empty() {
            chunks.push(std::mem::take(&mut current));
        }
        if paragraph.chars().count() <= limit {
            current = paragraph.to_string();
            continue;
        }
        // A single paragraph longer than the limit: cut on sentence ends.
        let mut piece = String::new();
        for sentence in
            paragraph.split_inclusive(['.', '!', '?', '\u{3002}', '\u{ff01}', '\u{ff1f}'])
        {
            if piece.chars().count() + sentence.chars().count() > limit && !piece.is_empty() {
                chunks.push(std::mem::take(&mut piece));
            }
            if sentence.chars().count() > limit {
                // Hard cut, keeping characters whole.
                let mut buffer = String::new();
                for ch in sentence.chars() {
                    if buffer.chars().count() == limit {
                        chunks.push(std::mem::take(&mut buffer));
                    }
                    buffer.push(ch);
                }
                piece = buffer;
            } else {
                piece.push_str(sentence);
            }
        }
        if !piece.is_empty() {
            current = piece;
        }
    }
    if !current.is_empty() {
        chunks.push(current);
    }
    chunks
}

fn endpoint_or_default(endpoint: &str, fallback: &str) -> String {
    let trimmed = endpoint.trim().trim_end_matches('/');
    if trimmed.is_empty() {
        fallback.to_string()
    } else {
        trimmed.to_string()
    }
}

async fn translate_libretranslate(http: &Client, request: &MtRequest) -> Result<String, String> {
    let base = endpoint_or_default(&request.endpoint, "https://libretranslate.com");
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
        .map_err(|error| format!("LibreTranslate недоступен: {error}"))?;
    let status = response.status();
    let text = response.text().await.unwrap_or_default();
    if !status.is_success() {
        return Err(format!(
            "LibreTranslate вернул {status}: {}",
            text.chars().take(300).collect::<String>()
        ));
    }
    let parsed: serde_json::Value = serde_json::from_str(&text)
        .map_err(|error| format!("Некорректный ответ LibreTranslate: {error}"))?;
    parsed
        .get("translatedText")
        .and_then(|value| value.as_str())
        .map(|value| value.to_string())
        .ok_or_else(|| "LibreTranslate не вернул translatedText".to_string())
}

async fn translate_deepl(http: &Client, request: &MtRequest) -> Result<String, String> {
    let key = request
        .api_key
        .as_deref()
        .filter(|key| !key.trim().is_empty())
        .ok_or_else(|| "Для DeepL нужен API-ключ".to_string())?;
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
        .map_err(|error| format!("DeepL недоступен: {error}"))?;
    let status = response.status();
    let text = response.text().await.unwrap_or_default();
    if status.as_u16() == 403 {
        return Err(
            "DeepL отклонил ключ (403). Проверьте ключ и план (free/paid endpoint).".into(),
        );
    }
    if !status.is_success() {
        return Err(format!(
            "DeepL вернул {status}: {}",
            text.chars().take(300).collect::<String>()
        ));
    }
    let parsed: serde_json::Value = serde_json::from_str(&text)
        .map_err(|error| format!("Некорректный ответ DeepL: {error}"))?;
    parsed
        .get("translations")
        .and_then(|value| value.as_array())
        .and_then(|list| list.first())
        .and_then(|entry| entry.get("text"))
        .and_then(|value| value.as_str())
        .map(|value| value.to_string())
        .ok_or_else(|| "DeepL не вернул перевод".to_string())
}

/// Translate text with an explicit client. Long input is chunked to the
/// provider's request limit, translated piece by piece and joined back with the
/// original blank-line separators, so a long manga page still translates.
pub async fn translate_with(http: &Client, request: MtRequest) -> Result<String, String> {
    if request.text.trim().is_empty() {
        return Ok(String::new());
    }
    let limit = match request.provider {
        MtProvider::Libretranslate => LIBRETRANSLATE_CHUNK,
        MtProvider::Deepl => DEEPL_CHUNK,
    };
    let chunks = chunk_text(&request.text, limit);
    if chunks.len() <= 1 {
        return match request.provider {
            MtProvider::Libretranslate => translate_libretranslate(http, &request).await,
            MtProvider::Deepl => translate_deepl(http, &request).await,
        };
    }
    let mut translated = Vec::with_capacity(chunks.len());
    for chunk in chunks {
        let part = MtRequest {
            text: chunk,
            ..request.clone()
        };
        let piece = match part.provider {
            MtProvider::Libretranslate => translate_libretranslate(http, &part).await?,
            MtProvider::Deepl => translate_deepl(http, &part).await?,
        };
        translated.push(piece);
    }
    Ok(translated.join("\n\n"))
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
}
