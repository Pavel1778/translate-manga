use serde::Deserialize;
use serde_json::{json, Value};
use std::time::Duration;

#[derive(Deserialize, Clone, Debug)]
#[serde(rename_all = "camelCase")]
pub struct Provider {
    #[serde(default = "default_kind")]
    pub kind: String,
    #[serde(default = "default_host")]
    pub host: String,
    #[serde(default)]
    pub model: String,
    #[serde(default)]
    pub api_key: String,
}

fn default_kind() -> String {
    "ollama".to_string()
}

fn default_host() -> String {
    "http://127.0.0.1:11434".to_string()
}

fn client() -> Result<reqwest::Client, String> {
    reqwest::Client::builder()
        .timeout(Duration::from_secs(300))
        .build()
        .map_err(|error| format!("Не удалось создать HTTP-клиент: {error}"))
}

fn openai_url(host: &str) -> String {
    let base = host.trim_end_matches('/');
    if base.ends_with("/chat/completions") {
        base.to_string()
    } else if base.ends_with("/v1") {
        format!("{base}/chat/completions")
    } else {
        format!("{base}/v1/chat/completions")
    }
}

fn openai_models_url(host: &str) -> String {
    let base = host.trim_end_matches('/');
    if base.ends_with("/v1") {
        format!("{base}/models")
    } else {
        format!("{base}/v1/models")
    }
}

fn neutral_to_ollama_messages(messages: &[Value]) -> Vec<Value> {
    messages
        .iter()
        .map(|message| {
            let mut output = json!({
                "role": message.get("role").cloned().unwrap_or_else(|| json!("user")),
                "content": message.get("content").cloned().unwrap_or_else(|| json!("")),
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
                    "content": message.get("content").cloned().unwrap_or_else(|| json!("")),
                });
            }
            let mut output = json!({
                "role": role,
                "content": message.get("content").cloned().unwrap_or_else(|| json!("")),
            });
            if let Some(calls) = message.get("tool_calls").and_then(|value| value.as_array()) {
                let converted: Vec<Value> = calls
                    .iter()
                    .enumerate()
                    .map(|(index, call)| {
                        let arguments = call
                            .get("arguments")
                            .cloned()
                            .unwrap_or_else(|| json!({}));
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

pub async fn models(provider: &Provider) -> Result<Vec<String>, String> {
    let client = client()?;
    if provider.kind == "ollama" {
        let url = format!("{}/api/tags", provider.host.trim_end_matches('/'));
        let response = client.get(&url).send().await.map_err(|error| {
            format!("Ollama недоступна по адресу {url}. Запустите: ollama serve ({error})")
        })?;
        let status = response.status();
        let text = response.text().await.unwrap_or_default();
        if !status.is_success() {
            return Err(format!("Ollama вернула HTTP {status}: {text}"));
        }
        let data: Value = serde_json::from_str(&text)
            .map_err(|error| format!("Некорректный ответ Ollama: {error}"))?;
        let mut names: Vec<String> = data
            .get("models")
            .and_then(|value| value.as_array())
            .map(|models| {
                models
                    .iter()
                    .filter_map(|model| model.get("name").and_then(|name| name.as_str()))
                    .map(|name| name.to_string())
                    .collect()
            })
            .unwrap_or_default();
        names.sort();
        names.dedup();
        Ok(names)
    } else {
        let url = openai_models_url(&provider.host);
        let mut request = client.get(&url);
        if !provider.api_key.is_empty() {
            request = request.header("Authorization", format!("Bearer {}", provider.api_key));
        }
        let response = request
            .send()
            .await
            .map_err(|error| format!("OpenAI-совместимый API недоступен: {error}"))?;
        let status = response.status();
        let text = response.text().await.unwrap_or_default();
        if !status.is_success() {
            return Err(format!("API вернул HTTP {status}: {text}"));
        }
        let data: Value = serde_json::from_str(&text)
            .map_err(|error| format!("Некорректный ответ API: {error}"))?;
        let mut names: Vec<String> = data
            .get("data")
            .and_then(|value| value.as_array())
            .map(|models| {
                models
                    .iter()
                    .filter_map(|model| model.get("id").and_then(|id| id.as_str()))
                    .map(|id| id.to_string())
                    .collect()
            })
            .unwrap_or_default();
        names.sort();
        names.dedup();
        Ok(names)
    }
}

pub async fn chat(
    provider: &Provider,
    messages: &[Value],
    tools: Option<&[Value]>,
) -> Result<Value, String> {
    let client = client()?;
    if provider.kind == "ollama" {
        let url = format!("{}/api/chat", provider.host.trim_end_matches('/'));
        let mut body = json!({
            "model": provider.model,
            "messages": neutral_to_ollama_messages(messages),
            "stream": false,
            "options": {"temperature": 0.4},
        });
        if let Some(tools) = tools {
            if !tools.is_empty() {
                body["tools"] = json!(tools);
            }
        }
        let response = client.post(&url).json(&body).send().await.map_err(|error| {
            format!("Не удалось подключиться к Ollama ({url}). Запустите: ollama serve. {error}")
        })?;
        let status = response.status();
        let text = response.text().await.unwrap_or_default();
        if !status.is_success() {
            return Err(format!("Ollama вернула HTTP {status}: {text}"));
        }
        let data: Value = serde_json::from_str(&text)
            .map_err(|error| format!("Некорректный ответ Ollama: {error}"))?;
        if let Some(error) = data.get("error").and_then(|value| value.as_str()) {
            return Err(format!("Ollama: {error}"));
        }
        let message = data.get("message").cloned().unwrap_or_else(|| json!({}));
        let content = message
            .get("content")
            .and_then(|value| value.as_str())
            .unwrap_or("")
            .to_string();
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
                    "id": format!("call_{index}"),
                    "name": name,
                    "arguments": arguments,
                }));
            }
        }
        Ok(json!({"content": content, "tool_calls": calls}))
    } else {
        let url = openai_url(&provider.host);
        let mut body = json!({
            "model": provider.model,
            "messages": neutral_to_openai_messages(messages),
            "temperature": 0.4,
            "stream": false,
        });
        if let Some(tools) = tools {
            if !tools.is_empty() {
                body["tools"] = json!(tools);
                body["tool_choice"] = json!("auto");
            }
        }
        let mut request = client.post(&url).json(&body);
        if !provider.api_key.is_empty() {
            request = request.header("Authorization", format!("Bearer {}", provider.api_key));
        }
        let response = request
            .send()
            .await
            .map_err(|error| format!("OpenAI-совместимый API недоступен: {error}"))?;
        let status = response.status();
        let text = response.text().await.unwrap_or_default();
        if !status.is_success() {
            return Err(format!("API вернул HTTP {status}: {text}"));
        }
        let data: Value = serde_json::from_str(&text)
            .map_err(|error| format!("Некорректный ответ API: {error}"))?;
        let message = data
            .get("choices")
            .and_then(|value| value.get(0))
            .and_then(|value| value.get("message"))
            .cloned()
            .unwrap_or_else(|| json!({}));
        let content = if let Some(value) = message.get("content").and_then(|value| value.as_str()) {
            value.to_string()
        } else if let Some(parts) = message.get("content").and_then(|value| value.as_array()) {
            parts
                .iter()
                .filter_map(|part| part.get("text").and_then(|value| value.as_str()))
                .collect::<Vec<_>>()
                .join("\n")
        } else {
            String::new()
        };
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
                    .map(|value| value.to_string())
                    .unwrap_or_else(|| format!("call_{index}"));
                calls.push(json!({"id": id, "name": name, "arguments": arguments}));
            }
        }
        Ok(json!({"content": content, "tool_calls": calls}))
    }
}

pub async fn translate_image(
    provider: &Provider,
    image_base64: &str,
    target: &str,
) -> Result<String, String> {
    let client = client()?;
    let prompt = format!(
        "Ты — профессиональный переводчик китайских маньхуа на {target}. \
         На изображении находится реплика или несколько реплик. \
         Распознай текст, переведи его литературно и естественно, сохраняя эмоции и характер персонажа. \
         Верни только готовый перевод без пояснений и без исходного текста."
    );

    if provider.kind == "ollama" {
        let url = format!("{}/api/generate", provider.host.trim_end_matches('/'));
        let body = json!({
            "model": provider.model,
            "prompt": prompt,
            "images": [image_base64],
            "stream": false,
            "options": {"temperature": 0.2},
        });
        let response = client
            .post(&url)
            .json(&body)
            .send()
            .await
            .map_err(|error| format!("Ollama недоступна: {error}"))?;
        let status = response.status();
        let text = response.text().await.unwrap_or_default();
        if !status.is_success() {
            return Err(format!("Ollama вернула HTTP {status}: {text}"));
        }
        let data: Value = serde_json::from_str(&text)
            .map_err(|error| format!("Некорректный ответ Ollama: {error}"))?;
        if let Some(error) = data.get("error").and_then(|value| value.as_str()) {
            return Err(format!("Ollama: {error}"));
        }
        let answer = data
            .get("response")
            .and_then(|value| value.as_str())
            .unwrap_or("")
            .trim()
            .to_string();
        if answer.is_empty() {
            return Err("Модель вернула пустой ответ. Для OCR выберите мультимодальную модель (llava, qwen2.5-vl, minicpm-v).".into());
        }
        Ok(answer)
    } else {
        let url = openai_url(&provider.host);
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
        let mut request = client.post(&url).json(&body);
        if !provider.api_key.is_empty() {
            request = request.header("Authorization", format!("Bearer {}", provider.api_key));
        }
        let response = request
            .send()
            .await
            .map_err(|error| format!("OpenAI-совместимый API недоступен: {error}"))?;
        let status = response.status();
        let text = response.text().await.unwrap_or_default();
        if !status.is_success() {
            return Err(format!("API вернул HTTP {status}: {text}"));
        }
        let data: Value = serde_json::from_str(&text)
            .map_err(|error| format!("Некорректный ответ API: {error}"))?;
        let message = data
            .get("choices")
            .and_then(|value| value.get(0))
            .and_then(|value| value.get("message"))
            .cloned()
            .unwrap_or_else(|| json!({}));
        let answer = if let Some(value) = message.get("content").and_then(|value| value.as_str()) {
            value.to_string()
        } else {
            String::new()
        };
        if answer.trim().is_empty() {
            return Err("Модель вернула пустой ответ".into());
        }
        Ok(answer.trim().to_string())
    }
}
