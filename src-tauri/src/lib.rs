pub mod ai;
pub mod ai_settings;
pub mod analysis;
pub mod archive;
pub mod chapter;
pub mod cleaner;
pub mod crash;
pub mod dialogue;
pub mod documents;
pub mod exporter;
pub mod glossary;
pub mod manga;
#[cfg(feature = "ml")]
pub mod ml;
pub mod mt;
pub mod ocr;
pub mod offline_mt;
pub mod page_analysis;
pub mod pages;
pub mod parser;
pub mod pdf;
pub mod pipeline;
pub mod project;
pub mod psd;
pub mod qa;
pub mod recovery;
pub mod render;
mod secrets;
pub mod smart_crop;
pub mod state;
pub mod stitcher;
pub mod textfit;
pub mod translation;
pub mod util;
pub mod vision;
pub mod visualqa;
pub mod windows;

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
    pages_info: Vec<stitcher::PageInfo>,
}

fn doc_info(doc: &Document) -> DocInfo {
    DocInfo {
        width: doc.width(),
        height: doc.height(),
        rev: doc.rev(),
        title: doc.title.clone(),
        pages: doc.pages,
        path: doc.path.as_ref().map(|value| value.display().to_string()),
        pages_info: doc.page_infos.clone(),
    }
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
    pages_info: Vec<stitcher::PageInfo>,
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
    crash::record_event(format!("open_chapter: {path}"));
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
async fn open_archive(app: tauri::AppHandle, path: String) -> Result<ChapterInfo, String> {
    crash::record_event(format!("open_archive: {path}"));
    tauri::async_runtime::spawn_blocking(move || {
        let archive = PathBuf::from(&path);
        if !archive::is_supported_archive(&archive) {
            return Err("Поддерживаются только архивы .zip и .cbz".to_string());
        }
        let result = archive::import_archive(&archive)?;
        let title = archive
            .file_stem()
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
            Some(archive),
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

/// All paths the app was launched with (drained once). Used to open several
/// documents deterministically (multi-file "open with" / acceptance launches).
/// Append a frontend runtime error to `<data>/gui-errors.log` so headless GUI
/// acceptance can detect canvas/tile failures that never reach stderr. Bounded
/// to ~1 MB (rotated by truncation). Never receives secrets.
#[tauri::command]
fn append_gui_log(message: String) {
    use std::io::Write;
    let Ok(base) = crate::project::autosave_path() else {
        return;
    };
    let Some(dir) = base.parent() else {
        return;
    };
    let path = dir.join("gui-errors.log");
    if let Ok(meta) = std::fs::metadata(&path) {
        if meta.len() > 1_000_000 {
            let _ = std::fs::remove_file(&path);
        }
    }
    if let Ok(mut file) = std::fs::OpenOptions::new()
        .create(true)
        .append(true)
        .open(&path)
    {
        let _ = writeln!(file, "{message}");
    }
}

#[tauri::command]
fn startup_paths(state: State<'_, AppState>) -> Vec<String> {
    state
        .startup_paths
        .lock()
        .ok()
        .map(|mut guard| std::mem::take(&mut *guard))
        .unwrap_or_default()
}

#[tauri::command]
fn new_document(state: State<'_, AppState>, width: u32, height: u32) -> Result<DocInfo, String> {
    let width = width.clamp(100, 20_000);
    let height = height.clamp(100, 200_000);
    let image = RgbImage::from_pixel(width, height, image::Rgb([255, 255, 255]));
    let pages = vec![stitcher::PageInfo {
        index: 0,
        name: "Страница 1".into(),
        path: String::new(),
        width,
        height,
        y: 0,
        format: "png".into(),
        extension_mismatch: false,
    }];
    let mut guard = state.doc.lock().map_err(|_| lock_error())?;
    let mut document = Document::new(image, "Без названия".into(), None, 1, pages);
    document.ensure_pages();
    let info = doc_info(&document);
    *guard = Some(document);
    if let Ok(mut current) = state.current_project.lock() {
        *current = None;
    }
    Ok(info)
}

#[tauri::command]
fn document_info(state: State<'_, AppState>) -> Result<DocInfo, String> {
    let guard = state.doc.lock().map_err(|_| lock_error())?;
    let doc = guard.as_ref().ok_or_else(not_open)?;
    Ok(doc_info(doc))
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
    // Prefix the actual pixel dimensions: the requested size may be clamped to
    // the live document bounds (and the active document can change between the
    // request and this call), so the frontend must build an ImageData with the
    // real size instead of the requested one.
    Ok(tauri::ipc::Response::new(pages::tile_payload_rgba(
        image, x, y, w, h,
    )))
}

#[tauri::command]
fn page_thumbnail(
    state: State<'_, AppState>,
    index: usize,
    max_width: u32,
) -> Result<tauri::ipc::Response, String> {
    let guard = state.doc.lock().map_err(|_| lock_error())?;
    let doc = guard.as_ref().ok_or_else(not_open)?;
    let bytes = pages::page_thumbnail_rgba(&doc.clean, &doc.page_infos, index, max_width)?;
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
#[allow(clippy::too_many_arguments)]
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
fn fill_flood(
    state: State<'_, AppState>,
    x: i32,
    y: i32,
    color: String,
    tolerance: u8,
) -> Result<u64, String> {
    let mut guard = state.doc.lock().map_err(|_| lock_error())?;
    let doc = guard.as_mut().ok_or_else(not_open)?;
    if let Some(patch) = cleaner::fill_flood(&mut doc.clean, x, y, &color, tolerance) {
        doc.apply_patch(patch);
    }
    Ok(doc.rev())
}

#[tauri::command]
fn restore_brush(
    state: State<'_, AppState>,
    points: Vec<[f32; 2]>,
    size: f32,
    hardness: f32,
) -> Result<u64, String> {
    let mut guard = state.doc.lock().map_err(|_| lock_error())?;
    let doc = guard.as_mut().ok_or_else(not_open)?;
    if let Some(patch) =
        cleaner::restore_stroke(&mut doc.clean, &doc.original, &points, size, hardness)
    {
        doc.apply_patch(patch);
    }
    Ok(doc.rev())
}

fn with_doc<F>(state: State<'_, AppState>, label: &str, operation: F) -> Result<DocInfo, String>
where
    F: Fn(&RgbImage, &[stitcher::PageInfo]) -> Result<(RgbImage, Vec<stitcher::PageInfo>), String>
        + Sync,
{
    let mut guard = state.doc.lock().map_err(|_| lock_error())?;
    let doc = guard.as_mut().ok_or_else(not_open)?;
    doc.ensure_pages();
    // A freshly imported chapter has byte-identical clean and original layers.
    // Rebuilding the same strip twice in that case doubles CPU and memory
    // bandwidth for nothing; compute once and clone the result. Once the user
    // paints on the clean layer the buffers differ and the two-thread path runs.
    let identical = doc.clean.dimensions() == doc.original.dimensions()
        && doc.clean.as_raw() == doc.original.as_raw();
    let (new_clean, new_original, new_pages) = if identical {
        let (clean, pages) = operation(&doc.clean, &doc.page_infos)?;
        let original = clean.clone();
        (clean, original, pages)
    } else {
        let (clean_layer, original_layer) = std::thread::scope(|scope| {
            let worker = scope.spawn(|| operation(&doc.clean, &doc.page_infos));
            let original = operation(&doc.original, &doc.page_infos);
            let clean = worker
                .join()
                .unwrap_or_else(|_| Err("Операция со слоем прервана".into()));
            (clean, original)
        });
        let (new_clean, new_pages) = clean_layer?;
        let (new_original, _) = original_layer?;
        (new_clean, new_original, new_pages)
    };
    doc.apply_page_operation(new_clean, new_original, new_pages, label);
    Ok(doc_info(doc))
}

#[tauri::command]
async fn crop_region(
    state: State<'_, AppState>,
    x: u32,
    y: u32,
    w: u32,
    h: u32,
) -> Result<DocInfo, String> {
    with_doc(state, "Обрезка области", |image, infos| {
        pages::crop_region(image, infos, x, y, w, h)
    })
}

/// Crop a single page to a page-local rectangle. This is what the editor uses
/// for "Обрезать по выделению": the rest of the chapter is untouched.
#[tauri::command]
async fn crop_page(
    state: State<'_, AppState>,
    page_index: usize,
    x: u32,
    y: u32,
    w: u32,
    h: u32,
) -> Result<DocInfo, String> {
    with_doc(state, "Обрезка страницы", |image, infos| {
        pages::crop_page(image, infos, page_index, x, y, w, h)
    })
}

/// Crop mode B: delete the selected rectangle and close the gap. Everything
/// outside the selection survives; other pages are untouched.
#[tauri::command]
async fn delete_page_region(
    state: State<'_, AppState>,
    page_index: usize,
    x: u32,
    y: u32,
    w: u32,
    h: u32,
) -> Result<DocInfo, String> {
    with_doc(
        state,
        "Удаление выделенной области",
        |image, infos| pages::delete_page_region(image, infos, page_index, x, y, w, h),
    )
}

#[tauri::command]
async fn crop_vertical(
    state: State<'_, AppState>,
    top: u32,
    bottom: u32,
) -> Result<DocInfo, String> {
    with_doc(state, "Обрезка ленты", |image, infos| {
        let height = image.height();
        if top.saturating_add(bottom) >= height {
            return Err("Слишком большая обрезка: от ленты ничего не останется".into());
        }
        pages::crop_region(image, infos, 0, top, image.width(), height - top - bottom)
    })
}

#[tauri::command]
async fn remove_band(state: State<'_, AppState>, y0: u32, y1: u32) -> Result<DocInfo, String> {
    with_doc(state, "Удаление полосы", |image, infos| {
        pages::remove_band(image, infos, y0, y1)
    })
}

#[tauri::command]
async fn split_page(
    state: State<'_, AppState>,
    page_index: usize,
    orientation: String,
    position: u32,
    gap: u32,
) -> Result<DocInfo, String> {
    let axis = if orientation == "vertical" {
        pages::SplitAxis::Vertical
    } else {
        pages::SplitAxis::Horizontal
    };
    with_doc(
        state,
        "Разрезание страницы",
        move |image, infos| pages::split_page(image, infos, page_index, axis, position, gap),
    )
}

#[tauri::command]
async fn split_page_line(
    state: State<'_, AppState>,
    page_index: usize,
    x1: i32,
    y1: i32,
    x2: i32,
    y2: i32,
    gap: u32,
) -> Result<DocInfo, String> {
    with_doc(
        state,
        "Разрезание по линии",
        move |image, infos| pages::split_page_line(image, infos, page_index, x1, y1, x2, y2, gap),
    )
}

#[tauri::command]
async fn merge_pages(
    state: State<'_, AppState>,
    indices: Vec<usize>,
    gap: u32,
    orientation: String,
) -> Result<DocInfo, String> {
    let axis = if orientation == "horizontal" {
        pages::MergeAxis::Horizontal
    } else {
        pages::MergeAxis::Vertical
    };
    with_doc(
        state,
        "Объединение страниц",
        move |image, infos| pages::merge_pages(image, infos, &indices, gap, axis),
    )
}

#[tauri::command]
async fn transform_page(
    state: State<'_, AppState>,
    page_index: usize,
    op: String,
) -> Result<DocInfo, String> {
    let transform = match op.as_str() {
        "rotate90" => pages::PageTransform::Rotate90,
        "rotate180" => pages::PageTransform::Rotate180,
        "rotate270" => pages::PageTransform::Rotate270,
        "flip-h" => pages::PageTransform::FlipHorizontal,
        "flip-v" => pages::PageTransform::FlipVertical,
        "trim" => pages::PageTransform::Trim(12),
        other => return Err(format!("Неизвестная операция: {other}")),
    };
    with_doc(
        state,
        "Преобразование страницы",
        move |image, infos| pages::transform_page(image, infos, page_index, transform),
    )
}

#[tauri::command]
async fn resize_page(
    state: State<'_, AppState>,
    page_index: usize,
    width: u32,
    height: u32,
) -> Result<DocInfo, String> {
    with_doc(
        state,
        "Изменение размера страницы",
        move |image, infos| {
            pages::transform_page(
                image,
                infos,
                page_index,
                pages::PageTransform::Resize(width, height),
            )
        },
    )
}

#[tauri::command]
async fn resize_document(
    state: State<'_, AppState>,
    width: u32,
    height: u32,
) -> Result<DocInfo, String> {
    with_doc(
        state,
        "Изменение размера изображения",
        move |image, infos| pages::resize_document(image, infos, width, height),
    )
}

#[tauri::command]
async fn delete_page(state: State<'_, AppState>, page_index: usize) -> Result<DocInfo, String> {
    with_doc(
        state,
        "Удаление страницы",
        move |image, infos| pages::delete_page(image, infos, page_index),
    )
}

#[tauri::command]
async fn move_page(state: State<'_, AppState>, from: usize, to: usize) -> Result<DocInfo, String> {
    with_doc(
        state,
        "Перемещение страницы",
        move |image, infos| pages::move_page(image, infos, from, to),
    )
}

#[tauri::command]
async fn undo(state: State<'_, AppState>) -> Result<Option<DocInfo>, String> {
    crash::record_event("undo");
    let mut guard = state.doc.lock().map_err(|_| lock_error())?;
    let doc = guard.as_mut().ok_or_else(not_open)?;
    if doc.undo() {
        Ok(Some(doc_info(doc)))
    } else {
        Ok(None)
    }
}

#[tauri::command]
async fn redo(state: State<'_, AppState>) -> Result<Option<DocInfo>, String> {
    crash::record_event("redo");
    let mut guard = state.doc.lock().map_err(|_| lock_error())?;
    let doc = guard.as_mut().ok_or_else(not_open)?;
    if doc.redo() {
        Ok(Some(doc_info(doc)))
    } else {
        Ok(None)
    }
}

/// Rectangle of the history entry at `index` when it is a local patch.
#[tauri::command]
fn history_rect(
    state: State<'_, AppState>,
    index: usize,
) -> Result<Option<(u32, u32, u32, u32)>, String> {
    let guard = state.doc.lock().map_err(|_| lock_error())?;
    let doc = guard.as_ref().ok_or_else(not_open)?;
    Ok(doc.history_rect(index))
}

#[tauri::command]
fn history_info(state: State<'_, AppState>) -> Result<Vec<(String, bool)>, String> {
    let guard = state.doc.lock().map_err(|_| lock_error())?;
    let doc = guard.as_ref().ok_or_else(not_open)?;
    Ok(doc.history_labels())
}

#[tauri::command]
async fn reset_clean(state: State<'_, AppState>) -> Result<DocInfo, String> {
    let mut guard = state.doc.lock().map_err(|_| lock_error())?;
    let doc = guard.as_mut().ok_or_else(not_open)?;
    let original = doc.original.clone();
    doc.apply_replace(original, "Сброс клина");
    Ok(doc_info(doc))
}

#[tauri::command]
async fn save_project(
    app: tauri::AppHandle,
    path: String,
    items: Vec<Value>,
    layers: Value,
    meta: Value,
) -> Result<String, String> {
    crash::record_event(format!("save_project: {path}"));
    tauri::async_runtime::spawn_blocking(move || {
        let state = app.state::<AppState>();
        let guard = state.doc.lock().map_err(|_| lock_error())?;
        let doc = guard.as_ref().ok_or_else(not_open)?;
        let mut meta = meta;
        if let Some(object) = meta.as_object_mut() {
            object.insert(
                "page_infos".into(),
                serde_json::to_value(&doc.page_infos).unwrap_or(Value::Null),
            );
        }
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
        documents::set_active_project_path(&state, Some(saved.display().to_string()));
        let _ = recovery::mark_saved(&saved);
        Ok(saved.display().to_string())
    })
    .await
    .map_err(|error| format!("Ошибка выполнения: {error}"))?
}

#[tauri::command]
async fn open_project(app: tauri::AppHandle, path: String) -> Result<ProjectInfo, String> {
    crash::record_event(format!("open_project: {path}"));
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
        let page_infos: Vec<stitcher::PageInfo> = loaded
            .meta
            .get("page_infos")
            .and_then(|value| serde_json::from_value(value.clone()).ok())
            .unwrap_or_default();
        let state = app.state::<AppState>();
        let mut guard = state.doc.lock().map_err(|_| lock_error())?;
        let mut document = Document::new(
            loaded.original,
            title.clone(),
            Some(PathBuf::from(&path)),
            0,
            page_infos.clone(),
        );
        document.clean = loaded.clean;
        document.ensure_pages();
        // Projects saved before page metadata existed have no page_infos in the
        // manifest; return the page table the document actually uses so the UI
        // does not open them with zero pages.
        let page_infos = document.page_infos.clone();
        let rev = document.rev();
        let pages = document.pages;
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
            pages,
            path,
            items: loaded.items,
            layers: loaded.layers,
            meta: loaded.meta,
            pages_info: page_infos,
        })
    })
    .await
    .map_err(|error| format!("Ошибка выполнения: {error}"))?
}

#[derive(Serialize)]
struct DocSummaryDto {
    id: String,
    title: String,
    active: bool,
    project_path: Option<String>,
    source_path: Option<String>,
}

#[derive(Serialize)]
struct DocOpenProjectResult {
    doc_id: String,
    reused: bool,
    info: Option<ProjectInfo>,
}

#[derive(Serialize)]
struct DocOpenChapterResult {
    doc_id: String,
    reused: bool,
    info: Option<ChapterInfo>,
}

#[derive(Serialize)]
struct DocNewResult {
    doc_id: String,
    info: DocInfo,
}

#[tauri::command]
fn doc_registry_stats(state: State<'_, AppState>) -> documents::RegistryStats {
    documents::stats(&state)
}

#[tauri::command]
fn doc_list(state: State<'_, AppState>) -> Vec<DocSummaryDto> {
    documents::list(&state)
        .into_iter()
        .map(|entry| DocSummaryDto {
            id: entry.id,
            title: entry.title,
            active: entry.active,
            project_path: entry.project_path,
            source_path: entry.source_path,
        })
        .collect()
}

#[tauri::command]
fn doc_activate(state: State<'_, AppState>, doc_id: String) -> Result<(), String> {
    documents::activate(&state, &doc_id)
}

#[tauri::command]
fn doc_close(state: State<'_, AppState>, doc_id: String) -> Result<(), String> {
    documents::close(&state, &doc_id)
}

/// Restore a previously active document after a failed open so the editor never
/// ends up with an empty live slot while a tab still exists.
fn restore_after_failure(app: &tauri::AppHandle, previous: Option<String>) {
    if let Some(previous) = previous {
        let state = app.state::<AppState>();
        let _ = documents::activate(&state, &previous);
    }
}

/// Open a `.zpproj` as a document. If the path is already open, switch to the
/// existing in-memory document instead of reloading (which would drop unsaved
/// edits). `stash_active` keeps the previously live document.
#[tauri::command]
async fn doc_open_project(
    app: tauri::AppHandle,
    path: String,
) -> Result<DocOpenProjectResult, String> {
    let previous = {
        let state = app.state::<AppState>();
        if let Some(existing) = documents::find_by_path(&state, &path) {
            if documents::active_id(&state).as_deref() != Some(existing.as_str()) {
                documents::stash_active(&state)?;
                documents::activate(&state, &existing)?;
            }
            return Ok(DocOpenProjectResult {
                doc_id: existing,
                reused: true,
                info: None,
            });
        }
        let previous = documents::active_id(&state);
        documents::stash_active(&state)?;
        previous
    };
    match open_project(app.clone(), path.clone()).await {
        Ok(info) => {
            let state = app.state::<AppState>();
            let doc_id = documents::register_active(
                &state,
                info.title.clone(),
                "project".into(),
                Some(path.clone()),
                None,
            )?;
            Ok(DocOpenProjectResult {
                doc_id,
                reused: false,
                info: Some(info),
            })
        }
        Err(error) => {
            restore_after_failure(&app, previous);
            Err(error)
        }
    }
}

#[tauri::command]
async fn doc_open_chapter(
    app: tauri::AppHandle,
    path: String,
    recursive: bool,
) -> Result<DocOpenChapterResult, String> {
    let previous = {
        let state = app.state::<AppState>();
        if let Some(existing) = documents::find_by_path(&state, &path) {
            if documents::active_id(&state).as_deref() != Some(existing.as_str()) {
                documents::stash_active(&state)?;
                documents::activate(&state, &existing)?;
            }
            return Ok(DocOpenChapterResult {
                doc_id: existing,
                reused: true,
                info: None,
            });
        }
        let previous = documents::active_id(&state);
        documents::stash_active(&state)?;
        previous
    };
    match open_chapter(app.clone(), path.clone(), recursive).await {
        Ok(info) => {
            let state = app.state::<AppState>();
            let doc_id = documents::register_active(
                &state,
                info.title.clone(),
                "chapter".into(),
                None,
                Some(path.clone()),
            )?;
            Ok(DocOpenChapterResult {
                doc_id,
                reused: false,
                info: Some(info),
            })
        }
        Err(error) => {
            restore_after_failure(&app, previous);
            Err(error)
        }
    }
}

#[tauri::command]
async fn doc_open_archive(
    app: tauri::AppHandle,
    path: String,
) -> Result<DocOpenChapterResult, String> {
    let previous = {
        let state = app.state::<AppState>();
        if let Some(existing) = documents::find_by_path(&state, &path) {
            if documents::active_id(&state).as_deref() != Some(existing.as_str()) {
                documents::stash_active(&state)?;
                documents::activate(&state, &existing)?;
            }
            return Ok(DocOpenChapterResult {
                doc_id: existing,
                reused: true,
                info: None,
            });
        }
        let previous = documents::active_id(&state);
        documents::stash_active(&state)?;
        previous
    };
    match open_archive(app.clone(), path.clone()).await {
        Ok(info) => {
            let state = app.state::<AppState>();
            let doc_id = documents::register_active(
                &state,
                info.title.clone(),
                "chapter".into(),
                None,
                Some(path.clone()),
            )?;
            Ok(DocOpenChapterResult {
                doc_id,
                reused: false,
                info: Some(info),
            })
        }
        Err(error) => {
            restore_after_failure(&app, previous);
            Err(error)
        }
    }
}

#[tauri::command]
fn doc_new_document(
    app: tauri::AppHandle,
    width: u32,
    height: u32,
) -> Result<DocNewResult, String> {
    let state = app.state::<AppState>();
    let previous = documents::active_id(&state);
    documents::stash_active(&state)?;
    match new_document(app.state::<AppState>(), width, height) {
        Ok(info) => {
            let doc_id =
                documents::register_active(&state, info.title.clone(), "new".into(), None, None)?;
            Ok(DocNewResult { doc_id, info })
        }
        Err(error) => {
            restore_after_failure(&app, previous);
            Err(error)
        }
    }
}

/// Per-document autosave. Works for the active document and for a stashed
/// (inactive) one, so every dirty document can be recovered independently and
/// one document's autosave never overwrites another's.
#[tauri::command]
#[allow(clippy::too_many_arguments)]
async fn doc_autosave(
    app: tauri::AppHandle,
    doc_id: String,
    title: String,
    kind: String,
    project_path: Option<String>,
    items: Vec<Value>,
    layers: Value,
    meta: Value,
) -> Result<String, String> {
    tauri::async_runtime::spawn_blocking(move || {
        let state = app.state::<AppState>();
        let path = crate::project::autosave_path_for(&doc_id)?;
        let active = documents::active_id(&state);
        if active.as_deref() == Some(doc_id.as_str()) {
            let guard = state.doc.lock().map_err(|_| lock_error())?;
            let doc = guard.as_ref().ok_or_else(not_open)?;
            let mut meta = meta;
            if let Some(object) = meta.as_object_mut() {
                object.insert(
                    "page_infos".into(),
                    serde_json::to_value(&doc.page_infos).unwrap_or(Value::Null),
                );
            }
            crate::project::save_project(&path, &doc.clean, &doc.original, &items, &layers, &meta)?;
        } else {
            documents::save_inactive_to(&state, &doc_id, &path, meta, &items, &layers)?;
        }
        recovery::mark_doc_dirty(&doc_id, &title, &kind, project_path.as_deref());
        Ok(path.display().to_string())
    })
    .await
    .map_err(|error| format!("Ошибка выполнения: {error}"))?
}

#[tauri::command]
fn save_document_session(docs: Vec<recovery::SessionDoc>) -> Result<(), String> {
    recovery::save_session(docs)
}

#[tauri::command]
fn load_document_session() -> Vec<recovery::SessionDoc> {
    recovery::load_session_docs()
}

#[tauri::command]
fn doc_recovery_list() -> Vec<recovery::DocRecovery> {
    recovery::recovery_list()
}

#[tauri::command]
async fn doc_recover(app: tauri::AppHandle, doc_id: String) -> Result<ProjectInfo, String> {
    tauri::async_runtime::spawn_blocking(move || {
        let state = app.state::<AppState>();
        if documents::exists(&state, &doc_id) {
            return Err("Документ уже открыт".to_string());
        }
        let loaded = recovery::recover_doc(&doc_id)?;
        let title = loaded
            .meta
            .get("title")
            .and_then(|value| value.as_str())
            .unwrap_or("Восстановленный проект")
            .to_string();
        let width = loaded.clean.width();
        let height = loaded.clean.height();
        let page_infos: Vec<stitcher::PageInfo> = loaded
            .meta
            .get("page_infos")
            .and_then(|value| serde_json::from_value(value.clone()).ok())
            .unwrap_or_default();
        let sessions = recovery::load_session_docs();
        let entry = sessions.iter().find(|doc| doc.doc_id == doc_id);
        let project_path = entry.and_then(|doc| doc.project_path.clone());
        let source_path = entry.and_then(|doc| doc.source_path.clone());
        let kind = entry
            .map(|doc| doc.kind.clone())
            .unwrap_or_else(|| "project".to_string());
        documents::stash_active(&state)?;
        let mut document = Document::new(
            loaded.original,
            title.clone(),
            project_path.as_ref().map(PathBuf::from),
            0,
            page_infos.clone(),
        );
        document.clean = loaded.clean;
        document.ensure_pages();
        let rev = document.rev();
        let pages = document.pages;
        *state.doc.lock().map_err(|_| lock_error())? = Some(document);
        if let Ok(mut current) = state.current_project.lock() {
            *current = project_path.clone();
        }
        documents::insert_active_with_id(
            &state,
            &doc_id,
            title.clone(),
            kind,
            project_path.clone(),
            source_path,
        )?;
        Ok(ProjectInfo {
            width,
            height,
            rev,
            title,
            pages,
            path: project_path.unwrap_or_default(),
            items: loaded.items,
            layers: loaded.layers,
            meta: loaded.meta,
            pages_info: page_infos,
        })
    })
    .await
    .map_err(|error| format!("Ошибка выполнения: {error}"))?
}

#[tauri::command]
fn doc_discard_autosave(doc_id: String) -> Result<(), String> {
    recovery::discard_doc(&doc_id)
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
        let mut meta = meta;
        if let Some(object) = meta.as_object_mut() {
            object.insert(
                "page_infos".into(),
                serde_json::to_value(&doc.page_infos).unwrap_or(Value::Null),
            );
        }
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
    exporter::reset_cancel();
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
#[allow(clippy::too_many_arguments)]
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
        let page_infos: Vec<stitcher::PageInfo> = loaded
            .meta
            .get("page_infos")
            .and_then(|value| serde_json::from_value(value.clone()).ok())
            .unwrap_or_default();
        let project_path = info.project_path.clone();
        let state = app.state::<AppState>();
        let mut guard = state.doc.lock().map_err(|_| lock_error())?;
        let mut document = Document::new(
            loaded.original,
            title.clone(),
            project_path.as_ref().map(PathBuf::from),
            0,
            page_infos.clone(),
        );
        document.clean = loaded.clean;
        document.ensure_pages();
        let rev = document.rev();
        let pages = document.pages;
        *guard = Some(document);
        if let Ok(mut current) = state.current_project.lock() {
            *current = project_path.clone();
        }
        Ok(ProjectInfo {
            width,
            height,
            rev,
            title,
            pages,
            path: project_path.unwrap_or_default(),
            items: loaded.items,
            layers: loaded.layers,
            meta: loaded.meta,
            pages_info: page_infos,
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
        let mut result = ocr::recognize_page_auto(&crop, page_index, &language)?;
        for region in &mut result.regions {
            region.y += offset as f32;
        }
        Ok(result)
    })
    .await
    .map_err(|error| format!("Ошибка выполнения: {error}"))?
}

/// Recognise text inside a page-local rectangle only (the OCR tool's selection).
#[tauri::command]
async fn ocr_region(
    app: tauri::AppHandle,
    page_index: usize,
    x: u32,
    y: u32,
    w: u32,
    h: u32,
    language: String,
) -> Result<ocr::OcrRegionResult, String> {
    tauri::async_runtime::spawn_blocking(move || {
        let crop = {
            let state = app.state::<AppState>();
            let guard = state.doc.lock().map_err(|_| lock_error())?;
            let doc = guard.as_ref().ok_or_else(not_open)?;
            let page = doc
                .page_infos
                .get(page_index)
                .ok_or_else(|| format!("Страница {} не найдена", page_index + 1))?;
            let page_width = page.width.min(doc.original.width()).max(1);
            let page_top = page.y.min(doc.original.height().saturating_sub(1));
            let page_height = page
                .height
                .min(doc.original.height().saturating_sub(page_top))
                .max(1);
            // Clamp the selection to the page, then read it from the original.
            let rx = x.min(page_width.saturating_sub(1));
            let ry = y.min(page_height.saturating_sub(1));
            let rw = w.min(page_width - rx).max(1);
            let rh = h.min(page_height - ry).max(1);
            image::imageops::crop_imm(&doc.original, rx, page_top + ry, rw, rh).to_image()
        };
        ocr::recognize_region(&crop, &language)
    })
    .await
    .map_err(|error| format!("Ошибка выполнения: {error}"))?
}

/// Cap on pages recognised at once: every page in a window holds its own
/// bitmap and a Tesseract process, so the window stays bounded even on hosts
/// that report many cores.
const MAX_PARALLEL_OCR_PAGES: usize = 8;

#[tauri::command]
async fn ocr_chapter(
    app: tauri::AppHandle,
    language: String,
    skip_pages: Option<Vec<usize>>,
) -> Result<ocr::OcrChapterResult, String> {
    crash::record_event(format!("ocr_chapter: {language}"));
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

        let outcome = ocr::run_chapter_ocr(
            &targets,
            rayon::current_num_threads().min(MAX_PARALLEL_OCR_PAGES),
            &language,
            &state.ocr_cancel,
            |index| {
                let guard = state.doc.lock().map_err(|_| lock_error())?;
                let doc = guard.as_ref().ok_or_else(not_open)?;
                let page = doc
                    .page_infos
                    .get(index)
                    .ok_or_else(|| format!("Страница {} не найдена", index + 1))?;
                let width = page.width.min(doc.original.width()).max(1);
                let y = page.y.min(doc.original.height().saturating_sub(1));
                let height = page
                    .height
                    .min(doc.original.height().saturating_sub(y))
                    .max(1);
                Ok((
                    image::imageops::crop_imm(&doc.original, 0, y, width, height).to_image(),
                    y,
                ))
            },
            ocr::recognize_page_auto,
            |done, page, regions, error| {
                let _ = app.emit(
                    "ocr-progress",
                    ocr::OcrProgress {
                        done,
                        total: target_total,
                        page,
                        regions,
                        error: error.map(str::to_string),
                        cancelled: false,
                    },
                );
            },
        );

        let total_regions: usize = outcome.pages.iter().map(|page| page.regions.len()).sum();
        let low_confidence = outcome
            .pages
            .iter()
            .flat_map(|page| page.regions.iter())
            .filter(|region| region.confidence < 60.0)
            .count();
        let processed_pages = outcome.pages.len();
        let empty_pages = outcome.pages.iter().filter(|page| page.empty).count();
        Ok(ocr::OcrChapterResult {
            pages: outcome.pages,
            total_regions,
            processed_pages,
            empty_pages,
            skipped_pages,
            low_confidence,
            cancelled: outcome.cancelled,
            elapsed_ms: started.elapsed().as_millis() as u64,
            errors: outcome.errors,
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
        let before = state::encode_snapshot(&before)?;
        let after = state::encode_snapshot(&after)?;
        doc.push(HistoryEntry::Replace {
            before,
            after,
            label: "Очистка областей".into(),
        });
        Ok(doc.rev())
    })
    .await
    .map_err(|error| format!("Ошибка выполнения: {error}"))?
}

/// Whether a directory has any entries. Used by the GUI to ask before an
/// export overwrites existing files with the same page names.
#[tauri::command]
fn export_directory_is_empty(path: String) -> Result<bool, String> {
    let entries = std::fs::read_dir(&path)
        .map_err(|error| format!("Не удалось прочитать папку экспорта: {error}"))?;
    Ok(entries.filter_map(Result::ok).next().is_none())
}

/// Request cancellation of the running export. The export command checks the
/// flag between pages and removes partially written output.
#[tauri::command]
fn export_cancel() {
    exporter::request_cancel();
}

#[tauri::command]
async fn export_chapter_v2(
    app: tauri::AppHandle,
    out_dir: String,
    options: exporter::ExportOptions,
    items: Vec<Value>,
) -> Result<ExportInfo, String> {
    crash::record_event(format!("export: {} -> {out_dir}", options.format));
    exporter::reset_cancel();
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
            let (start, end) =
                exporter::page_range(doc.page_infos.len(), options.page_start, options.page_end)?;
            let pages: Vec<(u32, u32, u32)> = doc
                .page_infos
                .iter()
                .skip(start)
                .take(end - start)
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

/// Machine translation through a non-LLM provider (LibreTranslate, DeepL).
/// When the frontend does not send a key, read the one stored in the OS
/// keyring so a key is never persisted in WebView localStorage.
#[tauri::command]
async fn mt_translate(mut request: mt::MtRequest) -> Result<String, String> {
    if request
        .api_key
        .as_deref()
        .map(str::trim)
        .unwrap_or("")
        .is_empty()
    {
        let provider_id = match request.provider {
            mt::MtProvider::Libretranslate => "mt-libretranslate",
            mt::MtProvider::Deepl => "mt-deepl",
        };
        request.api_key = secrets::get(provider_id)?;
    }
    mt::translate(request).await
}

/// Offline translation status: which models are installed and usable.
#[tauri::command]
fn offline_mt_status() -> offline_mt::OfflineStatus {
    offline_mt::status()
}

/// Every published Argos model, with an `installed` flag.
#[tauri::command]
async fn offline_mt_available() -> Result<Vec<offline_mt::ModelInfo>, String> {
    offline_mt::available_models().await
}

/// Download and install a model, streaming progress events to the UI.
#[tauri::command]
async fn offline_mt_install(
    app: tauri::AppHandle,
    from_code: String,
    to_code: String,
    download_url: String,
) -> Result<(), String> {
    offline_mt::install_model(&from_code, &to_code, &download_url, |progress| {
        let _ = app.emit("offline-mt-progress", progress);
    })
    .await
}

#[tauri::command]
fn offline_mt_remove(from_code: String, to_code: String) -> Result<(), String> {
    offline_mt::remove_model(&from_code, &to_code)
}

/// Translate text fully offline using installed CTranslate2 models.
#[tauri::command]
async fn offline_mt_translate(
    from_code: String,
    to_code: String,
    text: String,
    glossary: Option<Vec<GlossaryEntry>>,
) -> Result<String, String> {
    offline_mt::reset_cancel();
    tauri::async_runtime::spawn_blocking(move || {
        let glossary: Vec<(String, String)> = glossary
            .unwrap_or_default()
            .into_iter()
            .map(|entry| (entry.source, entry.target))
            .collect();
        offline_mt::translate_with_glossary(
            offline_mt::cache(),
            &from_code,
            &to_code,
            &text,
            &glossary,
        )
    })
    .await
    .map_err(|error| format!("Ошибка выполнения: {error}"))?
}

/// Ask the running offline translation to stop between chunks.
#[tauri::command]
fn offline_mt_cancel() {
    offline_mt::cancel();
}

#[tauri::command]
async fn ai_translate_batch(
    provider: ProviderConfig,
    requests: Vec<TranslateRequest>,
    target: String,
    glossary: Vec<GlossaryEntry>,
    context: String,
    instructions: Option<String>,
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
        instructions.as_deref().unwrap_or(""),
    )
    .await?;
    Ok(translated
        .into_iter()
        .map(|(id, text)| TranslateResponse { id, text })
        .collect())
}

fn page_analysis_options(
    mode: Option<String>,
    margin: Option<u32>,
    deskew: Option<bool>,
) -> page_analysis::AnalyzeOptions {
    page_analysis::AnalyzeOptions {
        mode: mode
            .as_deref()
            .and_then(page_analysis::CropMode::parse)
            .unwrap_or(page_analysis::CropMode::Smart),
        margin: margin.unwrap_or(4),
        detect_skew: deskew.unwrap_or(false),
        apply_deskew: deskew.unwrap_or(false),
        ..Default::default()
    }
}

fn decode_page(path: &str) -> Result<image::RgbImage, String> {
    let mut reader = image::ImageReader::open(path)
        .map_err(|error| format!("Не удалось открыть {path}: {error}"))?
        .with_guessed_format()
        .map_err(|error| format!("Формат {path}: {error}"))?;
    reader.limits(util::decode_limits());
    reader
        .decode()
        .map(|image| image.to_rgb8())
        .map_err(|error| format!("Декодирование {path}: {error}"))
}

/// Analyse one or more pages and return crop/blank/duplicate/skew decisions
/// without changing any file. The UI draws the returned rectangles as a preview.
#[tauri::command]
fn analyze_pages(
    paths: Vec<String>,
    mode: Option<String>,
    margin: Option<u32>,
    deskew: Option<bool>,
) -> Result<Vec<page_analysis::PageAnalysis>, String> {
    let options = page_analysis_options(mode, margin, deskew);
    let images: Vec<image::RgbImage> = paths
        .iter()
        .map(|path| decode_page(path))
        .collect::<Result<_, _>>()?;
    Ok(page_analysis::analyze_pages(&images, &options))
}

/// Write cropped copies of a folder to `out`. Originals are never modified.
#[tauri::command]
fn apply_smart_crops(
    folder: String,
    out: String,
    mode: Option<String>,
    margin: Option<u32>,
    deskew: Option<bool>,
) -> Result<Vec<String>, String> {
    let options = page_analysis_options(mode, margin, deskew);
    let mut entries: Vec<PathBuf> = std::fs::read_dir(&folder)
        .map_err(|error| format!("Не удалось прочитать {folder}: {error}"))?
        .filter_map(|entry| entry.ok().map(|entry| entry.path()))
        .filter(|path| {
            path.extension()
                .and_then(|extension| extension.to_str())
                .map(|extension| {
                    matches!(
                        extension.to_ascii_lowercase().as_str(),
                        "png" | "jpg" | "jpeg" | "webp" | "bmp" | "tif" | "tiff"
                    )
                })
                .unwrap_or(false)
        })
        .collect();
    entries.sort_by(|left, right| {
        util::natural_cmp(
            &left.file_name().unwrap_or_default().to_string_lossy(),
            &right.file_name().unwrap_or_default().to_string_lossy(),
        )
    });
    let mut images = Vec::with_capacity(entries.len());
    for path in &entries {
        images.push(decode_page(&path.display().to_string())?);
    }
    let analyses = page_analysis::analyze_pages(&images, &options);
    std::fs::create_dir_all(&out).map_err(|error| format!("Не удалось создать {out}: {error}"))?;
    let mut written = Vec::new();
    for (index, ((path, image), analysis)) in entries
        .iter()
        .zip(images.iter())
        .zip(analyses.iter())
        .enumerate()
    {
        let (image, angle) = if deskew.unwrap_or(false) {
            page_analysis::deskew_image(image, analysis)
        } else {
            (image.clone(), 0.0)
        };
        let _ = angle;
        let cropped = page_analysis::apply_crop(&image, analysis);
        let stem = path
            .file_stem()
            .map(|stem| stem.to_string_lossy().to_string())
            .unwrap_or_else(|| format!("page-{:03}", index + 1));
        let target = std::path::Path::new(&out).join(format!("{stem}.png"));
        cropped
            .save(&target)
            .map_err(|error| format!("Сохранение {}: {error}", target.display()))?;
        written.push(target.display().to_string());
    }
    Ok(written)
}

/// Run a TOML job through the same pipeline the `tmanga` CLI uses.
#[tauri::command]
async fn pipeline_run(path: String) -> Result<pipeline::PipelineReport, String> {
    tauri::async_runtime::spawn_blocking(move || {
        pipeline::runner::run_job(std::path::Path::new(&path))
    })
    .await
    .map_err(|error| format!("Ошибка выполнения: {error}"))?
}

/// Validate a TOML job without running it.
#[tauri::command]
fn pipeline_validate(path: String) -> Result<Vec<String>, String> {
    pipeline::runner::validate_job(std::path::Path::new(&path))
        .map(|stages| stages.into_iter().map(str::to_string).collect())
}

/// Read-only chapter analysis for the app: page kinds, chapter map and
/// smart-crop proposals. Does not run OCR and does not apply any crop.
#[tauri::command]
fn analyze_chapter(path: String) -> Result<analysis::ChapterAnalysis, String> {
    analysis::analyze_chapter(std::path::Path::new(&path))
}

/// Names of the stages the pipeline can run.
#[tauri::command]
fn pipeline_stages() -> Vec<String> {
    pipeline::stage::registered_stages()
        .iter()
        .map(|name| (*name).to_string())
        .collect()
}

#[derive(Debug, serde::Deserialize)]
#[serde(rename_all = "camelCase")]
struct ParserRequest {
    slug: Option<String>,
    url: Option<String>,
    chapters: Option<String>,
    out_dir: String,
    profile_dir: Option<String>,
    #[serde(default = "parser_headed_default")]
    headed: bool,
    workers: Option<usize>,
    #[serde(default)]
    split_tall: bool,
    max_height: Option<u32>,
    #[serde(default)]
    merge_full: bool,
    #[serde(default)]
    dry_run: bool,
}

fn parser_headed_default() -> bool {
    true
}

#[derive(Clone, serde::Serialize)]
#[serde(rename_all = "camelCase")]
struct ParserProgress {
    phase: String,
    chapter: u32,
    done: usize,
    total: usize,
    message: String,
}

#[derive(serde::Serialize)]
#[serde(rename_all = "camelCase")]
struct ParserChapterReport {
    chapter: u32,
    saved: usize,
    skipped: usize,
    failed: usize,
    split: usize,
    merged: Option<String>,
    errors: Vec<String>,
}

#[derive(serde::Serialize)]
#[serde(rename_all = "camelCase")]
struct ParserReport {
    dry_run: bool,
    chapters: Vec<u32>,
    results: Vec<ParserChapterReport>,
}

struct ParserSink {
    app: tauri::AppHandle,
    chapter: u32,
    phase: &'static str,
}

impl parser::ProgressSink for ParserSink {
    fn on_image(&self, done: usize, total: usize) {
        let _ = self.app.emit(
            "parser-progress",
            ParserProgress {
                phase: self.phase.into(),
                chapter: self.chapter,
                done,
                total,
                message: format!("изображение {done}/{total}"),
            },
        );
    }

    fn is_cancelled(&self) -> bool {
        self.app
            .state::<AppState>()
            .parser_cancel
            .load(std::sync::atomic::Ordering::Relaxed)
    }
}

fn parser_cancelled(app: &tauri::AppHandle) -> bool {
    app.state::<AppState>()
        .parser_cancel
        .load(std::sync::atomic::Ordering::Relaxed)
}

#[tauri::command]
async fn parser_download(
    app: tauri::AppHandle,
    request: ParserRequest,
) -> Result<ParserReport, String> {
    if request.slug.is_some() == request.url.is_some() {
        return Err("нужен либо slug, либо URL главы (ровно один)".into());
    }
    if request.slug.is_some() && request.chapters.is_none() {
        return Err("для slug обязателен список глав, например latest:5".into());
    }
    if request.out_dir.trim().is_empty() {
        return Err("не выбрана папка загрузки".into());
    }
    app.state::<AppState>()
        .parser_cancel
        .store(false, std::sync::atomic::Ordering::Relaxed);
    let profile_dir = request
        .profile_dir
        .as_deref()
        .map(std::path::PathBuf::from)
        .unwrap_or_else(|| std::env::temp_dir().join("zps-parser-profile"));
    let browser_options = parser::BrowserOptions {
        profile_dir,
        headed: request.headed,
        executable: parser::browser::default_executable(),
        ..Default::default()
    };
    let collect_options = parser::CollectOptions::default();
    let post_options = parser::PostOptions {
        split_tall: request.split_tall,
        max_height: request.max_height.unwrap_or(4000).max(1),
        merge_full: request.merge_full,
    };

    let chapters = if let Some(url) = &request.url {
        let number = parser::sites::extract_chapter_number("", "", url)
            .ok_or_else(|| format!("не удалось определить номер главы из {url}"))?;
        vec![parser::ChapterInfo {
            number,
            title: format!("Глава {number}"),
            urls: vec![url.clone()],
        }]
    } else {
        let slug = request.slug.as_deref().unwrap_or_default();
        let selector = parser::parse_selector(request.chapters.as_deref().unwrap_or("all"))?;
        match parser::selector_numbers(&selector) {
            // Explicit numbers: build the twmanga URLs directly so any chapter
            // can be fetched, even one that is not linked on the comic page.
            Some(numbers) => numbers
                .into_iter()
                .map(|number| parser::ChapterInfo {
                    number,
                    title: format!("Глава {number}"),
                    urls: parser::sites::chapter_urls(slug, number),
                })
                .collect(),
            None => {
                let slug_url = parser::sites::slug_url(slug);
                let session = parser::BrowserSession::open(&browser_options).await?;
                let discovered = parser::discover(&session, &slug_url).await;
                session.close().await;
                let discovered = discovered?;
                let available: Vec<u32> = discovered.iter().map(|chapter| chapter.number).collect();
                let selected = parser::select_chapters(&selector, &available);
                discovered
                    .into_iter()
                    .filter(|chapter| selected.contains(&chapter.number))
                    .collect()
            }
        }
    };
    if chapters.is_empty() {
        return Err("выбранные главы не найдены на странице".into());
    }
    let chapter_numbers: Vec<u32> = chapters.iter().map(|chapter| chapter.number).collect();
    if request.dry_run {
        return Ok(ParserReport {
            dry_run: true,
            chapters: chapter_numbers,
            results: Vec::new(),
        });
    }

    let out_dir = std::path::PathBuf::from(&request.out_dir);
    let cache_dir = browser_options.profile_dir.join("cache");
    let session = parser::BrowserSession::open(&browser_options).await?;
    let mut collected = Vec::new();
    for chapter in chapters {
        if parser_cancelled(&app) {
            break;
        }
        let _ = app.emit(
            "parser-progress",
            ParserProgress {
                phase: "collect".into(),
                chapter: chapter.number,
                done: 0,
                total: 0,
                message: format!("глава {}: собираю изображения", chapter.number),
            },
        );
        let images = parser::collect_chapter(
            &session,
            chapter.number,
            &chapter.urls,
            &collect_options,
            &cache_dir,
        )
        .await?;
        collected.push((chapter, images));
    }
    let cookie = session.cookies_header().await.unwrap_or(None);
    session.close().await;

    let mut results = Vec::new();
    for (chapter, images) in collected {
        if parser_cancelled(&app) {
            break;
        }
        let output_dir = out_dir.join(format!("Глава_{}", chapter.number));
        let options = parser::DownloadOptions {
            output_dir: output_dir.clone(),
            workers: request.workers.unwrap_or(6).max(1),
            cookie: cookie.clone(),
            ..Default::default()
        };
        let sink = std::sync::Arc::new(ParserSink {
            app: app.clone(),
            chapter: chapter.number,
            phase: "download",
        });
        let report = parser::download::download_images(&images, &options, sink).await?;
        let post = parser::postprocess::postprocess_chapter(
            &output_dir,
            post_options.split_tall,
            post_options.max_height,
            post_options.merge_full,
        )?;
        let _ = app.emit(
            "parser-progress",
            ParserProgress {
                phase: "done".into(),
                chapter: chapter.number,
                done: report.saved + report.skipped,
                total: images.len(),
                message: format!(
                    "глава {}: сохранено {}, пропущено {}, ошибок {}",
                    chapter.number, report.saved, report.skipped, report.failed
                ),
            },
        );
        results.push(ParserChapterReport {
            chapter: chapter.number,
            saved: report.saved,
            skipped: report.skipped,
            failed: report.failed,
            split: post.split,
            merged: post.merged.map(|path| path.display().to_string()),
            errors: report.errors,
        });
    }
    Ok(ParserReport {
        dry_run: false,
        chapters: chapter_numbers,
        results,
    })
}

#[tauri::command]
fn parser_cancel(state: State<'_, AppState>) {
    state
        .parser_cancel
        .store(true, std::sync::atomic::Ordering::Relaxed);
}

pub fn run() {
    crash::install_panic_hook();
    secrets::init();
    tauri::Builder::default()
        .plugin(tauri_plugin_dialog::init())
        .plugin(tauri_plugin_process::init())
        .plugin(tauri_plugin_updater::Builder::new().build())
        .manage(AppState::default())
        .manage(windows::WindowRegistry::default())
        .on_window_event(windows::handle_window_event)
        .invoke_handler(tauri::generate_handler![
            open_chapter,
            open_archive,
            doc_open_project,
            doc_open_chapter,
            doc_open_archive,
            doc_new_document,
            doc_list,
            doc_registry_stats,
            doc_activate,
            doc_close,
            doc_autosave,
            doc_recovery_list,
            doc_recover,
            doc_discard_autosave,
            save_document_session,
            load_document_session,
            startup_path,
            startup_paths,
            analyze_pages,
            apply_smart_crops,
            pipeline_run,
            pipeline_validate,
            pipeline_stages,
            analyze_chapter,
            parser_download,
            parser_cancel,
            append_gui_log,
            new_document,
            document_info,
            get_tile,
            page_thumbnail,
            get_pixel,
            apply_brush,
            apply_stamp,
            inpaint_rect,
            inpaint_mask,
            fill_rect,
            fill_flood,
            restore_brush,
            crop_region,
            crop_page,
            delete_page_region,
            crop_vertical,
            remove_band,
            split_page,
            split_page_line,
            merge_pages,
            transform_page,
            resize_page,
            resize_document,
            delete_page,
            move_page,
            history_info,
            history_rect,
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
            ocr_status,
            ocr_page,
            ocr_region,
            ocr_chapter,
            ocr_cancel,
            clean_regions,
            export_chapter_v2,
            export_directory_is_empty,
            export_cancel,
            ai_translate_batch,
            mt_translate,
            offline_mt_status,
            offline_mt_available,
            offline_mt_install,
            offline_mt_remove,
            offline_mt_translate,
            offline_mt_cancel,
            windows::create_view_window,
            windows::list_view_windows,
            windows::close_view_window,
            windows::close_all_view_windows,
            windows::focus_view_window,
            windows::focus_main_window,
            windows::publish_window_snapshot,
            windows::get_window_snapshot,
            windows::set_main_dirty,
            windows::close_main_window,
            windows::set_main_title,
            windows::load_workspaces,
            windows::save_workspaces
        ])
        .run(tauri::generate_context!())
        .expect("Ошибка запуска приложения «Зато Перевели Studio»");
}
