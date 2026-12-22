use crate::ai_settings::ProviderConfig;
use crate::secrets;
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use std::time::Duration;

const ANTHROPIC_VERSION: &str = "2023-06-01";

#[derive(Serialize, Deserialize, Clone, Debug, Default)]
pub struct ChatOutcome {
    pub content: String,
    pub tool_calls: Vec<Value>,
}

fn client(timeout_secs: u64) -> Result<reqwest::Client, String> {
    reqwest::Client::builder()
        .timeout(Duration::from_secs(timeout_secs))
        .build()
        .map_err(|error| format!("Не удалось создать HTTP-клиент: {error}"))
}

fn base_url(provider: &ProviderConfig) -> String {
    provider.base_url.trim().trim_end_matches('/').to_string()
}

fn openai_base(provider: &ProviderConfig) -> String {
    let base = base_url(provider);
    if base.ends_with("/v1") {
        base
    } else {
        format!("{base}/v1")
    }
}

fn anthropic_base(provider: &ProviderConfig) -> String {
    let base = base_url(provider);
    if base.ends_with("/v1") {
        base
    } else {
        format!("{base}/v1")
    }
}

fn gemini_base(provider: &ProviderConfig) -> String {
    let base = base_url(provider);
    if base.ends_with("/v1beta") || base.ends_with("/v1") {
        base
    } else {
        format!("{base}/v1beta")
    }
}

fn resolve_key(provider: &ProviderConfig, explicit: Option<&str>) -> Option<String> {
    explicit
        .map(str::trim)
        .filter(|value| !value.is_empty())
        .map(str::to_string)
        .or_else(|| secrets::get(&provider.id).ok().flatten())
}

fn require_model(provider: &ProviderConfig) -> Result<(), String> {
    if provider.model.trim().is_empty() {
        return Err(format!(
            "Для провайдера {} не выбрана модель. Откройте «Настройки ИИ».",
            provider.name
        ));
    }
    Ok(())
}

fn require_key(provider: &ProviderConfig, key: Option<&String>) -> Result<(), String> {
    if provider.kind != "ollama" && key.is_none() {
        return Err(format!(
            "Для {} не задан API-ключ. Откройте «Настройки ИИ» и сохраните ключ.",
            provider.name
        ));
    }
    Ok(())
}

pub(crate) fn redact_secrets(text: &str) -> String {
    const MARKERS: &[&str] = &["gsk_", "sk-", "AIza", "xoxb-", "ghp_", "github_pat_"];
    let mut output = String::with_capacity(text.len());
    let mut index = 0;
    while index < text.len() {
        let rest = &text[index..];
        if let Some(marker) = MARKERS.iter().find(|marker| rest.starts_with(**marker)) {
            output.push_str(marker);
            index += marker.len();
            while index < text.len() {
                let character = text[index..].chars().next().unwrap_or(' ');
                if character.is_whitespace() || "\"'`,;)}]".contains(character) {
                    break;
                }
                index += character.len_utf8();
            }
            output.push_str("***");
            continue;
        }
        let character = rest.chars().next().unwrap_or(' ');
        output.push(character);
        index += character.len_utf8();
    }
    output
}

fn http_error(status: reqwest::StatusCode, body: &str) -> String {
    let code = status.as_u16();
    let detail: String = redact_secrets(body).chars().take(300).collect();
    match code {
        401 => "Неверный API-ключ (401)".to_string(),
        402 => "Недостаточно кредитов у провайдера (402)".to_string(),
        403 => "Доступ запрещён (403)".to_string(),
        404 => "Модель или endpoint не найдены (404)".to_string(),
        408 => "Провайдер не ответил вовремя (408)".to_string(),
        429 => "Превышен лимит запросов (429)".to_string(),
        500..=599 => format!("Сервер провайдера недоступен ({code})"),
        _ => format!("HTTP {code}: {detail}"),
    }
}

async fn send_json(
    request: reqwest::RequestBuilder,
    provider: &ProviderConfig,
) -> Result<Value, String> {
    const ATTEMPTS: usize = 3;
    let mut last_error = String::new();
    for attempt in 0..ATTEMPTS {
        let builder = match request.try_clone() {
            Some(builder) => builder,
            None => return Err("Не удалось повторить запрос к API".to_string()),
        };
        let response = match builder.send().await {
            Ok(response) => response,
            Err(error) => {
                if error.is_timeout() {
                    last_error = format!("Таймаут запроса к {}", provider.name);
                } else {
                    last_error = format!("Не удалось подключиться к {}: {error}", provider.name);
                }
                if attempt + 1 < ATTEMPTS {
                    tokio_sleep(attempt).await;
                    continue;
                }
                return Err(last_error);
            }
        };
        let status = response.status();
        let text = response.text().await.unwrap_or_default();
        if status.is_success() {
            return serde_json::from_str(&text)
                .map_err(|error| format!("Некорректный ответ API: {error}"));
        }
        last_error = http_error(status, &text);
        let retryable = status.as_u16() == 429 || status.is_server_error();
        if retryable && attempt + 1 < ATTEMPTS {
            tokio_sleep(attempt).await;
            continue;
        }
        return Err(last_error);
    }
    Err(last_error)
}

async fn tokio_sleep(attempt: usize) {
    let millis = 400u64.saturating_mul(1u64 << attempt.min(4));
    tokio::time::sleep(Duration::from_millis(millis)).await;
}

fn message_content(message: &Value) -> String {
    if let Some(text) = message.get("content").and_then(|value| value.as_str()) {
        return text.to_string();
    }
    if let Some(parts) = message.get("content").and_then(|value| value.as_array()) {
        return parts
            .iter()
            .filter_map(|part| part.get("text").and_then(|value| value.as_str()))
            .collect::<Vec<_>>()
            .join("\n");
    }
    String::new()
}

fn neutral_to_ollama_messages(messages: &[Value]) -> Vec<Value> {
    messages
        .iter()
        .map(|message| {
            let mut output = json!({
                "role": message.get("role").cloned().unwrap_or_else(|| json!("user")),
                "content": message_content(message),
            });
            if let Some(images) = message.get("images") {
                output["images"] = images.clone();
            }
            if let Some(calls) = message.get("tool_calls").and_then(|value| value.as_array()) {
                let converted: Vec<Value> = calls
                    .iter()
                    .map(|call| {
                        json!({
                            "function": {
                                "name": call.get("name").cloned().unwrap_or_else(|| json!("")),
                                "arguments": call.get("arguments").cloned().unwrap_or_else(|| json!({})),
                            }
                        })
                    })
                    .collect();
                if !converted.is_empty() {
                    output["tool_calls"] = json!(converted);
                }
            }
            if let Some(name) = message.get("tool_name") {
                output["tool_name"] = name.clone();
            }
            output
        })
        .collect()
}

fn neutral_to_openai_messages(messages: &[Value]) -> Vec<Value> {
    messages
        .iter()
        .map(|message| {
            let role = message
                .get("role")
                .and_then(|value| value.as_str())
                .unwrap_or("user");
            if role == "tool" {
                return json!({
                    "role": "tool",
                    "tool_call_id": message.get("tool_call_id").cloned().unwrap_or_else(|| json!("")),
                    "content": message_content(message),
                });
            }
            let mut output = json!({
                "role": role,
                "content": message_content(message),
            });
            if let Some(calls) = message.get("tool_calls").and_then(|value| value.as_array()) {
                let converted: Vec<Value> = calls
                    .iter()
                    .enumerate()
                    .map(|(index, call)| {
                        let arguments = call.get("arguments").cloned().unwrap_or_else(|| json!({}));
                        json!({
                            "id": call.get("id").cloned().unwrap_or_else(|| json!(format!("call_{index}"))),
                            "type": "function",
                            "function": {
                                "name": call.get("name").cloned().unwrap_or_else(|| json!("")),
                                "arguments": serde_json::to_string(&arguments).unwrap_or_else(|_| "{}".to_string()),
                            }
                        })
                    })
                    .collect();
                if !converted.is_empty() {
                    output["tool_calls"] = json!(converted);
                }
            }
            output
        })
        .collect()
}

fn anthropic_messages(messages: &[Value]) -> (Option<String>, Vec<Value>) {
    let mut system = Vec::new();
    let mut output: Vec<Value> = Vec::new();
    for message in messages {
        let role = message
            .get("role")
            .and_then(|value| value.as_str())
            .unwrap_or("user");
        let content = message_content(message);
        if content.trim().is_empty() {
            continue;
        }
        if role == "system" {
            system.push(content);
            continue;
        }
        let role = if role == "assistant" {
            "assistant"
        } else {
            "user"
        };
        if let Some(last) = output.last_mut() {
            if last.get("role").and_then(|value| value.as_str()) == Some(role) {
                let previous = last
                    .get("content")
                    .and_then(|value| value.as_str())
                    .unwrap_or("")
                    .to_string();
                last["content"] = json!(format!("{previous}\n\n{content}"));
                continue;
            }
        }
        output.push(json!({"role": role, "content": content}));
    }
    let system = if system.is_empty() {
        None
    } else {
        Some(system.join("\n\n"))
    };
    (system, output)
}

fn gemini_contents(messages: &[Value]) -> (Option<String>, Vec<Value>) {
    let mut system = Vec::new();
    let mut output: Vec<Value> = Vec::new();
    for message in messages {
        let role = message
            .get("role")
            .and_then(|value| value.as_str())
            .unwrap_or("user");
        let content = message_content(message);
        if content.trim().is_empty() {
            continue;
        }
        if role == "system" {
            system.push(content);
            continue;
        }
        let role = if role == "assistant" { "model" } else { "user" };
        if let Some(last) = output.last_mut() {
            if last.get("role").and_then(|value| value.as_str()) == Some(role) {
                if let Some(parts) = last.get_mut("parts").and_then(|value| value.as_array_mut()) {
                    parts.push(json!({"text": content}));
                    continue;
                }
            }
        }
        output.push(json!({"role": role, "parts": [{"text": content}]}));
    }
    let system = if system.is_empty() {
        None
    } else {
        Some(system.join("\n\n"))
    };
    (system, output)
}

fn openai_tool_calls(message: &Value) -> Vec<Value> {
    let mut calls = Vec::new();
    if let Some(array) = message.get("tool_calls").and_then(|value| value.as_array()) {
        for (index, call) in array.iter().enumerate() {
            let name = call
                .get("function")
                .and_then(|function| function.get("name"))
                .and_then(|value| value.as_str())
                .unwrap_or("")
                .to_string();
            let arguments_raw = call
                .get("function")
                .and_then(|function| function.get("arguments"))
                .and_then(|value| value.as_str())
                .unwrap_or("{}");
            let arguments: Value =
                serde_json::from_str(arguments_raw).unwrap_or_else(|_| json!({}));
            let id = call
                .get("id")
                .and_then(|value| value.as_str())
                .map(str::to_string)
                .unwrap_or_else(|| format!("call_{index}"));
            calls.push(json!({"id": id, "name": name, "arguments": arguments}));
        }
    }
    calls
}

fn ollama_tool_calls(message: &Value) -> Vec<Value> {
    let mut calls = Vec::new();
    if let Some(array) = message.get("tool_calls").and_then(|value| value.as_array()) {
        for (index, call) in array.iter().enumerate() {
            let name = call
                .get("function")
                .and_then(|function| function.get("name"))
                .and_then(|value| value.as_str())
                .unwrap_or("")
                .to_string();
            let arguments = call
                .get("function")
                .and_then(|function| function.get("arguments"))
                .cloned()
                .unwrap_or_else(|| json!({}));
            calls.push(json!({
                "id": call.get("id").cloned().unwrap_or_else(|| json!(format!("call_{index}"))),
                "name": name,
                "arguments": arguments,
            }));
        }
    }
    calls
}

pub async fn models(
    provider: &ProviderConfig,
    explicit_key: Option<&str>,
) -> Result<Vec<String>, String> {
    let key = resolve_key(provider, explicit_key);
    require_key(provider, key.as_ref())?;
    let http = client(20)?;
    let mut names: Vec<String> = match provider.kind.as_str() {
        "ollama" => {
            let mut request = http.get(format!("{}/api/tags", base_url(provider)));
            if let Some(key) = &key {
                request = request.bearer_auth(key);
            }
            let data = send_json(request, provider).await?;
            data.get("models")
                .and_then(|value| value.as_array())
                .map(|models| {
                    models
                        .iter()
                        .filter_map(|model| model.get("name").and_then(|name| name.as_str()))
                        .map(str::to_string)
                        .collect()
                })
                .unwrap_or_default()
        }
        "openai" | "openrouter" | "custom" => {
            let mut request = http.get(format!("{}/models", openai_base(provider)));
            if let Some(key) = &key {
                request = request.bearer_auth(key);
            }
            if provider.kind == "openrouter" {
                request = request
                    .header(
                        "HTTP-Referer",
                        "https://github.com/Pavel1778/translate-manga",
                    )
                    .header("X-Title", "Zato Pereveli Studio");
            }
            let data = send_json(request, provider).await?;
            data.get("data")
                .and_then(|value| value.as_array())
                .map(|models| {
                    models
                        .iter()
                        .filter_map(|model| model.get("id").and_then(|id| id.as_str()))
                        .map(str::to_string)
                        .collect()
                })
                .unwrap_or_default()
        }
        "anthropic" => {
            let key = key.ok_or_else(|| "Для Anthropic нужен API-ключ".to_string())?;
            let request = http
                .get(format!("{}/models", anthropic_base(provider)))
                .header("x-api-key", key)
                .header("anthropic-version", ANTHROPIC_VERSION);
            let data = send_json(request, provider).await?;
            data.get("data")
                .and_then(|value| value.as_array())
                .map(|models| {
                    models
                        .iter()
                        .filter_map(|model| model.get("id").and_then(|id| id.as_str()))
                        .map(str::to_string)
                        .collect()
                })
                .unwrap_or_default()
        }
        "gemini" => {
            let key = key.ok_or_else(|| "Для Gemini нужен API-ключ".to_string())?;
            let request = http
                .get(format!("{}/models", gemini_base(provider)))
                .header("x-goog-api-key", key);
            let data = send_json(request, provider).await?;
            data.get("models")
                .and_then(|value| value.as_array())
                .map(|models| {
                    models
                        .iter()
                        .filter_map(|model| model.get("name").and_then(|name| name.as_str()))
                        .map(|name| name.trim_start_matches("models/").to_string())
                        .collect()
                })
                .unwrap_or_default()
        }
        other => return Err(format!("Неизвестный тип провайдера: {other}")),
    };
    names.sort();
    names.dedup();
    Ok(names)
}

pub async fn chat(
    provider: &ProviderConfig,
    explicit_key: Option<&str>,
    messages: &[Value],
    tools: Option<&[Value]>,
) -> Result<ChatOutcome, String> {
    chat_with_limit(provider, explicit_key, messages, tools, provider.max_tokens).await
}

pub async fn chat_with_limit(
    provider: &ProviderConfig,
    explicit_key: Option<&str>,
    messages: &[Value],
    tools: Option<&[Value]>,
    max_tokens: Option<u32>,
) -> Result<ChatOutcome, String> {
    require_model(provider)?;
    let key = resolve_key(provider, explicit_key);
    require_key(provider, key.as_ref())?;
    let limit = max_tokens.unwrap_or(4096).clamp(16, 32768);
    let http = client(180)?;
    match provider.kind.as_str() {
        "ollama" => {
            let mut body = json!({
                "model": provider.model,
                "messages": neutral_to_ollama_messages(messages),
                "stream": false,
                "options": {"temperature": 0.4, "num_predict": limit},
            });
            if let Some(tools) = tools {
                if !tools.is_empty() {
                    body["tools"] = json!(tools);
                }
            }
            let mut request = http
                .post(format!("{}/api/chat", base_url(provider)))
                .json(&body);
            if let Some(key) = &key {
                request = request.bearer_auth(key);
            }
            let data = send_json(request, provider).await?;
            if let Some(error) = data.get("error").and_then(|value| value.as_str()) {
                return Err(format!("Ollama: {error}"));
            }
            let message = data.get("message").cloned().unwrap_or_else(|| json!({}));
            Ok(ChatOutcome {
                content: message_content(&message),
                tool_calls: ollama_tool_calls(&message),
            })
        }
        "openai" | "openrouter" | "custom" => {
            let mut body = json!({
                "model": provider.model,
                "messages": neutral_to_openai_messages(messages),
                "temperature": 0.4,
                "max_tokens": limit,
                "stream": false,
            });
            if let Some(tools) = tools {
                if !tools.is_empty() {
                    body["tools"] = json!(tools);
                    body["tool_choice"] = json!("auto");
                }
            }
            let mut request = http
                .post(format!("{}/chat/completions", openai_base(provider)))
                .json(&body);
            if let Some(key) = &key {
                request = request.bearer_auth(key);
            }
            if provider.kind == "openrouter" {
                request = request
                    .header(
                        "HTTP-Referer",
                        "https://github.com/Pavel1778/translate-manga",
                    )
                    .header("X-Title", "Zato Pereveli Studio");
            }
            let data = send_json(request, provider).await?;
            let message = data
                .get("choices")
                .and_then(|value| value.get(0))
                .and_then(|value| value.get("message"))
                .cloned()
                .unwrap_or_else(|| json!({}));
            Ok(ChatOutcome {
                content: message_content(&message),
                tool_calls: openai_tool_calls(&message),
            })
        }
        "anthropic" => {
            if tools.map(|value| !value.is_empty()).unwrap_or(false) {
                return Err(
                    "Режим агента не поддерживается для Anthropic. Отключите его или выберите Ollama/OpenAI-совместимый провайдер."
                        .into(),
                );
            }
            let key = key.ok_or_else(|| "Для Anthropic нужен API-ключ".to_string())?;
            let (system, messages) = anthropic_messages(messages);
            let mut body = json!({
                "model": provider.model,
                "max_tokens": limit,
                "messages": messages,
                "temperature": 0.4,
            });
            if let Some(system) = system {
                body["system"] = json!(system);
            }
            let request = http
                .post(format!("{}/messages", anthropic_base(provider)))
                .header("x-api-key", key)
                .header("anthropic-version", ANTHROPIC_VERSION)
                .json(&body);
            let data = send_json(request, provider).await?;
            let content = data
                .get("content")
                .and_then(|value| value.as_array())
                .map(|parts| {
                    parts
                        .iter()
                        .filter_map(|part| part.get("text").and_then(|value| value.as_str()))
                        .collect::<Vec<_>>()
                        .join("\n")
                })
                .unwrap_or_default();
            Ok(ChatOutcome {
                content,
                tool_calls: Vec::new(),
            })
        }
        "gemini" => {
            if tools.map(|value| !value.is_empty()).unwrap_or(false) {
                return Err(
                    "Режим агента не поддерживается для Gemini. Отключите его или выберите Ollama/OpenAI-совместимый провайдер."
                        .into(),
                );
            }
            let key = key.ok_or_else(|| "Для Gemini нужен API-ключ".to_string())?;
            let (system, contents) = gemini_contents(messages);
            let mut body = json!({
                "contents": contents,
                "generationConfig": {"temperature": 0.4, "maxOutputTokens": limit},
            });
            if let Some(system) = system {
                body["systemInstruction"] = json!({"parts": [{"text": system}]});
            }
            let request = http
                .post(format!(
                    "{}/models/{}:generateContent",
                    gemini_base(provider),
                    provider.model
                ))
                .header("x-goog-api-key", key)
                .json(&body);
            let data = send_json(request, provider).await?;
            let content = data
                .get("candidates")
                .and_then(|value| value.get(0))
                .and_then(|value| value.get("content"))
                .and_then(|value| value.get("parts"))
                .and_then(|value| value.as_array())
                .map(|parts| {
                    parts
                        .iter()
                        .filter_map(|part| part.get("text").and_then(|value| value.as_str()))
                        .collect::<Vec<_>>()
                        .join("\n")
                })
                .unwrap_or_default();
            Ok(ChatOutcome {
                content,
                tool_calls: Vec::new(),
            })
        }
        other => Err(format!("Неизвестный тип провайдера: {other}")),
    }
}

pub async fn test_connection(
    provider: &ProviderConfig,
    explicit_key: Option<&str>,
) -> Result<String, String> {
    let list = models(provider, explicit_key).await?;
    if list.is_empty() {
        Ok("Подключение успешно, но список моделей пуст. Укажите модель вручную.".into())
    } else {
        Ok(format!(
            "Подключение успешно. Доступно моделей: {}.",
            list.len()
        ))
    }
}

pub async fn translate_image(
    provider: &ProviderConfig,
    explicit_key: Option<&str>,
    image_base64: &str,
    target: &str,
) -> Result<String, String> {
    require_model(provider)?;
    let key = resolve_key(provider, explicit_key);
    require_key(provider, key.as_ref())?;
    let http = client(180)?;
    let prompt = format!(
        "Ты — профессиональный переводчик китайских маньхуа на {target}. \
         На изображении находится реплика или несколько реплик. \
         Распознай текст, переведи его литературно и естественно, сохраняя эмоции и характер персонажа. \
         Верни только готовый перевод без пояснений и без исходного текста."
    );
    let answer = match provider.kind.as_str() {
        "ollama" => {
            let body = json!({
                "model": provider.model,
                "prompt": prompt,
                "images": [image_base64],
                "stream": false,
                "options": {"temperature": 0.2},
            });
            let mut request = http
                .post(format!("{}/api/generate", base_url(provider)))
                .json(&body);
            if let Some(key) = &key {
                request = request.bearer_auth(key);
            }
            let data = send_json(request, provider).await?;
            if let Some(error) = data.get("error").and_then(|value| value.as_str()) {
                return Err(format!("Ollama: {error}"));
            }
            data.get("response")
                .and_then(|value| value.as_str())
                .unwrap_or("")
                .to_string()
        }
        "openai" | "openrouter" | "custom" => {
            let body = json!({
                "model": provider.model,
                "messages": [{
                    "role": "user",
                    "content": [
                        {"type": "text", "text": prompt},
                        {"type": "image_url", "image_url": {"url": format!("data:image/png;base64,{image_base64}")}}
                    ]
                }],
                "temperature": 0.2,
            });
            let mut request = http
                .post(format!("{}/chat/completions", openai_base(provider)))
                .json(&body);
            if let Some(key) = &key {
                request = request.bearer_auth(key);
            }
            if provider.kind == "openrouter" {
                request = request
                    .header(
                        "HTTP-Referer",
                        "https://github.com/Pavel1778/translate-manga",
                    )
                    .header("X-Title", "Zato Pereveli Studio");
            }
            let data = send_json(request, provider).await?;
            let message = data
                .get("choices")
                .and_then(|value| value.get(0))
                .and_then(|value| value.get("message"))
                .cloned()
                .unwrap_or_else(|| json!({}));
            message_content(&message)
        }
        "anthropic" => {
            let key = key.ok_or_else(|| "Для Anthropic нужен API-ключ".to_string())?;
            let body = json!({
                "model": provider.model,
                "max_tokens": 2048,
                "messages": [{
                    "role": "user",
                    "content": [
                        {"type": "image", "source": {
                            "type": "base64",
                            "media_type": "image/png",
                            "data": image_base64
                        }},
                        {"type": "text", "text": prompt}
                    ]
                }]
            });
            let request = http
                .post(format!("{}/messages", anthropic_base(provider)))
                .header("x-api-key", key)
                .header("anthropic-version", ANTHROPIC_VERSION)
                .json(&body);
            let data = send_json(request, provider).await?;
            data.get("content")
                .and_then(|value| value.as_array())
                .map(|parts| {
                    parts
                        .iter()
                        .filter_map(|part| part.get("text").and_then(|value| value.as_str()))
                        .collect::<Vec<_>>()
                        .join("\n")
                })
                .unwrap_or_default()
        }
        "gemini" => {
            let key = key.ok_or_else(|| "Для Gemini нужен API-ключ".to_string())?;
            let body = json!({
                "contents": [{
                    "role": "user",
                    "parts": [
                        {"inline_data": {"mime_type": "image/png", "data": image_base64}},
                        {"text": prompt}
                    ]
                }]
            });
            let request = http
                .post(format!(
                    "{}/models/{}:generateContent",
                    gemini_base(provider),
                    provider.model
                ))
                .header("x-goog-api-key", key)
                .json(&body);
            let data = send_json(request, provider).await?;
            data.get("candidates")
                .and_then(|value| value.get(0))
                .and_then(|value| value.get("content"))
                .and_then(|value| value.get("parts"))
                .and_then(|value| value.as_array())
                .map(|parts| {
                    parts
                        .iter()
                        .filter_map(|part| part.get("text").and_then(|value| value.as_str()))
                        .collect::<Vec<_>>()
                        .join("\n")
                })
                .unwrap_or_default()
        }
        other => return Err(format!("Неизвестный тип провайдера: {other}")),
    };
    let answer = answer.trim().to_string();
    if answer.is_empty() {
        return Err(
            "Модель вернула пустой ответ. Для перевода по изображению выберите мультимодальную модель."
                .into(),
        );
    }
    Ok(answer)
}

pub(crate) fn extract_json_array(content: &str) -> Option<Value> {
    let trimmed = content.trim();
    if let Ok(value) = serde_json::from_str::<Value>(trimmed) {
        if value.is_array() {
            return Some(value);
        }
    }
    let start = trimmed.find('[')?;
    let end = trimmed.rfind(']')?;
    if end <= start {
        return None;
    }
    serde_json::from_str::<Value>(&trimmed[start..=end]).ok()
}

/// Collapse identical source texts so the model translates each once; the
/// mapping restores one entry per request and keeps duplicates consistent.
fn unique_requests(requests: &[(String, String)]) -> (Vec<(String, String)>, Vec<usize>) {
    let mut seen: std::collections::HashMap<&str, usize> = std::collections::HashMap::new();
    let mut unique: Vec<(String, String)> = Vec::new();
    let mut mapping = Vec::with_capacity(requests.len());
    for (_, text) in requests {
        if let Some(&index) = seen.get(text.as_str()) {
            mapping.push(index);
        } else {
            let index = unique.len();
            seen.insert(text.as_str(), index);
            unique.push((format!("u{index}"), text.clone()));
            mapping.push(index);
        }
    }
    (unique, mapping)
}

pub async fn translate_batch(
    provider: &ProviderConfig,
    explicit_key: Option<&str>,
    requests: &[(String, String)],
    target: &str,
    glossary: &[(String, String)],
    context: &str,
    instructions: &str,
) -> Result<Vec<(String, String)>, String> {
    let (unique, mapping) = unique_requests(requests);
    let mut translated = Vec::with_capacity(unique.len());
    translate_batch_into(
        provider,
        explicit_key,
        &unique,
        target,
        glossary,
        context,
        instructions,
        &mut translated,
    )
    .await?;
    let mut by_index: std::collections::HashMap<usize, String> = std::collections::HashMap::new();
    for (id, text) in translated {
        if let Some(index) = id
            .strip_prefix('u')
            .and_then(|value| value.parse::<usize>().ok())
        {
            by_index.insert(index, text);
        }
    }
    let mut output = Vec::with_capacity(requests.len());
    for (position, (id, _)) in requests.iter().enumerate() {
        let index = mapping[position];
        let text = by_index
            .get(&index)
            .cloned()
            .ok_or_else(|| format!("В ответе модели нет перевода для блока {id}"))?;
        output.push((id.clone(), text));
    }
    Ok(output)
}

#[allow(clippy::too_many_arguments)]
fn translate_batch_into<'a>(
    provider: &'a ProviderConfig,
    explicit_key: Option<&'a str>,
    requests: &'a [(String, String)],
    target: &'a str,
    glossary: &'a [(String, String)],
    context: &'a str,
    instructions: &'a str,
    output: &'a mut Vec<(String, String)>,
) -> std::pin::Pin<Box<dyn std::future::Future<Output = Result<(), String>> + Send + 'a>> {
    Box::pin(async move {
        match translate_batch_once(
            provider,
            explicit_key,
            requests,
            target,
            glossary,
            context,
            instructions,
        )
        .await
        {
            Ok(items) => {
                output.extend(items);
                Ok(())
            }
            Err(error) => {
                if requests.len() <= 1 {
                    return Err(error);
                }
                let middle = requests.len() / 2;
                translate_batch_into(
                    provider,
                    explicit_key,
                    &requests[..middle],
                    target,
                    glossary,
                    context,
                    instructions,
                    output,
                )
                .await?;
                translate_batch_into(
                    provider,
                    explicit_key,
                    &requests[middle..],
                    target,
                    glossary,
                    context,
                    instructions,
                    output,
                )
                .await?;
                Ok(())
            }
        }
    })
}

fn translation_messages(
    requests: &[(String, String)],
    target: &str,
    glossary: &[(String, String)],
    context: &str,
    instructions: &str,
) -> Vec<serde_json::Value> {
    // Only glossary entries whose source occurs in this batch are sent: a full
    // chapter glossary in every request wastes tokens and confuses the model.
    let relevant_glossary: Vec<&(String, String)> = glossary
        .iter()
        .filter(|(source, _)| {
            requests
                .iter()
                .any(|(_, text)| text.contains(source.as_str()))
        })
        .take(64)
        .collect();
    let glossary_text = if relevant_glossary.is_empty() {
        String::new()
    } else {
        format!(
            "\nГлоссарий (обязательно соблюдать):\n{}",
            relevant_glossary
                .iter()
                .map(|(source, value)| format!("- {source} => {value}"))
                .collect::<Vec<_>>()
                .join("\n")
        )
    };
    let context_text = if context.trim().is_empty() {
        String::new()
    } else {
        format!("\nКонтекст главы: {}", context.trim())
    };
    let payload = serde_json::to_string(
        &requests
            .iter()
            .map(|(id, text)| json!({"id": id, "text": text}))
            .collect::<Vec<_>>(),
    )
    .unwrap_or_else(|_| "[]".to_string());
    let instructions_text = if instructions.trim().is_empty() {
        String::new()
    } else {
        format!(
            "\nДополнительные инструкции (обязательно соблюдать): {}",
            instructions.trim()
        )
    };
    let system = format!(
        "Ты — профессиональный переводчик манги, маньхуа и вебтунов на {target}. \
         Переводи литературно, естественно, сохраняя эмоции и стиль. \
         Верни СТРОГО JSON-массив объектов вида {{\"id\": \"...\", \"text\": \"...\"}} \
         без markdown, без пояснений и без исходного текста.{instructions_text}"
    );
    let user = format!(
        "Переведи все элементы. Сохрани исходные id.{glossary_text}{context_text}\n\nЭлементы:\n{payload}"
    );
    vec![
        json!({"role": "system", "content": system}),
        json!({"role": "user", "content": user}),
    ]
}

/// Recovers a plain translation when a single-region request ignored the JSON
/// instruction (small flash models do this for very short fragments).
fn clean_model_text(content: &str) -> String {
    let mut text = content.trim();
    if text.starts_with("```") {
        if let Some(pos) = text.find('\n') {
            text = &text[pos + 1..];
        }
        text = text.trim_end_matches('`').trim();
    }
    text.trim().trim_matches('"').trim().to_string()
}

/// Maps a model JSON array onto the requested ids. Uses the echoed id when it
/// matches a request and falls back to position otherwise, so a model that
/// renumbers ids does not drop translations.
fn pairs_from_array(
    array: &[serde_json::Value],
    requests: &[(String, String)],
) -> Vec<(String, String)> {
    let mut by_id: std::collections::HashMap<&str, &str> = std::collections::HashMap::new();
    let mut by_pos: std::collections::HashMap<usize, &str> = std::collections::HashMap::new();
    for (index, entry) in array.iter().enumerate() {
        let text = entry
            .get("text")
            .or_else(|| entry.get("translation"))
            .and_then(|value| value.as_str())
            .unwrap_or("")
            .trim();
        if text.is_empty() {
            continue;
        }
        if let Some(id) = entry.get("id").and_then(|value| value.as_str()) {
            by_id.insert(id, text);
        }
        by_pos.insert(index, text);
    }
    let mut output = Vec::new();
    for (index, (id, _)) in requests.iter().enumerate() {
        if let Some(text) = by_id.get(id.as_str()) {
            output.push((id.clone(), (*text).to_string()));
        } else if let Some(text) = by_pos.get(&index) {
            output.push((id.clone(), (*text).to_string()));
        }
    }
    output
}

async fn translate_batch_once(
    provider: &ProviderConfig,
    explicit_key: Option<&str>,
    requests: &[(String, String)],
    target: &str,
    glossary: &[(String, String)],
    context: &str,
    instructions: &str,
) -> Result<Vec<(String, String)>, String> {
    require_model(provider)?;
    if requests.is_empty() {
        return Ok(Vec::new());
    }
    let messages = translation_messages(requests, target, glossary, context, instructions);
    let outcome = chat_with_limit(
        provider,
        explicit_key,
        &messages,
        None,
        Some(provider.max_tokens.unwrap_or(2048)),
    )
    .await?;
    let pairs = match extract_json_array(&outcome.content) {
        Some(value) => {
            let array = value
                .as_array()
                .ok_or_else(|| "Ответ модели не является массивом".to_string())?;
            pairs_from_array(array, requests)
        }
        None if requests.len() == 1 => {
            let text = clean_model_text(&outcome.content);
            if text.is_empty() {
                return Err("Модель вернула пустой ответ".into());
            }
            vec![(requests[0].0.clone(), text)]
        }
        None => return Err("Модель вернула не JSON-массив переводов".to_string()),
    };
    if pairs.len() != requests.len() {
        let missing = requests
            .iter()
            .find(|(id, _)| !pairs.iter().any(|(paired, _)| paired == id))
            .map(|(id, _)| id.clone())
            .unwrap_or_default();
        return Err(format!("В ответе модели нет перевода для блока {missing}"));
    }
    Ok(pairs)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn payment_required_is_explained() {
        let message = http_error(reqwest::StatusCode::PAYMENT_REQUIRED, "no credits");
        assert!(message.contains("402"), "{message}");
        assert!(message.contains("кредит"), "{message}");
    }

    #[test]
    fn clean_model_text_strips_fences_and_quotes() {
        assert_eq!(clean_model_text("```json\n\"Привет\"\n```"), "Привет");
        assert_eq!(clean_model_text("  Привет  "), "Привет");
    }

    #[test]
    fn pairs_from_array_uses_ids_then_position() {
        let requests = vec![
            ("a".to_string(), "x".to_string()),
            ("b".to_string(), "y".to_string()),
        ];
        let correct = vec![
            json!({"id": "b", "text": "B"}),
            json!({"id": "a", "text": "A"}),
        ];
        assert_eq!(
            pairs_from_array(&correct, &requests),
            vec![("a".into(), "A".into()), ("b".into(), "B".into())]
        );
        let renumbered = vec![
            json!({"id": "1", "text": "A"}),
            json!({"id": "2", "text": "B"}),
        ];
        assert_eq!(
            pairs_from_array(&renumbered, &requests),
            vec![("a".into(), "A".into()), ("b".into(), "B".into())]
        );
    }

    #[test]
    fn provider_secrets_are_redacted_from_errors() {
        let redacted = redact_secrets("request failed: sk-abcdef123456 and ghp_xyz987");
        assert!(!redacted.contains("abcdef123456"), "{redacted}");
        assert!(!redacted.contains("xyz987"), "{redacted}");
        assert!(redacted.contains("sk-***"), "{redacted}");
        assert!(redacted.contains("ghp_***"), "{redacted}");
    }

    fn message_text(messages: &[serde_json::Value], role: &str) -> String {
        messages
            .iter()
            .find(|message| message["role"] == role)
            .and_then(|message| message["content"].as_str())
            .unwrap_or_default()
            .to_string()
    }

    #[test]
    fn translation_prompt_carries_instructions_glossary_and_context() {
        let requests = vec![("a".to_string(), "你好".to_string())];
        let glossary = vec![("你好".to_string(), "Привет".to_string())];
        let messages = translation_messages(
            &requests,
            "русский",
            &glossary,
            "Стр. 1: соседняя реплика",
            "  Держи мрачный тон  ",
        );
        let system = message_text(&messages, "system");
        let user = message_text(&messages, "user");
        assert!(system.contains("на русский"), "{system}");
        assert!(
            system.contains("Дополнительные инструкции (обязательно соблюдать): Держи мрачный тон"),
            "{system}"
        );
        assert!(
            !system.contains("  Держи"),
            "instructions must be trimmed: {system}"
        );
        assert!(user.contains("你好 => Привет"), "{user}");
        assert!(
            user.contains("Контекст главы: Стр. 1: соседняя реплика"),
            "{user}"
        );
        assert!(user.contains("\"id\":\"a\""), "{user}");
    }

    #[test]
    fn empty_instructions_are_omitted_from_the_prompt() {
        let messages = translation_messages(&[], "русский", &[], "", "   ");
        let system = message_text(&messages, "system");
        assert!(!system.contains("Дополнительные инструкции"), "{system}");
    }

    #[test]
    fn unique_requests_collapse_duplicates() {
        let requests = vec![
            ("a".to_string(), "same".to_string()),
            ("b".to_string(), "other".to_string()),
            ("c".to_string(), "same".to_string()),
        ];
        let (unique, mapping) = unique_requests(&requests);
        assert_eq!(unique.len(), 2);
        assert_eq!(mapping, vec![0, 1, 0]);
        assert_eq!(unique[0].1, "same");
    }

    #[test]
    fn irrelevant_glossary_entries_are_omitted() {
        let requests = vec![("a".to_string(), "你好".to_string())];
        let glossary = vec![
            ("你好".to_string(), "Привет".to_string()),
            ("再见".to_string(), "Пока".to_string()),
        ];
        let messages = translation_messages(&requests, "русский", &glossary, "", "");
        let user = message_text(&messages, "user");
        assert!(user.contains("你好 => Привет"), "{user}");
        assert!(!user.contains("再见 => Пока"), "{user}");
    }
}
