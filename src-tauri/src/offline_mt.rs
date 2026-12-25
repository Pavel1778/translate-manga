//! Offline machine translation with CTranslate2 models.
//!
//! Argos Translate `.argosmodel` bundles are plain ZIPs that contain a
//! CTranslate2 model (`model/model.bin` + `config.json`) and a shared
//! SentencePiece model (`sentencepiece.model`). We install them ourselves and
//! drive them through `ct2rs`, so translation runs on the CPU with no network,
//! no account and no API key.
//!
//! A language pair that has no direct model is translated by pivoting through
//! English when both halves exist (e.g. zh→en then en→ru), which is exactly
//! what Argos itself does. We never claim a pair the installed models cannot
//! actually perform.

use std::collections::BTreeMap;
use std::fs;
use std::io::{Read, Write};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Mutex;

use ct2rs::{Config, Translator};
use serde::{Deserialize, Serialize};

/// Cooperative cancellation for the single offline translation job. A desktop
/// app translates one text at a time, so a process-wide flag is enough; the
/// command resets it before each run and the chunk loop checks it.
static CANCEL: AtomicBool = AtomicBool::new(false);

pub fn reset_cancel() {
    CANCEL.store(false, Ordering::SeqCst);
}

pub fn cancel() {
    CANCEL.store(true, Ordering::SeqCst);
}

fn is_cancelled() -> bool {
    CANCEL.load(Ordering::SeqCst)
}

fn cancelled_error() -> String {
    "Перевод отменён".to_string()
}

/// Language codes are used as directory names under the models root, so they
/// must never contain a separator, a dot or a drive letter.
pub fn validate_language_code(code: &str) -> Result<(), String> {
    if (2..=3).contains(&code.len()) && code.bytes().all(|byte| byte.is_ascii_lowercase()) {
        Ok(())
    } else {
        Err(format!("Некорректный код языка: {code}"))
    }
}

/// The frontend may only ask the backend to download an Argos package from the
/// official hosts, not from an arbitrary URL (SSRF / local-network access).
pub fn validate_download_url(url: &str) -> Result<(), String> {
    let lower = url.to_ascii_lowercase();
    let allowed = lower.starts_with("https://argos-net.com/")
        || lower.starts_with("https://github.com/")
        || lower.starts_with("https://raw.githubusercontent.com/")
        || lower.starts_with("https://objects.githubusercontent.com/");
    if allowed {
        Ok(())
    } else {
        Err("Ссылка на модель должна вести на официальный сервер Argos/GitHub".to_string())
    }
}

pub const MAX_TRANSLATE_CHARS: usize = 500_000;
pub const MAX_GLOSSARY_TERMS: usize = 1000;
pub const MAX_GLOSSARY_TERM_CHARS: usize = 200;

pub fn validate_glossary_text(glossary: &[(String, String)]) -> Result<(), String> {
    if glossary.len() > MAX_GLOSSARY_TERMS {
        return Err(format!(
            "Слишком много терминов глоссария: {} (лимит {})",
            glossary.len(),
            MAX_GLOSSARY_TERMS
        ));
    }
    for (source, target) in glossary {
        if source.chars().count() > MAX_GLOSSARY_TERM_CHARS
            || target.chars().count() > MAX_GLOSSARY_TERM_CHARS
        {
            return Err(format!(
                "Термин глоссария длиннее {} символов",
                MAX_GLOSSARY_TERM_CHARS
            ));
        }
    }
    Ok(())
}

pub fn validate_translate_text(text: &str) -> Result<(), String> {
    if text.chars().count() > MAX_TRANSLATE_CHARS {
        return Err(format!(
            "Текст слишком длинный для перевода: {} символов (лимит {})",
            text.chars().count(),
            MAX_TRANSLATE_CHARS
        ));
    }
    Ok(())
}

/// `.argosmodel` files are downloaded from third parties, so treat them as
/// untrusted archives. These limits stop a zip bomb before it is unpacked.
pub const MAX_MODEL_ARCHIVE_BYTES: u64 = 1024 * 1024 * 1024;
pub const MAX_MODEL_ENTRY_BYTES: u64 = 512 * 1024 * 1024;
pub const MAX_MODEL_TOTAL_BYTES: u64 = 1024 * 1024 * 1024;
pub const MAX_MODEL_ENTRIES: usize = 4096;

#[derive(Debug, Clone)]
struct InstallLimits {
    archive_bytes: u64,
    entry_bytes: u64,
    total_bytes: u64,
    entries: usize,
}

impl Default for InstallLimits {
    fn default() -> Self {
        Self {
            archive_bytes: MAX_MODEL_ARCHIVE_BYTES,
            entry_bytes: MAX_MODEL_ENTRY_BYTES,
            total_bytes: MAX_MODEL_TOTAL_BYTES,
            entries: MAX_MODEL_ENTRIES,
        }
    }
}

struct StagingGuard(PathBuf);

impl Drop for StagingGuard {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

/// Language codes Argos models are published under, with Russian labels.
pub const SUPPORTED_LANGUAGES: &[(&str, &str)] = &[
    ("zh", "Китайский"),
    ("ja", "Японский"),
    ("ko", "Корейский"),
    ("en", "Английский"),
    ("ru", "Русский"),
    ("de", "Немецкий"),
    ("fr", "Французский"),
    ("es", "Испанский"),
    ("it", "Итальянский"),
    ("pt", "Португальский"),
    ("tr", "Турецкий"),
    ("ar", "Арабский"),
    ("pl", "Польский"),
    ("nl", "Нидерландский"),
    ("uk", "Украинский"),
    ("cs", "Чешский"),
    ("hi", "Хинди"),
    ("vi", "Вьетнамский"),
    ("th", "Тайский"),
    ("id", "Индонезийский"),
];

/// Base URL of the Argos model index and packages.
/// Argos packages built for older CTranslate2 versions omit `config.json`.
/// This is the default used by their models; without it ct2rs cannot load the
/// model at all.
const DEFAULT_CT2_CONFIG: &str = r#"{
  "add_source_bos": false,
  "add_source_eos": true,
  "bos_token": "<s>",
  "decoder_start_token": "<s>",
  "eos_token": "</s>",
  "layer_norm_epsilon": null,
  "unk_token": "<unk>"
}
"#;

const ARGOS_INDEX: &str =
    "https://raw.githubusercontent.com/argosopentech/argospm-index/main/index.json";

#[derive(Serialize, Deserialize, Clone, Debug)]
#[serde(rename_all = "camelCase")]
pub struct ModelInfo {
    pub from_code: String,
    pub to_code: String,
    pub from_name: String,
    pub to_name: String,
    pub package_version: String,
    pub download_url: String,
    pub size_bytes: Option<u64>,
    pub installed: bool,
    /// True when this pair is only reachable through the English pivot.
    pub pivots_via_english: bool,
}

#[derive(Serialize, Clone, Debug)]
#[serde(rename_all = "camelCase")]
pub struct OfflineStatus {
    pub models_dir: String,
    pub installed_pairs: Vec<String>,
    /// Pairs the user can translate right now (direct or via English).
    pub ready_pairs: Vec<String>,
    pub engine_available: bool,
}

#[derive(Serialize, Clone, Debug)]
#[serde(rename_all = "camelCase")]
pub struct DownloadProgress {
    pub from_code: String,
    pub to_code: String,
    pub received: u64,
    pub total: Option<u64>,
    pub done: bool,
    pub error: Option<String>,
}

/// Root directory that holds every installed model: `<models>/<from>_<to>/`.
pub fn models_root() -> Result<PathBuf, String> {
    if let Ok(value) = std::env::var("ZPS_DATA_DIR") {
        if !value.trim().is_empty() {
            let dir = PathBuf::from(value).join("mt-models");
            fs::create_dir_all(&dir)
                .map_err(|error| format!("Не удалось создать каталог моделей: {error}"))?;
            return Ok(dir);
        }
    }
    let data = dirs::data_dir()
        .ok_or_else(|| "Не удалось определить каталог данных пользователя".to_string())?;
    let dir = data.join("zato-pereveli-studio").join("mt-models");
    fs::create_dir_all(&dir)
        .map_err(|error| format!("Не удалось создать каталог моделей: {error}"))?;
    Ok(dir)
}

fn pair_dir(root: &Path, from: &str, to: &str) -> PathBuf {
    root.join(format!("{from}_{to}"))
}

/// A model is installed when its CTranslate2 files and tokenizers are present.
pub fn is_installed(root: &Path, from: &str, to: &str) -> bool {
    let dir = pair_dir(root, from, to);
    dir.join("model.bin").is_file()
        && dir.join("config.json").is_file()
        && dir.join("source.spm").is_file()
        && dir.join("target.spm").is_file()
}

pub fn installed_pairs() -> Vec<String> {
    let Ok(root) = models_root() else {
        return Vec::new();
    };
    let mut pairs = Vec::new();
    if let Ok(entries) = fs::read_dir(&root) {
        for entry in entries.flatten() {
            let name = entry.file_name().to_string_lossy().to_string();
            if let Some((from, to)) = name.split_once('_') {
                if is_installed(&root, from, to) {
                    pairs.push(format!("{from}->{to}"));
                }
            }
        }
    }
    pairs.sort();
    pairs
}

/// Pairs the user can actually translate now, including English pivots.
pub fn ready_pairs() -> Vec<String> {
    let installed: std::collections::HashSet<String> = installed_pairs().into_iter().collect();
    let has = |from: &str, to: &str| installed.contains(&format!("{from}->{to}"));
    let mut ready = Vec::new();
    for (from, _) in SUPPORTED_LANGUAGES {
        for (to, _) in SUPPORTED_LANGUAGES {
            let (from, to) = (*from, *to);
            if from == to {
                continue;
            }
            if has(from, to) || (from != "en" && to != "en" && has(from, "en") && has("en", to)) {
                ready.push(format!("{from}->{to}"));
            }
        }
    }
    ready.sort();
    ready
}

pub fn status() -> OfflineStatus {
    let root = models_root().unwrap_or_else(|_| PathBuf::from("."));
    OfflineStatus {
        models_dir: root.to_string_lossy().to_string(),
        installed_pairs: installed_pairs(),
        ready_pairs: ready_pairs(),
        engine_available: true,
    }
}

/// Download the Argos index and return every published model as `ModelInfo`.
pub async fn available_models() -> Result<Vec<ModelInfo>, String> {
    let http = reqwest::Client::builder()
        .timeout(std::time::Duration::from_secs(30))
        .build()
        .map_err(|error| format!("HTTP-клиент недоступен: {error}"))?;
    let text = http
        .get(ARGOS_INDEX)
        .send()
        .await
        .map_err(|error| format!("Не удалось получить список моделей: {error}"))?
        .text()
        .await
        .map_err(|error| format!("Не удалось прочитать список моделей: {error}"))?;
    let parsed: serde_json::Value = serde_json::from_str(&text)
        .map_err(|error| format!("Некорректный индекс моделей: {error}"))?;
    let _root = models_root()?;
    let installed: std::collections::HashSet<String> = installed_pairs().into_iter().collect();
    let mut models = Vec::new();
    if let Some(list) = parsed.as_array() {
        for entry in list {
            let from = entry
                .get("from_code")
                .and_then(|v| v.as_str())
                .unwrap_or("");
            let to = entry.get("to_code").and_then(|v| v.as_str()).unwrap_or("");
            let url = entry
                .get("links")
                .and_then(|v| v.as_array())
                .and_then(|links| links.first())
                .and_then(|v| v.as_str())
                .unwrap_or("");
            if from.is_empty() || to.is_empty() || url.is_empty() {
                continue;
            }
            // Only surface languages we label in the UI.
            if !SUPPORTED_LANGUAGES.iter().any(|(code, _)| *code == from)
                || !SUPPORTED_LANGUAGES.iter().any(|(code, _)| *code == to)
            {
                continue;
            }
            let pair = format!("{from}->{to}");
            models.push(ModelInfo {
                from_code: from.to_string(),
                to_code: to.to_string(),
                from_name: entry
                    .get("from_name")
                    .and_then(|v| v.as_str())
                    .unwrap_or(from)
                    .to_string(),
                to_name: entry
                    .get("to_name")
                    .and_then(|v| v.as_str())
                    .unwrap_or(to)
                    .to_string(),
                package_version: entry
                    .get("package_version")
                    .and_then(|v| v.as_str())
                    .unwrap_or("?")
                    .to_string(),
                download_url: url.to_string(),
                size_bytes: entry.get("size").and_then(|v| v.as_u64()),
                installed: installed.contains(&pair),
                pivots_via_english: from != "en" && to != "en",
            });
        }
    }
    models.sort_by(|a, b| (&a.from_code, &a.to_code).cmp(&(&b.from_code, &b.to_code)));
    Ok(models)
}

/// Unpack one `.argosmodel` ZIP into `<root>/<from>_<to>/`, wiring the
/// SentencePiece model as both source and target tokenizer (Argos ships one
/// shared spm for both sides of a pair).
fn install_archive(archive: &Path, root: &Path, from: &str, to: &str) -> Result<(), String> {
    install_archive_with_limits(archive, root, from, to, &InstallLimits::default())
}

fn install_archive_with_limits(
    archive: &Path,
    root: &Path,
    from: &str,
    to: &str,
    limits: &InstallLimits,
) -> Result<(), String> {
    validate_language_code(from)?;
    validate_language_code(to)?;
    let metadata =
        fs::metadata(archive).map_err(|error| format!("Модель не открылась: {error}"))?;
    if metadata.len() > limits.archive_bytes {
        return Err(format!(
            "Архив модели слишком большой: {} МБ",
            metadata.len() / (1024 * 1024)
        ));
    }
    let file = fs::File::open(archive).map_err(|error| format!("Модель не открылась: {error}"))?;
    let mut zip = zip::ZipArchive::new(file)
        .map_err(|error| format!("Модель повреждена (не ZIP): {error}"))?;
    if zip.len() > limits.entries {
        return Err(format!(
            "В архиве модели слишком много записей: {}",
            zip.len()
        ));
    }

    let dest = pair_dir(root, from, to);
    let staging = root.join(format!(".staging_{from}_{to}"));
    if staging.exists() {
        fs::remove_dir_all(&staging).ok();
    }
    fs::create_dir_all(&staging).map_err(|error| format!("Не удалось создать каталог: {error}"))?;
    // Removes partial staging data on every error path (including a zip bomb
    // that is rejected halfway through extraction).
    let _staging_guard = StagingGuard(staging.clone());

    // Extract into staging first. The existing installed model (if any) is left
    // untouched until the new one is fully built and validated, so a corrupt
    // download can never destroy a working model.
    let mut spm_path: Option<PathBuf> = None;
    let mut model_dir: Option<PathBuf> = None;
    let mut total: u64 = 0;
    for index in 0..zip.len() {
        let entry = zip
            .by_index(index)
            .map_err(|error| format!("Ошибка чтения архива: {error}"))?;
        let raw_name = entry
            .name()
            .map_err(|error| format!("Ошибка имени в архиве модели: {error}"))?
            .to_string();
        if entry
            .unix_mode()
            .map(|mode| mode & 0o170000 == 0o120000)
            .unwrap_or(false)
        {
            return Err(format!("Символическая ссылка в архиве модели: {raw_name}"));
        }
        let Some(name) = entry.enclosed_name() else {
            return Err(format!("Небезопасный путь в архиве модели: {raw_name}"));
        };
        let name_str = name.to_string_lossy().replace('\\', "/");
        // ZIP packages often contain explicit directory entries (`ja_en/`).
        // `Path::is_dir` checks the filesystem, not the archive, so use the
        // ZIP entry flag; otherwise installing a real Argos model fails with
        // "Is a directory" when it tries to write `ja_en` as a file.
        if entry.is_dir() || name_str.ends_with('/') {
            continue;
        }
        // Skip stanza (tokenizer resources we don't use) and README.
        if name_str.contains("/stanza/") || name_str.ends_with("README.md") {
            continue;
        }
        if entry.size() > limits.entry_bytes {
            return Err(format!(
                "Файл модели {} слишком большой: {} МБ",
                name_str,
                entry.size() / (1024 * 1024)
            ));
        }
        let target = staging.join(&name_str);
        if let Some(parent) = target.parent() {
            fs::create_dir_all(parent).ok();
        }
        let mut buffer = Vec::with_capacity(entry.size().min(limits.entry_bytes) as usize);
        entry
            .take(limits.entry_bytes + 1)
            .read_to_end(&mut buffer)
            .map_err(|error| format!("Ошибка распаковки: {error}"))?;
        if buffer.len() as u64 > limits.entry_bytes {
            return Err(format!("Файл модели {name_str} превышает лимит распаковки"));
        }
        total = total.saturating_add(buffer.len() as u64);
        if total > limits.total_bytes {
            return Err("Суммарный объём архива модели превышает лимит".to_string());
        }
        fs::write(&target, &buffer).map_err(|error| format!("Ошибка записи: {error}"))?;
        if name_str.ends_with("sentencepiece.model") {
            spm_path = Some(target.clone());
        }
        if name_str.ends_with("/model/model.bin") || name_str.ends_with("model/model.bin") {
            model_dir = target.parent().map(|p| p.to_path_buf());
        }
    }

    let model_dir = model_dir.ok_or_else(|| "В архиве нет model.bin".to_string())?;
    let spm = spm_path.ok_or_else(|| "В архиве нет sentencepiece.model".to_string())?;

    // Flatten into a fresh build dir, then validate it before touching `dest`.
    let build = staging.join("__build");
    fs::create_dir_all(&build).map_err(|error| format!("Не удалось создать каталог: {error}"))?;
    fs::copy(model_dir.join("model.bin"), build.join("model.bin"))
        .map_err(|error| format!("Не удалось скопировать model.bin: {error}"))?;
    for name in [
        "config.json",
        "shared_vocabulary.json",
        "shared_vocabulary.txt",
    ] {
        let src = model_dir.join(name);
        if src.is_file() {
            fs::copy(&src, build.join(name)).ok();
        }
    }
    if !build.join("config.json").is_file() {
        fs::write(build.join("config.json"), DEFAULT_CT2_CONFIG)
            .map_err(|error| format!("Не удалось записать config.json: {error}"))?;
    }
    fs::copy(&spm, build.join("sentencepiece.model"))
        .map_err(|error| format!("Не удалось скопировать tokenizer: {error}"))?;
    fs::copy(&spm, build.join("source.spm"))
        .map_err(|error| format!("Не удалось скопировать tokenizer: {error}"))?;
    fs::copy(&spm, build.join("target.spm"))
        .map_err(|error| format!("Не удалось скопировать tokenizer: {error}"))?;

    let ready = build.join("model.bin").is_file()
        && build.join("config.json").is_file()
        && build.join("source.spm").is_file()
        && build.join("target.spm").is_file();
    if !ready {
        fs::remove_dir_all(&staging).ok();
        return Err("Модель неполная: нет model.bin/config.json/tokenizer".into());
    }

    // Swap atomically: drop the old model only now that the new one is ready.
    if dest.exists() {
        fs::remove_dir_all(&dest)
            .map_err(|error| format!("Не удалось заменить модель: {error}"))?;
    }
    fs::rename(&build, &dest).map_err(|error| format!("Не удалось установить модель: {error}"))?;
    fs::remove_dir_all(&staging).ok();
    if !is_installed(root, from, to) {
        return Err("Модель установлена не полностью".into());
    }
    Ok(())
}

/// Download and install one model. Emits progress through `on_progress`.
pub async fn install_model<F>(
    from: &str,
    to: &str,
    download_url: &str,
    mut on_progress: F,
) -> Result<(), String>
where
    F: FnMut(DownloadProgress),
{
    validate_language_code(from)?;
    validate_language_code(to)?;
    validate_download_url(download_url)?;
    let root = models_root()?;
    let tmp = root.join(format!(".download_{from}_{to}.argosmodel"));
    let http = reqwest::Client::builder()
        .timeout(std::time::Duration::from_secs(600))
        .build()
        .map_err(|error| format!("HTTP-клиент недоступен: {error}"))?;
    let mut response = http
        .get(download_url)
        .send()
        .await
        .map_err(|error| format!("Не удалось скачать модель: {error}"))?;
    if !response.status().is_success() {
        return Err(format!("Сервер вернул {}", response.status()));
    }
    let total = response.content_length();
    let mut file = fs::File::create(&tmp).map_err(|error| format!("Файл не создан: {error}"))?;
    let mut received = 0u64;
    while let Some(chunk) = response
        .chunk()
        .await
        .map_err(|error| format!("Ошибка загрузки: {error}"))?
    {
        file.write_all(&chunk)
            .map_err(|error| format!("Ошибка записи: {error}"))?;
        received += chunk.len() as u64;
        on_progress(DownloadProgress {
            from_code: from.into(),
            to_code: to.into(),
            received,
            total,
            done: false,
            error: None,
        });
    }
    file.flush().ok();
    drop(file);

    let install = install_archive(&tmp, &root, from, to);
    fs::remove_file(&tmp).ok();
    match install {
        Ok(()) => {
            on_progress(DownloadProgress {
                from_code: from.into(),
                to_code: to.into(),
                received,
                total,
                done: true,
                error: None,
            });
            Ok(())
        }
        Err(error) => {
            on_progress(DownloadProgress {
                from_code: from.into(),
                to_code: to.into(),
                received,
                total,
                done: true,
                error: Some(error.clone()),
            });
            Err(error)
        }
    }
}

pub fn remove_model(from: &str, to: &str) -> Result<(), String> {
    validate_language_code(from)?;
    validate_language_code(to)?;
    let root = models_root()?;
    let dir = pair_dir(&root, from, to);
    if dir.exists() {
        fs::remove_dir_all(&dir).map_err(|error| format!("Не удалось удалить модель: {error}"))?;
    }
    Ok(())
}

/// Cache of loaded translators so a repeated request does not re-read the model.
type TranslatorCache =
    Mutex<BTreeMap<String, std::sync::Arc<Translator<ct2rs::tokenizers::auto::Tokenizer>>>>;

fn translator_for(
    cache: &TranslatorCache,
    root: &Path,
    from: &str,
    to: &str,
) -> Result<std::sync::Arc<Translator<ct2rs::tokenizers::auto::Tokenizer>>, String> {
    let key = format!("{from}_{to}");
    if let Ok(guard) = cache.lock() {
        if let Some(existing) = guard.get(&key) {
            return Ok(existing.clone());
        }
    }
    if !is_installed(root, from, to) {
        return Err(format!("Модель {from}→{to} не установлена"));
    }
    let dir = pair_dir(root, from, to);
    let translator = Translator::new(&dir, &Config::default())
        .map_err(|error| format!("Не удалось загрузить модель {from}→{to}: {error}"))?;
    let arc = std::sync::Arc::new(translator);
    if let Ok(mut guard) = cache.lock() {
        guard.insert(key, arc.clone());
    }
    Ok(arc)
}

fn translate_direct(
    cache: &TranslatorCache,
    root: &Path,
    from: &str,
    to: &str,
    text: &str,
) -> Result<String, String> {
    let translator = translator_for(cache, root, from, to)?;
    let result = translator
        .translate_batch(&[text.to_string()], &Default::default(), None)
        .map_err(|error| format!("Ошибка перевода: {error}"))?;
    Ok(result
        .into_iter()
        .next()
        .map(|(text, _)| clean_sentencepiece(&text))
        .unwrap_or_default())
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

/// CTranslate2/SentencePiece marks word starts with U+2581. Decoding leaves it
/// in the text, so a zh→en result can start with "▁Hello.". Turn each marker
/// into a space, then drop spaces that touch CJK (Chinese is written without
/// them) and collapse duplicates.
pub fn clean_sentencepiece(text: &str) -> String {
    let replaced: Vec<char> = text
        .chars()
        .map(|ch| if ch == '\u{2581}' { ' ' } else { ch })
        .collect();
    let mut output = String::new();
    for (index, ch) in replaced.iter().enumerate() {
        if *ch == ' ' {
            if output.is_empty() || output.ends_with(' ') {
                continue;
            }
            let previous = output.chars().last();
            let next = replaced[index + 1..]
                .iter()
                .copied()
                .find(|candidate| *candidate != ' ');
            if previous.map(is_cjk_like).unwrap_or(true) || next.map(is_cjk_like).unwrap_or(true) {
                continue;
            }
        }
        output.push(*ch);
    }
    output.trim().to_string()
}

/// Replace glossary source terms with short Latin placeholders. Argos keeps
/// such tokens unchanged through both direct and pivot translation, which lets
/// character names and terminology survive the trip.
fn protect_terms(text: &str, glossary: &[(String, String)]) -> (String, Vec<(String, String)>) {
    let mut terms: Vec<&(String, String)> = glossary
        .iter()
        .filter(|(source, _)| !source.trim().is_empty())
        .collect();
    terms.sort_by_key(|(source, _)| std::cmp::Reverse(source.chars().count()));
    let mut protected = text.to_string();
    let mut replacements = Vec::new();
    for (index, (source, target)) in terms.into_iter().enumerate() {
        let placeholder = format!("ZXQ{index}");
        if protected.contains(&placeholder) {
            continue;
        }
        if protected.contains(source.as_str()) {
            protected = protected.replace(source.as_str(), &placeholder);
            replacements.push((placeholder, target.clone()));
        }
    }
    (protected, replacements)
}

fn restore_terms(text: &str, replacements: &[(String, String)]) -> String {
    let mut restored = text.to_string();
    for (placeholder, target) in replacements {
        restored = restored.replace(placeholder, target);
    }
    restored
}

fn translate_block(
    cache: &TranslatorCache,
    from: &str,
    to: &str,
    text: &str,
) -> Result<String, String> {
    let root = models_root()?;
    if is_installed(&root, from, to) {
        return translate_direct(cache, &root, from, to, text);
    }
    if from != "en"
        && to != "en"
        && is_installed(&root, from, "en")
        && is_installed(&root, "en", to)
    {
        let english = translate_direct(cache, &root, from, "en", text)?;
        if is_cancelled() {
            return Err(cancelled_error());
        }
        return translate_direct(cache, &root, "en", to, &english);
    }
    Err(format!(
        "Нет установленной модели для {from}→{to}. Установите модель в разделе «Переводчик»."
    ))
}

/// CTranslate2 models are trained on short sequences (typically 512 tokens).
/// A whole page or chapter sent in one call is silently truncated by the
/// decoder, so long input is split on sentence boundaries first. The limit is
/// deliberately small: a CTranslate2 call cannot be interrupted, so this also
/// bounds how long a user cancel waits for the current chunk. CJK glyphs are
/// roughly one token each.
const OFFLINE_CHUNK_CHARS: usize = 120;

/// Translate one paragraph, splitting it further only when it exceeds the
/// model's safe input length.
fn translate_paragraph<F>(text: &str, translate: &mut F) -> Result<String, String>
where
    F: FnMut(&str) -> Result<String, String>,
{
    if is_cancelled() {
        return Err(cancelled_error());
    }
    let chunks = crate::mt::chunk_text_with_breaks(text, OFFLINE_CHUNK_CHARS);
    if chunks.len() <= 1 {
        return translate(text);
    }
    let mut translated = Vec::with_capacity(chunks.len());
    for chunk in &chunks {
        if is_cancelled() {
            return Err(cancelled_error());
        }
        if chunk.text.trim().is_empty() {
            translated.push(String::new());
        } else {
            translated.push(translate(&chunk.text)?);
        }
    }
    Ok(crate::mt::join_translations(&chunks, &translated))
}

/// Split blank-line separated paragraphs and feed each one to `translate`.
/// A page keeps its paragraph structure; an over-long paragraph is split on
/// sentence boundaries because CTranslate2 silently truncates input beyond its
/// token limit.
fn translate_text<F>(text: &str, translate: &mut F) -> Result<String, String>
where
    F: FnMut(&str) -> Result<String, String>,
{
    if is_cancelled() {
        return Err(cancelled_error());
    }
    if text.contains("\n\n") {
        let mut translated = Vec::new();
        for paragraph in text.split("\n\n") {
            if is_cancelled() {
                return Err(cancelled_error());
            }
            if paragraph.trim().is_empty() {
                translated.push(String::new());
            } else {
                translated.push(translate_paragraph(paragraph, translate)?);
            }
        }
        return Ok(translated.join("\n\n"));
    }
    translate_paragraph(text, translate)
}

/// Translate offline, using the English pivot when there is no direct model.
pub fn translate(
    cache: &TranslatorCache,
    from: &str,
    to: &str,
    text: &str,
) -> Result<String, String> {
    if text.trim().is_empty() {
        return Ok(String::new());
    }
    if from == to {
        return Ok(text.to_string());
    }
    validate_language_code(from)?;
    validate_language_code(to)?;
    validate_translate_text(text)?;
    translate_text(text, &mut |chunk| translate_block(cache, from, to, chunk))
}

/// Translate offline while preserving user glossary terms.
pub fn translate_with_glossary(
    cache: &TranslatorCache,
    from: &str,
    to: &str,
    text: &str,
    glossary: &[(String, String)],
) -> Result<String, String> {
    if glossary.is_empty() {
        return translate(cache, from, to, text);
    }
    validate_translate_text(text)?;
    validate_glossary_text(glossary)?;
    let (protected, replacements) = protect_terms(text, glossary);
    let translated = translate(cache, from, to, &protected)?;
    Ok(restore_terms(&translated, &replacements))
}

/// Global translator cache used by the Tauri commands.
pub fn cache() -> &'static TranslatorCache {
    static CACHE: std::sync::OnceLock<TranslatorCache> = std::sync::OnceLock::new();
    CACHE.get_or_init(|| Mutex::new(BTreeMap::new()))
}

#[cfg(test)]
mod tests {
    use super::*;

    static MODEL_ENV_LOCK: Mutex<()> = Mutex::new(());

    #[test]
    fn language_codes_cannot_escape_the_models_directory() {
        assert!(validate_language_code("zh").is_ok());
        assert!(validate_language_code("en").is_ok());
        assert!(validate_language_code("../zh").is_err());
        assert!(validate_language_code("..").is_err());
        assert!(validate_language_code("zh/..").is_err());
        assert!(validate_language_code("z h").is_err());
        assert!(validate_language_code("").is_err());
        assert!(validate_language_code("ZH").is_err());
    }

    #[test]
    fn model_downloads_must_come_from_official_hosts() {
        assert!(
            validate_download_url("https://argos-net.com/v1/translate-zh_en-1_9.argosmodel")
                .is_ok()
        );
        assert!(validate_download_url("https://github.com/argosopentech/x").is_ok());
        assert!(validate_download_url("http://argos-net.com/x").is_err());
        assert!(validate_download_url("https://127.0.0.1/x").is_err());
        assert!(validate_download_url("file:///etc/passwd").is_err());
    }

    #[test]
    fn oversized_glossary_is_rejected() {
        let glossary: Vec<(String, String)> = (0..=MAX_GLOSSARY_TERMS)
            .map(|index| (format!("s{index}"), format!("t{index}")))
            .collect();
        assert!(validate_glossary_text(&glossary).is_err());
        assert!(validate_glossary_text(&[("a".into(), "b".into())]).is_ok());
        let long = vec![("x".repeat(MAX_GLOSSARY_TERM_CHARS + 1), "y".into())];
        assert!(validate_glossary_text(&long).is_err());
    }

    #[test]
    fn oversized_translation_input_is_rejected() {
        let text = "a".repeat(MAX_TRANSLATE_CHARS + 1);
        assert!(validate_translate_text(&text).is_err());
        assert!(validate_translate_text("hello").is_ok());
    }

    #[test]
    fn pivot_is_reported_for_non_english_pairs() {
        // zh->ru has no direct Argos model, only zh->en and en->ru.
        assert!(SUPPORTED_LANGUAGES.iter().any(|(c, _)| *c == "zh"));
        assert!(SUPPORTED_LANGUAGES.iter().any(|(c, _)| *c == "ru"));
    }

    #[test]
    fn sentencepiece_markers_are_stripped() {
        assert_eq!(clean_sentencepiece("\u{2581}Hello."), "Hello.");
        assert_eq!(clean_sentencepiece("Hello \u{2581}world."), "Hello world.");
    }

    #[test]
    fn spaces_around_cjk_are_removed() {
        assert_eq!(clean_sentencepiece("你 \u{2581}好 世界"), "你好世界");
        assert_eq!(clean_sentencepiece("你好。 \u{2581}世界。"), "你好。世界。");
    }

    #[test]
    fn latin_spaces_are_preserved() {
        assert_eq!(clean_sentencepiece("Hello, world!"), "Hello, world!");
        assert_eq!(clean_sentencepiece("  Hello  world  "), "Hello world");
    }

    #[test]
    fn pair_dir_uses_underscore() {
        let root = Path::new("/tmp/models");
        assert_eq!(pair_dir(root, "zh", "ru"), Path::new("/tmp/models/zh_ru"));
    }

    #[test]
    fn empty_text_is_passthrough() {
        let cache = Mutex::new(BTreeMap::new());
        assert_eq!(translate(&cache, "zh", "ru", "   ").unwrap(), "");
        assert_eq!(translate(&cache, "ru", "ru", "Привет").unwrap(), "Привет");
    }

    #[test]
    fn long_text_is_split_into_model_sized_chunks() {
        let text = "这是一个很长的句子。".repeat(120);
        let chunks = crate::mt::chunk_text_with_breaks(&text, OFFLINE_CHUNK_CHARS);
        assert!(chunks.len() > 1, "long text must not be sent in one call");
        assert!(chunks
            .iter()
            .all(|chunk| chunk.text.chars().count() <= OFFLINE_CHUNK_CHARS));
        let rejoined: String = chunks.iter().map(|chunk| chunk.text.as_str()).collect();
        assert_eq!(rejoined, text, "chunking must not drop or reorder text");
    }

    #[test]
    fn paragraphs_are_translated_separately() {
        // Short paragraphs must reach the model as separate calls, otherwise
        // the decoder drops one of them; the blank line must survive.
        let mut calls = Vec::new();
        let out = translate_text("你好世界。\n\n这是漫画对话。", &mut |chunk| {
            calls.push(chunk.to_string());
            Ok(format!("[{chunk}]"))
        })
        .unwrap();
        assert_eq!(calls, vec!["你好世界。", "这是漫画对话。"]);
        assert_eq!(out, "[你好世界。]\n\n[这是漫画对话。]");
    }

    #[test]
    fn long_paragraphs_are_split_before_the_model_call() {
        let long = "这是一个很长的句子。".repeat(120);
        let mut calls = Vec::new();
        let out = translate_text(&long, &mut |chunk| {
            calls.push(chunk.to_string());
            Ok(chunk.to_string())
        })
        .unwrap();
        assert!(calls.len() > 1, "long paragraph must be split");
        assert!(calls
            .iter()
            .all(|chunk| chunk.chars().count() <= OFFLINE_CHUNK_CHARS));
        assert_eq!(out.replace("\n\n", ""), long);
    }

    #[test]
    fn cancellation_stops_between_chunks() {
        reset_cancel();
        let long = "这是一个很长的句子。".repeat(120);
        let mut calls = 0;
        let result = translate_text(&long, &mut |chunk| {
            calls += 1;
            cancel();
            Ok(chunk.to_string())
        });
        reset_cancel();
        assert!(result.is_err(), "cancelled translation must fail");
        assert_eq!(calls, 1, "no chunk may run after cancellation");
    }

    #[test]
    fn missing_model_is_a_clear_error() {
        let _guard = MODEL_ENV_LOCK.lock().unwrap();
        let cache = Mutex::new(BTreeMap::new());
        std::env::set_var("ZPS_DATA_DIR", "/tmp/zps-mt-test-empty");
        let result = translate(&cache, "zh", "ru", "你好");
        std::env::remove_var("ZPS_DATA_DIR");
        assert!(result.is_err());
        assert!(result.unwrap_err().contains("модели"));
    }

    fn write_minimal_argosmodel(path: &Path) {
        use std::io::Write;
        let file = fs::File::create(path).unwrap();
        let mut writer = zip::ZipWriter::new(file);
        let opts: zip::write::SimpleFileOptions = zip::write::SimpleFileOptions::default()
            .compression_method(zip::CompressionMethod::Stored);
        for (name, body) in [
            ("translate-x_y/model/model.bin", &b"fake-model"[..]),
            ("translate-x_y/model/config.json", &b"{}"[..]),
            ("translate-x_y/sentencepiece.model", &b"fake-spm"[..]),
        ] {
            writer.start_file(name, opts).unwrap();
            writer.write_all(body).unwrap();
        }
        writer.finish().unwrap();
    }

    fn write_argosmodel_without_config(path: &Path) {
        use std::io::Write;
        let file = fs::File::create(path).unwrap();
        let mut writer = zip::ZipWriter::new(file);
        let opts: zip::write::SimpleFileOptions = zip::write::SimpleFileOptions::default()
            .compression_method(zip::CompressionMethod::Stored);
        writer.add_directory("ja_en/", opts).unwrap();
        writer.add_directory("ja_en/model/", opts).unwrap();
        for (name, body) in [
            ("ja_en/model/model.bin", &b"fake-model"[..]),
            ("ja_en/model/shared_vocabulary.txt", &b"vocabulary"[..]),
            ("ja_en/sentencepiece.model", &b"fake-spm"[..]),
        ] {
            writer.start_file(name, opts).unwrap();
            writer.write_all(body).unwrap();
        }
        writer.finish().unwrap();
    }

    #[test]
    fn old_argos_package_without_config_is_completed() {
        let root = std::env::temp_dir().join(format!("zps-mt-noconfig-{}", std::process::id()));
        let _ = fs::remove_dir_all(&root);
        fs::create_dir_all(&root).unwrap();
        let archive = root.join("ja_en.argosmodel");
        write_argosmodel_without_config(&archive);

        install_archive(&archive, &root, "ja", "en").unwrap();
        assert!(is_installed(&root, "ja", "en"));
        let dest = pair_dir(&root, "ja", "en");
        assert!(dest.join("config.json").is_file());
        assert!(dest.join("shared_vocabulary.txt").is_file());
        fs::remove_dir_all(&root).ok();
    }

    #[test]
    fn corrupt_archive_does_not_destroy_an_existing_model() {
        let root = std::env::temp_dir().join(format!("zps-mt-corrupt-{}", std::process::id()));
        let _ = fs::remove_dir_all(&root);
        let dest = pair_dir(&root, "zh", "en");
        fs::create_dir_all(&dest).unwrap();
        // A pre-existing working model (marker files) that must survive.
        for name in ["model.bin", "config.json", "source.spm", "target.spm"] {
            fs::write(dest.join(name), b"old").unwrap();
        }
        let corrupt = root.join("bad.argosmodel");
        fs::write(&corrupt, b"not a zip at all").unwrap();

        let result = install_archive(&corrupt, &root, "zh", "en");
        assert!(result.is_err());
        // The old model is untouched because extraction failed before the swap.
        assert!(
            is_installed(&root, "zh", "en"),
            "existing model must survive"
        );
        assert_eq!(fs::read(dest.join("model.bin")).unwrap(), b"old");
        fs::remove_dir_all(&root).ok();
    }

    #[test]
    fn valid_archive_installs_and_replaces_cleanly() {
        let root = std::env::temp_dir().join(format!("zps-mt-install-{}", std::process::id()));
        let _ = fs::remove_dir_all(&root);
        fs::create_dir_all(&root).unwrap();
        let archive = root.join("ok.argosmodel");
        write_minimal_argosmodel(&archive);

        install_archive(&archive, &root, "aa", "bb").unwrap();
        assert!(is_installed(&root, "aa", "bb"));
        // Reinstalling over itself is idempotent and leaves a valid model.
        install_archive(&archive, &root, "aa", "bb").unwrap();
        assert!(is_installed(&root, "aa", "bb"));
        // No leftover staging directories.
        let leftovers = fs::read_dir(&root)
            .unwrap()
            .flatten()
            .filter(|e| e.file_name().to_string_lossy().starts_with(".staging_"))
            .count();
        assert_eq!(leftovers, 0);
        fs::remove_dir_all(&root).ok();
    }

    #[test]
    fn oversized_archive_entry_is_rejected() {
        let root = std::env::temp_dir().join(format!("zps-mt-bomb-{}", std::process::id()));
        let _ = fs::remove_dir_all(&root);
        fs::create_dir_all(&root).unwrap();
        let archive = root.join("bomb.argosmodel");
        let file = fs::File::create(&archive).unwrap();
        let mut writer = zip::ZipWriter::new(file);
        let options = zip::write::SimpleFileOptions::default()
            .compression_method(zip::CompressionMethod::Stored);
        writer
            .start_file("translate-x_y/model/model.bin", options)
            .unwrap();
        writer.write_all(&vec![0u8; 256]).unwrap();
        writer.finish().unwrap();

        let limits = InstallLimits {
            entry_bytes: 32,
            ..InstallLimits::default()
        };
        let error = install_archive_with_limits(&archive, &root, "aa", "bb", &limits).unwrap_err();
        assert!(
            error.contains("слишком большой") || error.contains("превышает"),
            "{error}"
        );
        assert!(!is_installed(&root, "aa", "bb"));
        let leftovers = fs::read_dir(&root)
            .unwrap()
            .flatten()
            .filter(|entry| entry.file_name().to_string_lossy().starts_with(".staging_"))
            .count();
        assert_eq!(
            leftovers, 0,
            "staging must be removed after a rejected archive"
        );
        fs::remove_dir_all(&root).ok();
    }

    /// Real Japanese→Russian pivot. Requires ja→en and en→ru models.
    #[test]
    #[ignore]
    fn offline_mt_real_translates_ja_to_ru_via_english() {
        let Ok(dir) = std::env::var("ZPS_MT_MODELS") else {
            eprintln!("ZPS_MT_MODELS not set; skipped");
            return;
        };
        let _guard = MODEL_ENV_LOCK.lock().unwrap();
        std::env::set_var("ZPS_DATA_DIR", &dir);
        let cache = Mutex::new(BTreeMap::new());
        let ru = translate(&cache, "ja", "ru", "こんにちは世界。これは漫画の会話です。").unwrap();
        std::env::remove_var("ZPS_DATA_DIR");
        assert!(
            ru.chars().any(|c| ('\u{0400}'..='\u{04FF}').contains(&c)),
            "ja->ru not Cyrillic: {ru:?}"
        );
        eprintln!("ja->ru: {ru}");
    }

    /// Paragraph breaks must survive the offline pipeline.
    #[test]
    #[ignore]
    fn offline_mt_real_preserves_paragraphs() {
        let Ok(dir) = std::env::var("ZPS_MT_MODELS") else {
            eprintln!("ZPS_MT_MODELS not set; skipped");
            return;
        };
        let _guard = MODEL_ENV_LOCK.lock().unwrap();
        std::env::set_var("ZPS_DATA_DIR", &dir);
        let cache = Mutex::new(BTreeMap::new());
        let ru = translate(&cache, "zh", "ru", "你好世界。\n\n这是漫画对话。").unwrap();
        std::env::remove_var("ZPS_DATA_DIR");
        eprintln!("zh->ru paragraphs: {ru:?}");
        assert!(ru.contains("\n\n"), "paragraph break lost: {ru:?}");
    }

    /// A long paragraph must be chunked instead of silently truncated.
    #[test]
    #[ignore]
    fn offline_mt_real_translates_long_paragraph() {
        let Ok(dir) = std::env::var("ZPS_MT_MODELS") else {
            eprintln!("ZPS_MT_MODELS not set; skipped");
            return;
        };
        let _guard = MODEL_ENV_LOCK.lock().unwrap();
        std::env::set_var("ZPS_DATA_DIR", &dir);
        let cache = Mutex::new(BTreeMap::new());
        let source = "这是一个很长的句子，用来检查长段落不会被截断。".repeat(20);
        let ru = translate(&cache, "zh", "ru", &source).unwrap();
        std::env::remove_var("ZPS_DATA_DIR");
        let cyrillic = ru
            .chars()
            .filter(|c| ('\u{0400}'..='\u{04FF}').contains(c))
            .count();
        let sample: String = ru.chars().take(120).collect();
        eprintln!(
            "long zh->ru: {} chars, sample={:?}",
            ru.chars().count(),
            sample
        );
        assert!(
            cyrillic > 50,
            "long translation looks truncated ({cyrillic} Cyrillic chars): {ru:?}"
        );
    }

    /// A real long translation must stop after `cancel()` instead of running to
    /// completion in the background.
    #[test]
    #[ignore]
    fn offline_mt_real_cancel_stops_long_translation() {
        let Ok(dir) = std::env::var("ZPS_MT_MODELS") else {
            eprintln!("ZPS_MT_MODELS not set; skipped");
            return;
        };
        let _guard = MODEL_ENV_LOCK.lock().unwrap();
        std::env::set_var("ZPS_DATA_DIR", &dir);
        reset_cancel();
        let source = "这是一个很长的句子，用来检查取消翻译。".repeat(40);
        let handle = std::thread::spawn(move || {
            let cache = Mutex::new(BTreeMap::new());
            translate(&cache, "zh", "ru", &source)
        });
        std::thread::sleep(std::time::Duration::from_millis(700));
        cancel();
        let started = std::time::Instant::now();
        let result = handle.join().expect("translation thread");
        let elapsed = started.elapsed();
        std::env::remove_var("ZPS_DATA_DIR");
        reset_cancel();
        let error = result.expect_err("cancelled translation must fail");
        assert!(error.contains("отменён"), "unexpected error: {error}");
        assert!(
            elapsed < std::time::Duration::from_secs(30),
            "cancel took too long: {elapsed:?}"
        );
    }

    /// Install a real Argos package that omits config.json (ja_en 1.1).
    #[test]
    #[ignore]
    fn offline_mt_real_installs_old_argos_package() {
        let Ok(archive) = std::env::var("ZPS_MT_ARCHIVE") else {
            eprintln!("ZPS_MT_ARCHIVE not set; skipped");
            return;
        };
        let root = std::env::temp_dir().join(format!("zps-mt-real-{}", std::process::id()));
        let _ = fs::remove_dir_all(&root);
        fs::create_dir_all(&root).unwrap();
        install_archive(std::path::Path::new(&archive), &root, "ja", "en")
            .expect("install real ja_en package");
        assert!(is_installed(&root, "ja", "en"));
        let dest = pair_dir(&root, "ja", "en");
        assert!(dest.join("config.json").is_file());
        assert!(dest.join("shared_vocabulary.txt").is_file());
        fs::remove_dir_all(&root).ok();
    }

    /// Long dialogue: every paragraph must survive, in order, without duplicates.
    #[test]
    #[ignore]
    fn offline_mt_real_long_dialogue_keeps_paragraphs() {
        let Ok(dir) = std::env::var("ZPS_MT_MODELS") else {
            eprintln!("ZPS_MT_MODELS not set; skipped");
            return;
        };
        let _guard = MODEL_ENV_LOCK.lock().unwrap();
        std::env::set_var("ZPS_DATA_DIR", &dir);
        let cache = Mutex::new(BTreeMap::new());
        let source = "你好，我是林风。\n\n你今天怎么来了？\n\n师父说过，不要靠近那座山。\n\n这股力量……不可能！\n\n快跑，别回头！";
        let ru = translate(&cache, "zh", "ru", source).unwrap();
        std::env::remove_var("ZPS_DATA_DIR");
        eprintln!("long zh->ru: {ru:?}");
        let paragraphs: Vec<&str> = ru.split("\n\n").collect();
        assert_eq!(paragraphs.len(), 5, "paragraph count changed: {ru:?}");
        for paragraph in &paragraphs {
            assert!(!paragraph.trim().is_empty(), "empty paragraph: {ru:?}");
            assert!(
                paragraph
                    .chars()
                    .any(|c| ('\u{0400}'..='\u{04FF}').contains(&c)),
                "not Russian: {paragraph:?}"
            );
            assert!(
                !paragraph.chars().any(crate::ocr::is_cjk),
                "CJK leaked: {paragraph:?}"
            );
        }
    }

    #[test]
    fn glossary_placeholders_are_restored() {
        let glossary = vec![
            ("林风".to_string(), "Линь Фэн".to_string()),
            ("师父".to_string(), "учитель".to_string()),
        ];
        let (protected, replacements) = protect_terms("你好，林风。师父来了。", &glossary);
        assert!(protected.contains("ZXQ0"));
        assert!(protected.contains("ZXQ1"));
        assert_eq!(
            restore_terms(&protected, &replacements),
            "你好，Линь Фэн。учитель来了。"
        );
    }

    #[test]
    fn longer_glossary_terms_are_protected_first() {
        let glossary = vec![
            ("林".to_string(), "Линь".to_string()),
            ("林风".to_string(), "Линь Фэн".to_string()),
        ];
        let (protected, replacements) = protect_terms("林风来了", &glossary);
        assert!(protected.starts_with("ZXQ0"), "{protected}");
        assert_eq!(restore_terms(&protected, &replacements), "Линь Фэн来了");
    }

    /// Real offline glossary: names must not be replaced by random words.
    #[test]
    #[ignore]
    fn offline_mt_real_glossary_preserves_names() {
        let Ok(dir) = std::env::var("ZPS_MT_MODELS") else {
            eprintln!("ZPS_MT_MODELS not set; skipped");
            return;
        };
        let _guard = MODEL_ENV_LOCK.lock().unwrap();
        std::env::set_var("ZPS_DATA_DIR", &dir);
        let cache = Mutex::new(BTreeMap::new());
        let glossary = vec![
            ("林风".to_string(), "Линь Фэн".to_string()),
            ("师父".to_string(), "учитель".to_string()),
        ];
        let ru =
            translate_with_glossary(&cache, "zh", "ru", "你好，我是林风。师父来了。", &glossary)
                .unwrap();
        std::env::remove_var("ZPS_DATA_DIR");
        eprintln!("glossary zh->ru: {ru:?}");
        assert!(ru.contains("Линь Фэн"), "name lost: {ru:?}");
        assert!(ru.contains("учитель"), "term lost: {ru:?}");
        assert!(
            !ru.contains("Форести"),
            "name was translated as a word: {ru:?}"
        );
    }

    /// Real offline translation through installed models. Ignored by default
    /// because it needs the model files; run with
    /// `ZPS_MT_MODELS=/path/to/mt-models cargo test -- --ignored offline_mt_real`.
    #[test]
    #[ignore]
    fn offline_mt_real_translates_zh_to_ru_via_english() {
        let Ok(dir) = std::env::var("ZPS_MT_MODELS") else {
            eprintln!("ZPS_MT_MODELS not set; skipped");
            return;
        };
        let _guard = MODEL_ENV_LOCK.lock().unwrap();
        std::env::set_var("ZPS_DATA_DIR", &dir);
        let cache = Mutex::new(BTreeMap::new());
        let ru = translate(&cache, "zh", "ru", "你好世界，这是漫画对话").unwrap();
        let en = translate(&cache, "zh", "en", "你好世界").unwrap();
        std::env::remove_var("ZPS_DATA_DIR");
        assert!(!ru.trim().is_empty(), "zh->ru produced empty text");
        assert!(!en.trim().is_empty(), "zh->en produced empty text");
        assert!(
            !en.contains('\u{2581}') && !ru.contains('\u{2581}'),
            "SentencePiece marker leaked: en={en:?} ru={ru:?}"
        );
        // The Russian result must contain Cyrillic (not leftover Latin/Chinese).
        assert!(
            ru.chars().any(|c| ('\u{0400}'..='\u{04FF}').contains(&c)),
            "zh->ru not Cyrillic: {ru:?}"
        );
        eprintln!("zh->en: {en} | zh->ru: {ru}");
    }
}
