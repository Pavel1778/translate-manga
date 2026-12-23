//! TOML job format for the selective pipeline.

use serde::Deserialize;
use std::path::{Path, PathBuf};

#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct JobConfig {
    pub id: String,
    pub pages: String,
    /// 1-based inclusive window over the sorted page list.
    #[serde(default)]
    pub range: Option<[usize; 2]>,
    #[serde(default)]
    pub steps: StepsConfig,
}

#[derive(Clone, Debug, Default, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct StepsConfig {
    pub stitch: Option<StitchStep>,
    pub detect: Option<DetectStep>,
    pub ocr: Option<OcrStep>,
    pub translate: Option<TranslateStep>,
    pub mask: Option<MaskStep>,
    pub inpaint: Option<InpaintStep>,
    pub typeset: Option<TypesetStep>,
    pub qa: Option<QaStep>,
    pub export: Option<ExportStep>,
}

#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct QaStep {
    /// File name for the QA report, written next to the job config.
    #[serde(default = "qa_out")]
    pub out: String,
}

#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct StitchStep {
    #[serde(default = "vertical")]
    pub direction: String,
    /// `original`, `auto`, `smart` or `manual`.
    #[serde(default = "auto")]
    pub crop: String,
    #[serde(default = "default_crop_margin")]
    pub crop_margin: u32,
    /// Estimate skew and rotate only when a confident angle is found.
    #[serde(default)]
    pub deskew: bool,
}

#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct DetectStep {
    /// `manual` reads boxes from JSON, `auto` uses `vision::detect_bubbles`.
    #[serde(default = "manual")]
    pub mode: String,
    pub boxes: Option<String>,
    /// Language tag for reading order (`jpn` reads right-to-left).
    #[serde(default)]
    pub language: Option<String>,
}

#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct OcrStep {
    pub lang: String,
    #[serde(default)]
    pub parallel: bool,
    /// Reuse OCR of the canonical page for exact duplicate pages.
    #[serde(default = "yes")]
    pub reuse_duplicates: bool,
    /// Read detected bubbles per block when the page pass finds almost nothing.
    #[serde(default = "yes")]
    pub fallback: bool,
}

#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct TranslateStep {
    pub provider: String,
    pub target: Option<String>,
    /// Model override; the provider default is used when omitted.
    #[serde(default)]
    pub model: Option<String>,
    /// API base URL override (provider default otherwise).
    #[serde(default)]
    pub base_url: Option<String>,
    /// Environment variable that holds the API key.
    #[serde(default)]
    pub api_key_env: Option<String>,
    /// Scene context handed to the translator.
    #[serde(default)]
    pub context: Option<String>,
    /// Run the independent review pass over the draft.
    #[serde(default)]
    pub review: bool,
}

#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct MaskStep {
    #[serde(default = "magic_wand_mode")]
    pub mode: String,
    pub page: Option<usize>,
    pub seed: Option<[u32; 2]>,
    #[serde(default = "default_tolerance")]
    pub tolerance: u8,
    #[serde(default = "yes")]
    pub contiguous: bool,
}

#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct InpaintStep {
    #[serde(default = "telea")]
    pub method: String,
    #[serde(default = "default_radius")]
    pub radius: u32,
}

#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct TypesetStep {
    #[serde(default = "default_font")]
    pub font: String,
    #[serde(default = "yes")]
    pub auto_fit: bool,
    #[serde(default = "default_font_size")]
    pub font_size: f32,
    /// Erase the original strokes inside each block before drawing the translation.
    #[serde(default = "yes")]
    pub clean: bool,
}

#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ExportStep {
    #[serde(default = "png")]
    pub format: String,
    #[serde(default = "out")]
    pub out: String,
    #[serde(default = "default_quality")]
    pub quality: u8,
    #[serde(default = "default_scale")]
    pub scale: f32,
}

fn vertical() -> String {
    "vertical".into()
}

fn auto() -> String {
    "auto".into()
}

fn default_crop_margin() -> u32 {
    4
}
fn manual() -> String {
    "manual".into()
}
fn magic_wand_mode() -> String {
    "magic_wand".into()
}
fn telea() -> String {
    "telea".into()
}
fn png() -> String {
    "png".into()
}
fn out() -> String {
    "out".into()
}
fn qa_out() -> String {
    "qa.json".into()
}
fn default_tolerance() -> u8 {
    32
}
fn default_radius() -> u32 {
    3
}
fn default_font() -> String {
    "Noto Sans".into()
}
fn default_font_size() -> f32 {
    24.0
}
fn default_quality() -> u8 {
    90
}
fn default_scale() -> f32 {
    1.0
}
fn yes() -> bool {
    true
}

pub fn load_job(path: &Path) -> Result<JobConfig, String> {
    let text = std::fs::read_to_string(path)
        .map_err(|error| format!("Не удалось прочитать job {}: {error}", path.display()))?;
    toml::from_str(&text).map_err(|error| format!("Ошибка TOML в {}: {error}", path.display()))
}

/// Expand the job's `pages` glob relative to the job directory, in natural order.
pub fn resolve_pages(job_dir: &Path, pattern: &str) -> Result<Vec<PathBuf>, String> {
    let pattern_path = if Path::new(pattern).is_absolute() {
        PathBuf::from(pattern)
    } else {
        job_dir.join(pattern)
    };
    if pattern_path.is_dir() {
        let mut files: Vec<PathBuf> = std::fs::read_dir(&pattern_path)
            .map_err(|error| format!("Не удалось прочитать {}: {error}", pattern_path.display()))?
            .filter_map(Result::ok)
            .map(|entry| entry.path())
            .filter(|path| path.is_file())
            .collect();
        sort_paths(&mut files);
        if files.is_empty() {
            return Err(format!("В папке нет файлов: {}", pattern_path.display()));
        }
        return Ok(files);
    }
    let pattern_text = pattern_path.to_string_lossy().to_string();
    let mut files: Vec<PathBuf> = glob::glob(&pattern_text)
        .map_err(|error| format!("Некорректный glob {pattern_text}: {error}"))?
        .filter_map(Result::ok)
        .filter(|path| path.is_file())
        .collect();
    sort_paths(&mut files);
    if files.is_empty() {
        return Err(format!("Glob не нашёл страниц: {pattern_text}"));
    }
    Ok(files)
}

/// Keep the 1-based inclusive `range` window of an already sorted page list.
///
/// The window is applied after glob expansion, so `range = [10, 20]` always
/// means pages 10 through 20 of the natural chapter order, not of the raw
/// directory listing.
pub fn apply_range(files: &mut Vec<PathBuf>, range: Option<[usize; 2]>) -> Result<(), String> {
    let Some([start, end]) = range else {
        return Ok(());
    };
    if start == 0 || end < start {
        return Err(format!(
            "range = [{start}, {end}]: ожидалось [start, end] при 1 <= start <= end"
        ));
    }
    if end > files.len() {
        return Err(format!(
            "range = [{start}, {end}] выходит за список страниц: найдено {}",
            files.len()
        ));
    }
    files.drain(..start - 1);
    files.truncate(end - start + 1);
    Ok(())
}

fn sort_paths(paths: &mut [PathBuf]) {
    paths.sort_by(|left, right| {
        let left_name = left
            .file_name()
            .map(|value| value.to_string_lossy().to_string())
            .unwrap_or_default();
        let right_name = right
            .file_name()
            .map(|value| value.to_string_lossy().to_string())
            .unwrap_or_default();
        crate::util::natural_cmp(&left_name, &right_name).then_with(|| left.cmp(right))
    });
}
