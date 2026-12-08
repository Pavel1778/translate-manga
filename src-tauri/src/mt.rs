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

fn endpoint_or_default(endpoint: &str, fallback: &str) -> String {
    let trimmed = endpoint.trim().trim_end_matches('/');
    if trimmed.is_empty() {
        fallback.to_string()
    } else {
        trimmed.to_string()
    }
}

async fn translate_libretranslate(request: &MtRequest) -> Result<String, String> {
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
    let response = client()?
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

async fn translate_deepl(request: &MtRequest) -> Result<String, String> {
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
    let response = client()?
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

/// Translate one block of text. Long input is split on blank lines so providers
/// stay within their per-request limits.
pub async fn translate(request: MtRequest) -> Result<String, String> {
    if request.text.trim().is_empty() {
        return Ok(String::new());
    }
    match request.provider {
        MtProvider::Libretranslate => translate_libretranslate(&request).await,
        MtProvider::Deepl => translate_deepl(&request).await,
    }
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
