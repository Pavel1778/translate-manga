use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct ProviderConfig {
    pub id: String,
    pub name: String,
    pub kind: String,
    pub base_url: String,
    pub model: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub max_tokens: Option<u32>,
}

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct RoleBinding {
    pub provider: String,
    pub model: String,
}

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct AiSettings {
    pub version: u32,
    pub active_provider: String,
    pub providers: Vec<ProviderConfig>,
    pub roles: BTreeMap<String, RoleBinding>,
}

const ALLOWED_KINDS: &[&str] = &[
    "ollama",
    "openai",
    "openrouter",
    "anthropic",
    "gemini",
    "custom",
];

fn default_ollama() -> ProviderConfig {
    ProviderConfig {
        id: "ollama".to_string(),
        name: "Ollama".to_string(),
        kind: "ollama".to_string(),
        base_url: "http://127.0.0.1:11434".to_string(),
        model: "qwen2.5".to_string(),
        max_tokens: None,
    }
}

impl Default for AiSettings {
    fn default() -> Self {
        let ollama = default_ollama();
        let mut roles = BTreeMap::new();
        for role in ["chat", "translate", "vision"] {
            roles.insert(
                role.to_string(),
                RoleBinding {
                    provider: ollama.id.clone(),
                    model: ollama.model.clone(),
                },
            );
        }
        Self {
            version: 1,
            active_provider: ollama.id.clone(),
            providers: vec![ollama],
            roles,
        }
    }
}

pub fn settings_path() -> Result<PathBuf, String> {
    let data_dir =
        dirs::data_dir().ok_or_else(|| "Не удалось определить каталог данных".to_string())?;
    let directory = data_dir.join("zato-pereveli-studio");
    std::fs::create_dir_all(&directory)
        .map_err(|error| format!("Не удалось создать каталог настроек: {error}"))?;
    Ok(directory.join("ai-settings.json"))
}

fn is_local_host(host: &str) -> bool {
    let host = host.trim_matches(['[', ']']).to_lowercase();
    if host.is_empty() {
        return false;
    }
    if host == "localhost" || host == "::1" || host == "0.0.0.0" || host == "127.0.0.1" {
        return true;
    }
    if host.ends_with(".local") || !host.contains('.') {
        return true;
    }
    if let Some(rest) = host.strip_prefix("10.") {
        return !rest.is_empty();
    }
    if let Some(rest) = host.strip_prefix("192.168.") {
        return !rest.is_empty();
    }
    if let Some(rest) = host.strip_prefix("172.") {
        if let Some(second) = rest
            .split('.')
            .next()
            .and_then(|value| value.parse::<u8>().ok())
        {
            return (16..=31).contains(&second);
        }
    }
    false
}

fn validate_base_url(value: &str) -> bool {
    let value = value.trim();
    if value.contains(char::is_whitespace) {
        return false;
    }
    if value.starts_with("https://") {
        return true;
    }
    let Some(rest) = value.strip_prefix("http://") else {
        return false;
    };
    let authority = rest.split('/').next().unwrap_or("");
    let authority = authority.rsplit('@').next().unwrap_or(authority);
    let host = if authority.starts_with('[') {
        authority.split(']').next().unwrap_or("")
    } else {
        authority.split(':').next().unwrap_or(authority)
    };
    is_local_host(host)
}

pub fn validate(settings: &AiSettings) -> Result<(), String> {
    if settings.providers.is_empty() {
        return Err("Нужен хотя бы один ИИ-провайдер".into());
    }
    let mut ids = std::collections::HashSet::new();
    for provider in &settings.providers {
        if provider.id.trim().is_empty() {
            return Err("У провайдера должен быть id".into());
        }
        if !ids.insert(provider.id.clone()) {
            return Err(format!("Провайдер с id {} указан дважды", provider.id));
        }
        if !ALLOWED_KINDS.contains(&provider.kind.as_str()) {
            return Err(format!("Неизвестный тип провайдера: {}", provider.kind));
        }
        if !validate_base_url(&provider.base_url) {
            return Err(format!(
                "Некорректный Base URL у {}: {}",
                provider.name, provider.base_url
            ));
        }
    }
    if !ids.contains(&settings.active_provider) {
        return Err("Активный провайдер отсутствует в списке".into());
    }
    for (role, binding) in &settings.roles {
        if !ids.contains(&binding.provider) {
            return Err(format!(
                "Роль {role} ссылается на неизвестного провайдера {}",
                binding.provider
            ));
        }
    }
    Ok(())
}

pub fn load_from(path: &Path) -> Result<AiSettings, String> {
    if !path.is_file() {
        return Ok(AiSettings::default());
    }
    let bytes = std::fs::read(path)
        .map_err(|error| format!("Не удалось прочитать настройки ИИ: {error}"))?;
    let mut settings: AiSettings = serde_json::from_slice(&bytes)
        .map_err(|error| format!("Повреждён файл настроек ИИ: {error}"))?;
    if settings.version == 0 {
        settings.version = 1;
    }
    validate(&settings)?;
    Ok(settings)
}

pub fn save_to(path: &Path, settings: &AiSettings) -> Result<(), String> {
    validate(settings)?;
    let bytes = serde_json::to_vec_pretty(settings)
        .map_err(|error| format!("Не удалось сериализовать настройки ИИ: {error}"))?;
    let temporary = path.with_extension("json.tmp");
    std::fs::write(&temporary, bytes)
        .map_err(|error| format!("Не удалось записать настройки ИИ: {error}"))?;
    std::fs::rename(&temporary, path)
        .map_err(|error| format!("Не удалось заменить настройки ИИ: {error}"))?;
    Ok(())
}

pub fn load() -> Result<AiSettings, String> {
    load_from(&settings_path()?)
}

pub fn save(settings: &AiSettings) -> Result<(), String> {
    save_to(&settings_path()?, settings)
}
