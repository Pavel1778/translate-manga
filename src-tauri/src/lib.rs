pub mod ai;
pub mod ai_settings;
pub mod cleaner;
pub mod exporter;
pub mod ocr;
pub mod project;
mod recovery;
pub mod render;
mod secrets;
mod state;
pub mod stitcher;
pub mod util;

#[cfg(test)]
mod tests;

use ai_settings::{AiSettings, ProviderConfig};
use base64::Engine;
use image::RgbImage;
use serde::{Deserialize, Serialize};
use serde_json::Value;
use state::{AppState, Document, HistoryEntry};
use std::path::PathBuf;
use tauri::{Emitter, Manager, State};

#[derive(Serialize)]
struct ChapterInfo {
    width: u32,
    height: u32,
    pages: usize,
    title: String,
    path: String,
    target_width: u32,
    pages_info: Vec<stitcher::PageInfo>,
    errors: Vec<String>,
    warnings: Vec<String>,
}

#[derive(Serialize)]
struct DocInfo {
    width: u32,
    height: u32,
    rev: u64,
    title: String,
    pages: usize,
    path: Option<String>,
}

#[derive(Serialize)]
struct ProjectInfo {
    width: u32,
    height: u32,
    rev: u64,
    title: String,
    pages: usize,
    path: String,
    items: Vec<Value>,
    layers: Value,
    meta: Value,
}

#[derive(Serialize)]
struct ExportInfo {
    files: Vec<String>,
    zip_path: Option<String>,
    pages: usize,
    cuts: Vec<u32>,
}

fn lock_error() -> String {
    "Ошибка доступа к документу".to_string()
}

fn not_open() -> String {
    "Глава не открыта. Нажмите «Открыть папку с главой».".to_string()
}

#[tauri::command]
async fn open_chapter(
    app: tauri::AppHandle,
    path: String,
    recursive: bool,
) -> Result<ChapterInfo, String> {
    tauri::async_runtime::spawn_blocking(move || {
        let folder = PathBuf::from(&path);
        let result = stitcher::stitch_folder(&folder, recursive)?;
        let title = folder
            .file_name()
            .and_then(|value| value.to_str())
            .unwrap_or("Глава")
            .to_string();
        let info = ChapterInfo {
            width: result.image.width(),
            height: result.image.height(),
            pages: result.pages,
            title: title.clone(),
            path: path.clone(),
            target_width: result.target_width,
            pages_info: result.page_infos.clone(),
            errors: result.errors,
            warnings: result.warnings,
        };
        let state = app.state::<AppState>();
        let mut guard = state.doc.lock().map_err(|_| lock_error())?;
        *guard = Some(Document::new(
            result.image,
            title,
            Some(folder),
            result.pages,
            result.page_infos,
        ));
        if let Ok(mut current) = state.current_project.lock() {
            *current = None;
        }
        recovery::mark_dirty(None);
        Ok(info)
    })
    .await
    .map_err(|error| format!("Ошибка выполнения: {error}"))?
}

#[tauri::command]
fn startup_path(state: State<'_, AppState>) -> Option<String> {
    state
        .startup_path
        .lock()
        .ok()
        .and_then(|mut guard| guard.take())
}

#[tauri::command]
fn document_info(state: State<'_, AppState>) -> Result<DocInfo, String> {
    let guard = state.doc.lock().map_err(|_| lock_error())?;
    let doc = guard.as_ref().ok_or_else(not_open)?;
    Ok(DocInfo {
        width: doc.width(),
        height: doc.height(),
        rev: doc.rev(),
        title: doc.title.clone(),
        pages: doc.pages,
        path: doc.path.as_ref().map(|value| value.display().to_string()),
    })
}

#[tauri::command]
fn get_tile(
    state: State<'_, AppState>,
    x: i32,
    y: i32,
    w: u32,
    h: u32,
    layer: String,
) -> Result<tauri::ipc::Response, String> {
    let guard = state.doc.lock().map_err(|_| lock_error())?;
    let doc = guard.as_ref().ok_or_else(not_open)?;
    let image = if layer == "original" {
        &doc.original
    } else {
        &doc.clean
    };
    let x0 = x.clamp(0, image.width() as i32) as u32;
    let y0 = y.clamp(0, image.height() as i32) as u32;
    let width = w.min(4096).min(image.width().saturating_sub(x0)).max(1);
    let height = h.min(4096).min(image.height().saturating_sub(y0)).max(1);
    let bytes = util::tile_rgba(image, x0, y0, width, height);
    Ok(tauri::ipc::Response::new(bytes))
}

#[tauri::command]
fn page_thumbnail(
    state: State<'_, AppState>,
    index: usize,
    max_width: u32,
) -> Result<tauri::ipc::Response, String> {
    let guard = state.doc.lock().map_err(|_| lock_error())?;
    let doc = guard.as_ref().ok_or_else(not_open)?;
    let page = doc
        .page_infos
        .get(index)
        .ok_or_else(|| "Страница не найдена".to_string())?;
    let max_width = max_width.clamp(48, 512);
    let width = page.width.max(1);
    let height = page.height.max(1);
    let y = page.y.min(doc.clean.height().saturating_sub(1));
    let crop_height = height.min(doc.clean.height().saturating_sub(y)).max(1);
    let crop = image::imageops::crop_imm(&doc.clean, 0, y, width, crop_height).to_image();
    let thumb_height =
        ((crop_height as f64 * max_width as f64 / width as f64).round() as u32).max(1);
    let thumb = image::imageops::thumbnail(&crop, max_width, thumb_height);
    let capacity = 8 + thumb.width() as u64 * thumb.height() as u64 * 4;
    let mut bytes = Vec::with_capacity(capacity as usize);
    bytes.extend_from_slice(&thumb.width().to_le_bytes());
    bytes.extend_from_slice(&thumb.height().to_le_bytes());
    for pixel in thumb.pixels() {
        bytes.extend_from_slice(&[pixel[0], pixel[1], pixel[2], 255]);
    }
    Ok(tauri::ipc::Response::new(bytes))
}

#[tauri::command]
fn get_pixel(state: State<'_, AppState>, x: i32, y: i32, layer: String) -> Result<[u8; 3], String> {
    let guard = state.doc.lock().map_err(|_| lock_error())?;
    let doc = guard.as_ref().ok_or_else(not_open)?;
    let image = if layer == "original" {
        &doc.original
    } else {
        &doc.clean
    };
    let x = x.clamp(0, image.width().saturating_sub(1) as i32) as u32;
    let y = y.clamp(0, image.height().saturating_sub(1) as i32) as u32;
    let pixel = image.get_pixel(x, y);
    Ok([pixel[0], pixel[1], pixel[2]])
}

#[tauri::command]
fn apply_brush(
    state: State<'_, AppState>,
    points: Vec<[f32; 2]>,
    size: f32,
    hardness: f32,
    color: String,
    opacity: f32,
) -> Result<u64, String> {
    let mut guard = state.doc.lock().map_err(|_| lock_error())?;
    let doc = guard.as_mut().ok_or_else(not_open)?;
    if let Some(patch) =
        cleaner::brush_stroke(&mut doc.clean, &points, size, hardness, &color, opacity)
    {
        doc.apply_patch(patch);
    }
    Ok(doc.rev())
}

#[tauri::command]
fn apply_stamp(
    state: State<'_, AppState>,
    points: Vec<[f32; 2]>,
    source: [f32; 2],
    size: f32,
) -> Result<u64, String> {
    let mut guard = state.doc.lock().map_err(|_| lock_error())?;
    let doc = guard.as_mut().ok_or_else(not_open)?;
    if let Some(patch) = cleaner::stamp_stroke(&mut doc.clean, &points, source, size) {
        doc.apply_patch(patch);
    }
    Ok(doc.rev())
}

#[tauri::command]
async fn inpaint_rect(
    app: tauri::AppHandle,
    x: i32,
    y: i32,
    w: u32,
    h: u32,
    radius: u32,
    method: String,
    smart: bool,
) -> Result<u64, String> {
    tauri::async_runtime::spawn_blocking(move || {
        let state = app.state::<AppState>();
        let mut guard = state.doc.lock().map_err(|_| lock_error())?;
        let doc = guard.as_mut().ok_or_else(not_open)?;
        if let Some(patch) =
            cleaner::inpaint_rect(&mut doc.clean, x, y, w, h, radius, &method, smart)
        {
            doc.apply_patch(patch);
        }
        Ok(doc.rev())
    })
    .await
    .map_err(|error| format!("Ошибка выполнения: {error}"))?
}

#[tauri::command]
async fn inpaint_mask(
    app: tauri::AppHandle,
    points: Vec<[f32; 2]>,
    radius: u32,
    method: String,
) -> Result<u64, String> {
    tauri::async_runtime::spawn_blocking(move || {
        let state = app.state::<AppState>();
        let mut guard = state.doc.lock().map_err(|_| lock_error())?;
        let doc = guard.as_mut().ok_or_else(not_open)?;
        if let Some(patch) = cleaner::inpaint_mask(&mut doc.clean, &points, radius, &method) {
            doc.apply_patch(patch);
        }
        Ok(doc.rev())
    })
    .await
    .map_err(|error| format!("Ошибка выполнения: {error}"))?
}

#[tauri::command]
fn fill_rect(
    state: State<'_, AppState>,
    x: i32,
    y: i32,
    w: u32,
    h: u32,
    color: String,
    alpha: u8,
) -> Result<u64, String> {
    let mut guard = state.doc.lock().map_err(|_| lock_error())?;
    let doc = guard.as_mut().ok_or_else(not_open)?;
    if let Some(patch) = cleaner::fill_rect(&mut doc.clean, x, y, w, h, &color, alpha) {
        doc.apply_patch(patch);
    }
    Ok(doc.rev())
}

#[tauri::command]
fn crop_vertical(state: State<'_, AppState>, top: u32, bottom: u32) -> Result<DocInfo, String> {
    let mut guard = state.doc.lock().map_err(|_| lock_error())?;
    let doc = guard.as_mut().ok_or_else(not_open)?;
    let new_image = cleaner::crop_vertical(&doc.clean, top, bottom)?;
    doc.apply_replace(new_image);
    Ok(DocInfo {
        width: doc.width(),
        height: doc.height(),
        rev: doc.rev(),
        title: doc.title.clone(),
        pages: doc.pages,
        path: doc.path.as_ref().map(|value| value.display().to_string()),
    })
}

#[tauri::command]
async fn crop_page(
    app: tauri::AppHandle,
    page_index: usize,
    x: u32,
    y: u32,
    width: u32,
    height: u32,
) -> Result<DocInfo, String> {
    tauri::async_runtime::spawn_blocking(move || {
        let state = app.state::<AppState>();
        let mut guard = state.doc.lock().map_err(|_| lock_error())?;
        let doc = guard.as_mut().ok_or_else(not_open)?;
        let page = doc
            .page_infos
            .get(page_index)
            .cloned()
            .ok_or_else(|| format!("Страница {} не найдена", page_index + 1))?;
        let (new_image, new_width, new_height) =
            cleaner::crop_page_band(&doc.clean, page.y, page.height, x, y, width, height)
                .ok_or_else(|| "Не удалось обрезать страницу: пустая область".to_string())?;
        let removed = page.height.saturating_sub(new_height);
        let mut pages = doc.page_infos.clone();
        if let Some(entry) = pages.get_mut(page_index) {
            entry.width = new_width;
            entry.height = new_height;
        }
        for entry in pages.iter_mut().skip(page_index + 1) {
            entry.y = entry.y.saturating_sub(removed);
        }
        doc.apply_crop(new_image, pages);
        Ok(DocInfo {
            width: doc.width(),
            height: doc.height(),
            rev: doc.rev(),
            title: doc.title.clone(),
            pages: doc.pages,
            path: doc.path.as_ref().map(|value| value.display().to_string()),
        })
    })
    .await
    .map_err(|error| format!("Ошибка выполнения: {error}"))?
}

#[tauri::command]
fn page_infos(state: State<'_, AppState>) -> Result<Vec<stitcher::PageInfo>, String> {
    let guard = state.doc.lock().map_err(|_| lock_error())?;
    let doc = guard.as_ref().ok_or_else(not_open)?;
    Ok(doc.page_infos.clone())
}

#[tauri::command]
fn remove_band(state: State<'_, AppState>, y0: u32, y1: u32) -> Result<DocInfo, String> {
    let mut guard = state.doc.lock().map_err(|_| lock_error())?;
    let doc = guard.as_mut().ok_or_else(not_open)?;
    let new_image = cleaner::remove_band(&doc.clean, y0, y1)?;
    doc.apply_replace(new_image);
    Ok(DocInfo {
        width: doc.width(),
        height: doc.height(),
        rev: doc.rev(),
        title: doc.title.clone(),
        pages: doc.pages,
        path: doc.path.as_ref().map(|value| value.display().to_string()),
    })
}

#[tauri::command]
fn undo(state: State<'_, AppState>) -> Result<bool, String> {
    let mut guard = state.doc.lock().map_err(|_| lock_error())?;
    let doc = guard.as_mut().ok_or_else(not_open)?;
    Ok(doc.undo())
}

#[tauri::command]
fn redo(state: State<'_, AppState>) -> Result<bool, String> {
    let mut guard = state.doc.lock().map_err(|_| lock_error())?;
    let doc = guard.as_mut().ok_or_else(not_open)?;
    Ok(doc.redo())
}

#[tauri::command]
fn reset_clean(state: State<'_, AppState>) -> Result<DocInfo, String> {
    let mut guard = state.doc.lock().map_err(|_| lock_error())?;
    let doc = guard.as_mut().ok_or_else(not_open)?;
    let original = doc.original.clone();
    doc.apply_replace(original);
    Ok(DocInfo {
        width: doc.width(),
        height: doc.height(),
        rev: doc.rev(),
        title: doc.title.clone(),
        pages: doc.pages,
        path: doc.path.as_ref().map(|value| value.display().to_string()),
    })
}

#[tauri::command]
async fn save_project(
    app: tauri::AppHandle,
    path: String,
    items: Vec<Value>,
    layers: Value,
    meta: Value,
) -> Result<String, String> {
    tauri::async_runtime::spawn_blocking(move || {
        let state = app.state::<AppState>();
        let guard = state.doc.lock().map_err(|_| lock_error())?;
        let doc = guard.as_ref().ok_or_else(not_open)?;
        let saved = project::save_project(
            std::path::Path::new(&path),
            &doc.clean,
            &doc.original,
            &items,
            &layers,
            &meta,
        )?;
        if let Ok(mut current) = state.current_project.lock() {
            *current = Some(saved.display().to_string());
        }
        let _ = recovery::mark_saved(&saved);
        Ok(saved.display().to_string())
    })
    .await
    .map_err(|error| format!("Ошибка выполнения: {error}"))?
}

fn page_infos_from_meta(
    meta: &serde_json::Value,
    width: u32,
    height: u32,
) -> Vec<stitcher::PageInfo> {
    meta.get("page_infos")
        .and_then(|value| serde_json::from_value(value.clone()).ok())
        .filter(|pages: &Vec<stitcher::PageInfo>| !pages.is_empty())
        .unwrap_or_else(|| {
            vec![stitcher::PageInfo {
                index: 0,
                name: "page".into(),
                path: String::new(),
                width,
                height,
                y: 0,
                format: String::new(),
                extension_mismatch: false,
            }]
        })
}

#[tauri::command]
async fn open_project(app: tauri::AppHandle, path: String) -> Result<ProjectInfo, String> {
    tauri::async_runtime::spawn_blocking(move || {
        let loaded = project::load_project(std::path::Path::new(&path))?;
        let title = loaded
            .meta
            .get("title")
            .and_then(|value| value.as_str())
            .unwrap_or("Проект")
            .to_string();
        let width = loaded.clean.width();
        let height = loaded.clean.height();
        let page_infos = page_infos_from_meta(&loaded.meta, width, height);
        let pages_count = page_infos.len();
        let state = app.state::<AppState>();
        let mut guard = state.doc.lock().map_err(|_| lock_error())?;
        let document = Document::new(
            loaded.original,
            title.clone(),
            Some(PathBuf::from(&path)),
            pages_count,
            page_infos,
        );
        let mut document = document;
        document.clean = loaded.clean;
        let rev = document.rev();
        *guard = Some(document);
        if let Ok(mut current) = state.current_project.lock() {
            *current = Some(path.clone());
        }
        recovery::mark_dirty(Some(std::path::Path::new(&path)));
        Ok(ProjectInfo {
            width,
            height,
            rev,
            title,
            pages: pages_count,
            path,
            items: loaded.items,
            layers: loaded.layers,
            meta: loaded.meta,
        })
    })
    .await
    .map_err(|error| format!("Ошибка выполнения: {error}"))?
}

#[tauri::command]
async fn autosave_project(
    app: tauri::AppHandle,
    items: Vec<Value>,
    layers: Value,
    meta: Value,
) -> Result<String, String> {
    tauri::async_runtime::spawn_blocking(move || {
        let path = project::autosave_path()?;
        let state = app.state::<AppState>();
        let guard = state.doc.lock().map_err(|_| lock_error())?;
        let doc = guard.as_ref().ok_or_else(not_open)?;
        let saved =
            project::save_project(&path, &doc.clean, &doc.original, &items, &layers, &meta)?;
        let current = state
            .current_project
            .lock()
            .ok()
            .and_then(|value| value.clone());
        recovery::mark_dirty(current.as_deref().map(std::path::Path::new));
        Ok(saved.display().to_string())
    })
    .await
    .map_err(|error| format!("Ошибка выполнения: {error}"))?
}

#[tauri::command]
async fn export_chapter(
    app: tauri::AppHandle,
    out_dir: String,
    max_height: u32,
    quality: u8,
    zip: bool,
    items: Vec<Value>,
    archive_name: String,
) -> Result<ExportInfo, String> {
    tauri::async_runtime::spawn_blocking(move || {
        let state = app.state::<AppState>();
        let guard = state.doc.lock().map_err(|_| lock_error())?;
        let doc = guard.as_ref().ok_or_else(not_open)?;
        let result = exporter::export_chapter(
            &doc.clean,
            &items,
            std::path::Path::new(&out_dir),
            max_height,
            quality,
            zip,
            &archive_name,
        )?;
        Ok(ExportInfo {
            files: result
                .files
                .iter()
                .map(|path| path.display().to_string())
                .collect(),
            zip_path: result
                .zip_path
                .as_ref()
                .map(|path| path.display().to_string()),
            pages: result.files.len(),
            cuts: result.cuts,
        })
    })
    .await
    .map_err(|error| format!("Ошибка выполнения: {error}"))?
}

#[tauri::command]
fn list_fonts() -> Vec<String> {
    render::FontCache::new().families()
}

#[tauri::command]
fn ai_settings_load() -> Result<AiSettings, String> {
    ai_settings::load()
}

#[tauri::command]
fn ai_settings_save(settings: AiSettings) -> Result<AiSettings, String> {
    ai_settings::save(&settings)?;
    Ok(settings)
}

#[tauri::command]
fn ai_key_set(provider_id: String, api_key: String) -> Result<(), String> {
    secrets::set(&provider_id, &api_key)
}

#[tauri::command]
fn ai_key_delete(provider_id: String) -> Result<(), String> {
    secrets::delete(&provider_id)
}

#[tauri::command]
fn ai_key_status(provider_id: String) -> bool {
    secrets::status(&provider_id)
}

#[tauri::command]
async fn ai_models(
    provider: ProviderConfig,
    api_key: Option<String>,
) -> Result<Vec<String>, String> {
    ai::models(&provider, api_key.as_deref()).await
}

#[tauri::command]
async fn ai_test_connection(
    provider: ProviderConfig,
    api_key: Option<String>,
) -> Result<String, String> {
    ai::test_connection(&provider, api_key.as_deref()).await
}

#[tauri::command]
async fn ai_chat(
    provider: ProviderConfig,
    messages: Vec<Value>,
    tools: Option<Vec<Value>>,
    api_key: Option<String>,
) -> Result<ai::ChatOutcome, String> {
    ai::chat(&provider, api_key.as_deref(), &messages, tools.as_deref()).await
}

#[tauri::command]
async fn ai_translate_selection(
    app: tauri::AppHandle,
    provider: ProviderConfig,
    x: i32,
    y: i32,
    w: u32,
    h: u32,
    target: String,
    api_key: Option<String>,
) -> Result<String, String> {
    let crop: RgbImage = {
        let state = app.state::<AppState>();
        let guard = state.doc.lock().map_err(|_| lock_error())?;
        let doc = guard.as_ref().ok_or_else(not_open)?;
        let x0 = x.clamp(0, doc.clean.width() as i32);
        let y0 = y.clamp(0, doc.clean.height() as i32);
        let width = w.min(doc.clean.width().saturating_sub(x0 as u32)).max(1);
        let height = h.min(doc.clean.height().saturating_sub(y0 as u32)).max(1);
        image::imageops::crop_imm(&doc.clean, x0 as u32, y0 as u32, width, height).to_image()
    };

    let mut png: Vec<u8> = Vec::new();
    image::DynamicImage::ImageRgb8(crop)
        .write_to(&mut std::io::Cursor::new(&mut png), image::ImageFormat::Png)
        .map_err(|error| format!("Не удалось подготовить изображение: {error}"))?;
    let encoded = base64::engine::general_purpose::STANDARD.encode(png);
    ai::translate_image(&provider, api_key.as_deref(), &encoded, &target).await
}

#[derive(Deserialize)]
struct CleanRect {
    x: i32,
    y: i32,
    w: u32,
    h: u32,
}

#[derive(Deserialize)]
struct GlossaryEntry {
    source: String,
    target: String,
}

#[derive(Deserialize)]
struct TranslateRequest {
    id: String,
    text: String,
}

#[derive(Serialize)]
struct TranslateResponse {
    id: String,
    text: String,
}

#[tauri::command]
fn recovery_status() -> recovery::RecoveryInfo {
    recovery::recovery_info()
}

#[tauri::command]
async fn recover_autosave(app: tauri::AppHandle) -> Result<ProjectInfo, String> {
    tauri::async_runtime::spawn_blocking(move || {
        let info = recovery::recovery_info();
        let loaded = recovery::recover()?;
        let title = loaded
            .meta
            .get("title")
            .and_then(|value| value.as_str())
            .unwrap_or("Восстановленный проект")
            .to_string();
        let width = loaded.clean.width();
        let height = loaded.clean.height();
        let page_infos = page_infos_from_meta(&loaded.meta, width, height);
        let items_count = page_infos.len();
        let project_path = info.project_path.clone();
        let state = app.state::<AppState>();
        let mut guard = state.doc.lock().map_err(|_| lock_error())?;
        let mut document = Document::new(
            loaded.original,
            title.clone(),
            project_path.as_ref().map(PathBuf::from),
            items_count,
            page_infos,
        );
        document.clean = loaded.clean;
        let rev = document.rev();
        *guard = Some(document);
        if let Ok(mut current) = state.current_project.lock() {
            *current = project_path.clone();
        }
        Ok(ProjectInfo {
            width,
            height,
            rev,
            title,
            pages: items_count,
            path: project_path.unwrap_or_default(),
            items: loaded.items,
            layers: loaded.layers,
            meta: loaded.meta,
        })
    })
    .await
    .map_err(|error| format!("Ошибка выполнения: {error}"))?
}

#[tauri::command]
fn discard_autosave() -> Result<(), String> {
    recovery::discard()
}

#[tauri::command]
fn set_dirty(state: State<'_, AppState>, dirty: bool) {
    state
        .dirty
        .store(dirty, std::sync::atomic::Ordering::Relaxed);
}

#[tauri::command]
fn close_app(app: tauri::AppHandle) {
    app.exit(0);
}

#[tauri::command]
fn mark_session_clean() -> Result<(), String> {
    recovery::mark_clean_exit();
    Ok(())
}

#[tauri::command]
fn ocr_status() -> ocr::OcrStatus {
    ocr::status()
}

#[tauri::command]
async fn ocr_page(
    app: tauri::AppHandle,
    page_index: usize,
    language: String,
) -> Result<ocr::OcrPageResult, String> {
    tauri::async_runtime::spawn_blocking(move || {
        let (crop, offset) = {
            let state = app.state::<AppState>();
            let guard = state.doc.lock().map_err(|_| lock_error())?;
            let doc = guard.as_ref().ok_or_else(not_open)?;
            let page = doc
                .page_infos
                .get(page_index)
                .ok_or_else(|| format!("Страница {} не найдена", page_index + 1))?;
            let width = page.width.min(doc.original.width()).max(1);
            let y = page.y.min(doc.original.height().saturating_sub(1));
            let height = page
                .height
                .min(doc.original.height().saturating_sub(y))
                .max(1);
            (
                image::imageops::crop_imm(&doc.original, 0, y, width, height).to_image(),
                y,
            )
        };
        let mut result = ocr::recognize_page_multi(&crop, page_index, &language)?;
        for region in &mut result.regions {
            region.y += offset as f32;
        }
        Ok(result)
    })
    .await
    .map_err(|error| format!("Ошибка выполнения: {error}"))?
}

#[tauri::command]
async fn ocr_chapter(
    app: tauri::AppHandle,
    language: String,
    skip_pages: Option<Vec<usize>>,
) -> Result<ocr::OcrChapterResult, String> {
    tauri::async_runtime::spawn_blocking(move || {
        let started = std::time::Instant::now();
        let state = app.state::<AppState>();
        let total = {
            let guard = state.doc.lock().map_err(|_| lock_error())?;
            let doc = guard.as_ref().ok_or_else(not_open)?;
            doc.page_infos.len()
        };
        if total == 0 {
            return Err("OCR главы доступен только для главы, открытой из папки".to_string());
        }
        state
            .ocr_cancel
            .store(false, std::sync::atomic::Ordering::Relaxed);

        let targets = ocr::chapter_targets(total, &skip_pages.unwrap_or_default());
        let skipped_pages = total - targets.len();
        let target_total = targets.len();

        let mut pages = Vec::new();
        let mut errors = Vec::new();
        let mut cancelled = false;
        let mut total_regions = 0usize;
        let mut low_confidence = 0usize;

        for (position, index) in targets.iter().copied().enumerate() {
            if ocr::is_cancelled(&state.ocr_cancel) {
                cancelled = true;
                break;
            }
            let (crop, offset) = {
                let guard = state.doc.lock().map_err(|_| lock_error())?;
                let doc = guard.as_ref().ok_or_else(not_open)?;
                let page = match doc.page_infos.get(index) {
                    Some(page) => page,
                    None => break,
                };
                let width = page.width.min(doc.original.width()).max(1);
                let y = page.y.min(doc.original.height().saturating_sub(1));
                let height = page
                    .height
                    .min(doc.original.height().saturating_sub(y))
                    .max(1);
                (
                    image::imageops::crop_imm(&doc.original, 0, y, width, height).to_image(),
                    y,
                )
            };
            match ocr::recognize_page_multi(&crop, index, &language) {
                Ok(mut result) => {
                    for region in &mut result.regions {
                        region.y += offset as f32;
                    }
                    total_regions += result.regions.len();
                    low_confidence += result
                        .regions
                        .iter()
                        .filter(|region| region.confidence < 60.0)
                        .count();
                    pages.push(result);
                }
                Err(error) => {
                    errors.push(format!("Страница {}: {error}", index + 1));
                }
            }
            let _ = app.emit(
                "ocr-progress",
                ocr::OcrProgress {
                    done: position + 1,
                    total: target_total,
                    page: index,
                    regions: total_regions,
                    error: errors.last().cloned(),
                    cancelled,
                },
            );
        }

        let processed_pages = pages.len();
        let empty_pages = pages.iter().filter(|page| page.empty).count();
        Ok(ocr::OcrChapterResult {
            pages,
            total_regions,
            processed_pages,
            empty_pages,
            skipped_pages,
            low_confidence,
            cancelled,
            elapsed_ms: started.elapsed().as_millis() as u64,
            errors,
        })
    })
    .await
    .map_err(|error| format!("Ошибка выполнения: {error}"))?
}

#[tauri::command]
fn ocr_cancel(state: State<'_, AppState>) {
    state
        .ocr_cancel
        .store(true, std::sync::atomic::Ordering::Relaxed);
}

#[tauri::command]
async fn clean_regions(
    app: tauri::AppHandle,
    rects: Vec<CleanRect>,
    radius: u32,
    method: String,
    smart: bool,
) -> Result<u64, String> {
    tauri::async_runtime::spawn_blocking(move || {
        let state = app.state::<AppState>();
        let mut guard = state.doc.lock().map_err(|_| lock_error())?;
        let doc = guard.as_mut().ok_or_else(not_open)?;
        let before = doc.clean.clone();
        let total = rects.len();
        for (index, rect) in rects.iter().enumerate() {
            let _ = cleaner::inpaint_rect(
                &mut doc.clean,
                rect.x,
                rect.y,
                rect.w,
                rect.h,
                radius,
                &method,
                smart,
            );
            let _ = app.emit(
                "clean-progress",
                serde_json::json!({"done": index + 1, "total": total}),
            );
        }
        let after = doc.clean.clone();
        doc.push(HistoryEntry::Replace { before, after });
        Ok(doc.rev())
    })
    .await
    .map_err(|error| format!("Ошибка выполнения: {error}"))?
}

#[tauri::command]
async fn flood_fill(
    app: tauri::AppHandle,
    x: i32,
    y: i32,
    color: String,
    tolerance: u8,
) -> Result<u64, String> {
    tauri::async_runtime::spawn_blocking(move || {
        let state = app.state::<AppState>();
        let mut guard = state.doc.lock().map_err(|_| lock_error())?;
        let doc = guard.as_mut().ok_or_else(not_open)?;
        if let Some(patch) = cleaner::flood_fill(&mut doc.clean, x, y, &color, tolerance) {
            doc.apply_patch(patch);
        }
        Ok(doc.rev())
    })
    .await
    .map_err(|error| format!("Ошибка выполнения: {error}"))?
}

#[tauri::command]
async fn erase_to_original(
    app: tauri::AppHandle,
    points: Vec<Vec<f32>>,
    radius: u32,
) -> Result<u64, String> {
    tauri::async_runtime::spawn_blocking(move || {
        let stroke: Vec<[f32; 2]> = points
            .iter()
            .filter_map(|point| match point.as_slice() {
                [x, y, ..] => Some([*x, *y]),
                _ => None,
            })
            .collect();
        let state = app.state::<AppState>();
        let mut guard = state.doc.lock().map_err(|_| lock_error())?;
        let doc = guard.as_mut().ok_or_else(not_open)?;
        let original = doc.original.clone();
        if let Some(patch) =
            cleaner::erase_to_original(&mut doc.clean, &original, &stroke, radius as f32)
        {
            doc.apply_patch(patch);
        }
        Ok(doc.rev())
    })
    .await
    .map_err(|error| format!("Ошибка выполнения: {error}"))?
}

#[tauri::command]
async fn export_chapter_v2(
    app: tauri::AppHandle,
    out_dir: String,
    options: exporter::ExportOptions,
    items: Vec<Value>,
) -> Result<ExportInfo, String> {
    tauri::async_runtime::spawn_blocking(move || {
        let state = app.state::<AppState>();
        let guard = state.doc.lock().map_err(|_| lock_error())?;
        let doc = guard.as_ref().ok_or_else(not_open)?;
        let mut options = options;
        let cropped;
        let (image, offset, archive_name) = match options.page_index {
            Some(index) => {
                let page = doc
                    .page_infos
                    .get(index)
                    .ok_or_else(|| format!("Страница {} не найдена для экспорта", index + 1))?;
                let width = page.width.min(doc.clean.width()).max(1);
                let y = page.y.min(doc.clean.height().saturating_sub(1));
                let height = page.height.min(doc.clean.height().saturating_sub(y)).max(1);
                cropped = image::imageops::crop_imm(&doc.clean, 0, y, width, height).to_image();
                (
                    &cropped,
                    y as i32,
                    format!("{}_{:03}", options.archive_name, index + 1),
                )
            }
            None => (&doc.clean, 0, options.archive_name.clone()),
        };
        options.archive_name = archive_name;
        let result = if options.page_wise && options.page_index.is_none() {
            let pages: Vec<(u32, u32, u32)> = doc
                .page_infos
                .iter()
                .map(|page| (page.y, page.height, page.width))
                .collect();
            exporter::export_pages(
                image,
                &items,
                std::path::Path::new(&out_dir),
                &options,
                &pages,
            )?
        } else {
            exporter::export_chapter_v2(
                image,
                &items,
                std::path::Path::new(&out_dir),
                &options,
                offset,
            )?
        };
        Ok(ExportInfo {
            files: result
                .files
                .iter()
                .map(|path| path.display().to_string())
                .collect(),
            zip_path: result
                .zip_path
                .as_ref()
                .map(|path| path.display().to_string()),
            pages: result.files.len(),
            cuts: result.cuts,
        })
    })
    .await
    .map_err(|error| format!("Ошибка выполнения: {error}"))?
}

#[tauri::command]
async fn ai_translate_batch(
    provider: ProviderConfig,
    requests: Vec<TranslateRequest>,
    target: String,
    glossary: Vec<GlossaryEntry>,
    context: String,
    api_key: Option<String>,
) -> Result<Vec<TranslateResponse>, String> {
    let pairs: Vec<(String, String)> = requests
        .into_iter()
        .map(|request| (request.id, request.text))
        .collect();
    let terms: Vec<(String, String)> = glossary
        .into_iter()
        .map(|entry| (entry.source, entry.target))
        .collect();
    let translated = ai::translate_batch(
        &provider,
        api_key.as_deref(),
        &pairs,
        &target,
        &terms,
        &context,
    )
    .await?;
    Ok(translated
        .into_iter()
        .map(|(id, text)| TranslateResponse { id, text })
        .collect())
}

pub fn run() {
    secrets::init();
    tauri::Builder::default()
        .plugin(tauri_plugin_dialog::init())
        .plugin(tauri_plugin_process::init())
        .plugin(tauri_plugin_updater::Builder::new().build())
        .manage(AppState::default())
        .on_window_event(|window, event| {
            if let tauri::WindowEvent::CloseRequested { api, .. } = event {
                let state = window.state::<AppState>();
                if state.dirty.load(std::sync::atomic::Ordering::Relaxed) {
                    api.prevent_close();
                    let _ = window.emit("confirm-close", ());
                }
            }
        })
        .invoke_handler(tauri::generate_handler![
            open_chapter,
            startup_path,
            document_info,
            get_tile,
            page_thumbnail,
            get_pixel,
            apply_brush,
            apply_stamp,
            inpaint_rect,
            inpaint_mask,
            fill_rect,
            crop_vertical,
            remove_band,
            undo,
            redo,
            reset_clean,
            save_project,
            open_project,
            autosave_project,
            export_chapter,
            list_fonts,
            ai_settings_load,
            ai_settings_save,
            ai_key_set,
            ai_key_delete,
            ai_key_status,
            ai_models,
            ai_test_connection,
            ai_chat,
            ai_translate_selection,
            recovery_status,
            recover_autosave,
            discard_autosave,
            mark_session_clean,
            set_dirty,
            close_app,
            ocr_status,
            ocr_page,
            ocr_chapter,
            ocr_cancel,
            clean_regions,
            crop_page,
            page_infos,
            flood_fill,
            erase_to_original,
            export_chapter_v2,
            ai_translate_batch
        ])
        .run(tauri::generate_context!())
        .expect("Ошибка запуска приложения «Зато Перевели Studio»");
}
