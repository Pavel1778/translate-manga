mod ai;
mod cleaner;
mod exporter;
mod project;
mod render;
mod state;
mod stitcher;
mod util;

#[cfg(test)]
mod tests;

use base64::Engine;
use image::RgbImage;
use serde::Serialize;
use serde_json::Value;
use state::{AppState, Document};
use std::path::PathBuf;
use tauri::{Manager, State};

#[derive(Serialize)]
struct ChapterInfo {
    width: u32,
    height: u32,
    pages: usize,
    title: String,
    path: String,
    target_width: u32,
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
async fn open_chapter(app: tauri::AppHandle, path: String) -> Result<ChapterInfo, String> {
    tauri::async_runtime::spawn_blocking(move || {
        let folder = PathBuf::from(&path);
        let result = stitcher::stitch_folder(&folder)?;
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
        };
        let state = app.state::<AppState>();
        let mut guard = state.doc.lock().map_err(|_| lock_error())?;
        *guard = Some(Document::new(
            result.image,
            title,
            Some(folder),
            result.pages,
        ));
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
    let width = w.min(image.width().saturating_sub(x0)).max(1);
    let height = h.min(image.height().saturating_sub(y0)).max(1);
    let mut bytes = Vec::with_capacity((width * height * 4) as usize);
    for row in 0..height {
        for column in 0..width {
            let pixel = image.get_pixel(x0 + column, y0 + row);
            bytes.extend_from_slice(&[pixel[0], pixel[1], pixel[2], 255]);
        }
    }
    Ok(tauri::ipc::Response::new(bytes))
}

#[tauri::command]
fn get_pixel(
    state: State<'_, AppState>,
    x: i32,
    y: i32,
    layer: String,
) -> Result<[u8; 3], String> {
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
    if let Some(patch) = cleaner::brush_stroke(&mut doc.clean, &points, size, hardness, &color, opacity)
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
        Ok(saved.display().to_string())
    })
    .await
    .map_err(|error| format!("Ошибка выполнения: {error}"))?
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
        let state = app.state::<AppState>();
        let mut guard = state.doc.lock().map_err(|_| lock_error())?;
        let document = Document::new(
            loaded.original,
            title.clone(),
            Some(PathBuf::from(&path)),
            loaded.items.len(),
        );
        let mut document = document;
        document.clean = loaded.clean;
        let rev = document.rev();
        *guard = Some(document);
        Ok(ProjectInfo {
            width,
            height,
            rev,
            title,
            pages: loaded.items.len(),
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
        let saved = project::save_project(&path, &doc.clean, &doc.original, &items, &layers, &meta)?;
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
async fn ai_models(provider: ai::Provider) -> Result<Vec<String>, String> {
    ai::models(&provider).await
}

#[tauri::command]
async fn ai_chat(
    provider: ai::Provider,
    messages: Vec<Value>,
    tools: Option<Vec<Value>>,
) -> Result<Value, String> {
    ai::chat(&provider, &messages, tools.as_deref()).await
}

#[tauri::command]
async fn ai_translate_selection(
    app: tauri::AppHandle,
    provider: ai::Provider,
    x: i32,
    y: i32,
    w: u32,
    h: u32,
    target: String,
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
    ai::translate_image(&provider, &encoded, &target).await
}

pub fn run() {
    tauri::Builder::default()
        .plugin(tauri_plugin_dialog::init())
        .manage(AppState::default())
        .invoke_handler(tauri::generate_handler![
            open_chapter,
            startup_path,
            document_info,
            get_tile,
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
            ai_models,
            ai_chat,
            ai_translate_selection
        ])
        .run(tauri::generate_context!())
        .expect("Ошибка запуска приложения «Зато Перевели Studio»");
}
