use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::Mutex;
use tauri::{AppHandle, Emitter, Manager, State, WebviewUrl, WebviewWindowBuilder};

pub const WINDOWS_CHANGED: &str = "zps://windows-changed";
pub const SNAPSHOT_UPDATED: &str = "zps://window-snapshot";
pub const CLOSE_REQUESTED: &str = "zps://close-requested";
const MAIN_LABEL: &str = "main";
const MAX_WORKSPACE_BYTES: u64 = 2 * 1024 * 1024;

/// Satellite windows are read-only views of the single editor document.
/// Creating a second editor would duplicate the vector state and risk lost
/// updates, so the editor intentionally stays the single source of truth.
const VIEW_KINDS: &[&str] = &["original", "translation", "compare", "page"];

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct WindowInfo {
    pub id: String,
    pub kind: String,
    pub page_index: usize,
    pub document_title: String,
    pub title: String,
    pub width: u32,
    pub height: u32,
    pub created_at: u64,
}

#[derive(Default)]
pub struct WindowRegistry {
    inner: Mutex<HashMap<String, WindowInfo>>,
    snapshot: Mutex<Option<Value>>,
    next_id: AtomicU64,
    dirty: AtomicBool,
    allow_close: AtomicBool,
}

impl WindowRegistry {
    pub fn insert(&self, info: WindowInfo) {
        if let Ok(mut map) = self.inner.lock() {
            map.insert(info.id.clone(), info);
        }
    }

    pub fn remove(&self, id: &str) -> Option<WindowInfo> {
        self.inner.lock().ok()?.remove(id)
    }

    pub fn list(&self) -> Vec<WindowInfo> {
        let mut windows: Vec<WindowInfo> = self
            .inner
            .lock()
            .map(|map| map.values().cloned().collect())
            .unwrap_or_default();
        windows.sort_by_key(|window| window.created_at);
        windows
    }

    pub fn contains(&self, id: &str) -> bool {
        self.inner
            .lock()
            .map(|map| map.contains_key(id))
            .unwrap_or(false)
    }

    pub fn next_label(&self) -> String {
        loop {
            let value = self.next_id.fetch_add(1, Ordering::SeqCst) + 1;
            let label = format!("view-{value}");
            if !self.contains(&label) {
                return label;
            }
        }
    }

    pub fn set_snapshot(&self, value: Value) {
        if let Ok(mut snapshot) = self.snapshot.lock() {
            *snapshot = Some(value);
        }
    }

    pub fn snapshot(&self) -> Option<Value> {
        self.snapshot.lock().ok().and_then(|value| value.clone())
    }

    pub fn set_dirty(&self, dirty: bool) {
        self.dirty.store(dirty, Ordering::SeqCst);
        if !dirty {
            self.allow_close.store(false, Ordering::SeqCst);
        }
    }

    pub fn is_dirty(&self) -> bool {
        self.dirty.load(Ordering::SeqCst)
    }

    pub fn allow_close(&self) {
        self.allow_close.store(true, Ordering::SeqCst);
    }

    pub fn close_allowed(&self) -> bool {
        self.allow_close.load(Ordering::SeqCst)
    }
}

/// Shortens a document name for an OS window title. Mirrors `shortenTitle`
/// in `src/lib/windowModel.ts`.
pub fn shorten_title(title: &str, max: usize) -> String {
    let compact = title.split_whitespace().collect::<Vec<_>>().join(" ");
    if compact.is_empty() {
        return "Без названия".to_string();
    }
    if compact.chars().count() <= max {
        return compact;
    }
    let mut out: String = compact.chars().take(max.saturating_sub(1)).collect();
    out.push('…');
    out
}

pub fn build_title(document_title: &str, kind: &str, page_index: usize) -> String {
    let doc = shorten_title(document_title, 42);
    match kind {
        "original" => format!("{doc} — Оригинал"),
        "translation" => format!("{doc} — Перевод"),
        "compare" => format!("{doc} — Сравнение"),
        "page" => format!("{doc} — Страница {}", page_index + 1),
        _ => format!("{doc} — Редактор"),
    }
}

fn default_size(kind: &str) -> (u32, u32) {
    match kind {
        "compare" => (1400, 900),
        "page" => (900, 1000),
        _ => (1000, 900),
    }
}

#[tauri::command]
pub fn create_view_window(
    app: AppHandle,
    registry: State<'_, WindowRegistry>,
    kind: String,
    page_index: usize,
    document_title: String,
    width: Option<u32>,
    height: Option<u32>,
) -> Result<WindowInfo, String> {
    let kind = kind.trim().to_string();
    if !VIEW_KINDS.contains(&kind.as_str()) {
        return Err(format!("Неподдерживаемый тип окна: {kind}"));
    }
    let label = registry.next_label();
    let title = build_title(&document_title, &kind, page_index);
    let (default_width, default_height) = default_size(&kind);
    let width = width.unwrap_or(default_width).clamp(320, 4000);
    let height = height.unwrap_or(default_height).clamp(320, 4000);
    let params = serde_json::json!({
        "id": label,
        "kind": kind,
        "pageIndex": page_index,
        "title": title,
        "documentTitle": document_title,
        "viewer": true,
    });
    let script = format!(
        "window.__ZPS_VIEW__ = {};",
        serde_json::to_string(&params).map_err(|error| error.to_string())?
    );
    let info = WindowInfo {
        id: label.clone(),
        kind: kind.clone(),
        page_index,
        document_title: document_title.clone(),
        title: title.clone(),
        width,
        height,
        created_at: now_millis(),
    };
    registry.insert(info.clone());

    let builder = WebviewWindowBuilder::new(&app, &label, WebviewUrl::App("index.html".into()))
        .title(title)
        .inner_size(width as f64, height as f64)
        .min_inner_size(360.0, 320.0)
        .initialization_script(&script);
    if let Err(error) = builder.build() {
        registry.remove(&label);
        return Err(format!("Не удалось создать окно: {error}"));
    }
    let _ = app.emit(WINDOWS_CHANGED, registry.list());
    Ok(info)
}

#[tauri::command]
pub fn list_view_windows(registry: State<'_, WindowRegistry>) -> Vec<WindowInfo> {
    registry.list()
}

#[tauri::command]
pub fn close_view_window(
    app: AppHandle,
    registry: State<'_, WindowRegistry>,
    label: String,
) -> Result<(), String> {
    if label == MAIN_LABEL || !label.starts_with("view-") {
        return Err("Закрывать можно только дополнительные окна".into());
    }
    if let Some(window) = app.get_webview_window(&label) {
        window.close().map_err(|error| error.to_string())?;
    }
    if registry.remove(&label).is_some() {
        let _ = app.emit(WINDOWS_CHANGED, registry.list());
    }
    Ok(())
}

#[tauri::command]
pub fn close_all_view_windows(
    app: AppHandle,
    registry: State<'_, WindowRegistry>,
) -> Result<(), String> {
    for window in registry.list() {
        if let Some(webview) = app.get_webview_window(&window.id) {
            let _ = webview.close();
        }
        registry.remove(&window.id);
    }
    let _ = app.emit(WINDOWS_CHANGED, registry.list());
    Ok(())
}

#[tauri::command]
pub fn focus_view_window(app: AppHandle, label: String) -> Result<(), String> {
    let window = app
        .get_webview_window(&label)
        .ok_or_else(|| "Окно уже закрыто".to_string())?;
    window.show().map_err(|error| error.to_string())?;
    window.set_focus().map_err(|error| error.to_string())
}

#[tauri::command]
pub fn publish_window_snapshot(
    app: AppHandle,
    registry: State<'_, WindowRegistry>,
    snapshot: Value,
) -> Result<(), String> {
    registry.set_snapshot(snapshot.clone());
    app.emit(SNAPSHOT_UPDATED, snapshot)
        .map_err(|error| error.to_string())
}

#[tauri::command]
pub fn get_window_snapshot(registry: State<'_, WindowRegistry>) -> Option<Value> {
    registry.snapshot()
}

#[tauri::command]
pub fn set_main_dirty(registry: State<'_, WindowRegistry>, dirty: bool) {
    registry.set_dirty(dirty);
}

/// Called after the user resolved the unsaved-changes dialog. Sets the bypass
/// flag and closes the main window; closing without the flag is prevented.
#[tauri::command]
pub fn close_main_window(app: AppHandle, registry: State<'_, WindowRegistry>) {
    registry.allow_close();
    if let Some(window) = app.get_webview_window(MAIN_LABEL) {
        let _ = window.close();
    }
}

#[tauri::command]
pub fn set_main_title(app: AppHandle, title: String) -> Result<(), String> {
    if let Some(window) = app.get_webview_window(MAIN_LABEL) {
        window
            .set_title(&title)
            .map_err(|error| error.to_string())?;
    }
    Ok(())
}

pub fn workspaces_path() -> Result<PathBuf, String> {
    if let Ok(value) = std::env::var("ZPS_DATA_DIR") {
        let directory = PathBuf::from(value);
        std::fs::create_dir_all(&directory).map_err(|error| error.to_string())?;
        return Ok(directory.join("workspaces.json"));
    }
    let data_dir =
        dirs::data_dir().ok_or_else(|| "Не удалось определить каталог данных".to_string())?;
    let directory = data_dir.join("zato-pereveli-studio");
    std::fs::create_dir_all(&directory).map_err(|error| error.to_string())?;
    Ok(directory.join("workspaces.json"))
}

pub fn read_workspaces_from(path: &Path) -> Vec<Value> {
    let Ok(metadata) = std::fs::metadata(path) else {
        return Vec::new();
    };
    if metadata.len() > MAX_WORKSPACE_BYTES {
        return Vec::new();
    }
    let Ok(bytes) = std::fs::read(path) else {
        return Vec::new();
    };
    let Ok(value) = serde_json::from_slice::<Value>(&bytes) else {
        return Vec::new();
    };
    value
        .as_array()
        .map(|items| items.iter().take(20).cloned().collect())
        .unwrap_or_default()
}

pub fn write_workspaces_to(path: &Path, workspaces: &[Value]) -> Result<(), String> {
    let bytes = serde_json::to_vec_pretty(workspaces).map_err(|error| error.to_string())?;
    if bytes.len() as u64 > MAX_WORKSPACE_BYTES {
        return Err("Список рабочих пространств слишком большой".into());
    }
    if let Some(parent) = path.parent() {
        std::fs::create_dir_all(parent).map_err(|error| error.to_string())?;
    }
    let temp = path.with_extension("json.tmp");
    std::fs::write(&temp, bytes).map_err(|error| error.to_string())?;
    std::fs::rename(&temp, path).map_err(|error| error.to_string())?;
    Ok(())
}

#[tauri::command]
pub fn load_workspaces() -> Result<Vec<Value>, String> {
    Ok(read_workspaces_from(&workspaces_path()?))
}

#[tauri::command]
pub fn save_workspaces(workspaces: Vec<Value>) -> Result<(), String> {
    write_workspaces_to(&workspaces_path()?, &workspaces)
}

fn now_millis() -> u64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|value| value.as_millis() as u64)
        .unwrap_or(0)
}

/// Handles close requests for every window. The editor prompts on dirty
/// documents; satellites just unregister themselves.
pub fn handle_window_event(window: &tauri::Window, event: &tauri::WindowEvent) {
    let app = window.app_handle();
    let Some(registry) = app.try_state::<WindowRegistry>() else {
        return;
    };
    let label = window.label().to_string();
    match event {
        tauri::WindowEvent::CloseRequested { api, .. } => {
            if label == MAIN_LABEL && registry.is_dirty() && !registry.close_allowed() {
                api.prevent_close();
                let _ = window.emit(CLOSE_REQUESTED, ());
                return;
            }
            if label == MAIN_LABEL {
                // Satellites cannot outlive the editor: they would keep a stale
                // snapshot and have no way to save or edit it.
                for entry in registry.list() {
                    if let Some(webview) = app.get_webview_window(&entry.id) {
                        let _ = webview.close();
                    }
                    registry.remove(&entry.id);
                }
                let _ = app.emit(WINDOWS_CHANGED, registry.list());
            }
            if label.starts_with("view-") && registry.remove(&label).is_some() {
                let _ = app.emit(WINDOWS_CHANGED, registry.list());
            }
        }
        tauri::WindowEvent::Destroyed if registry.remove(&label).is_some() => {
            let _ = app.emit(WINDOWS_CHANGED, registry.list());
        }
        _ => {}
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn temp_dir(name: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!("zps-windows-{name}-{}", now_millis()));
        std::fs::create_dir_all(&dir).unwrap();
        dir
    }

    #[test]
    fn titles_are_readable_and_shortened() {
        assert_eq!(build_title("Глава 69", "editor", 0), "Глава 69 — Редактор");
        assert_eq!(
            build_title("Глава 69", "original", 0),
            "Глава 69 — Оригинал"
        );
        assert_eq!(
            build_title("Глава 69", "translation", 0),
            "Глава 69 — Перевод"
        );
        assert_eq!(
            build_title("Глава 69", "compare", 0),
            "Глава 69 — Сравнение"
        );
        assert_eq!(build_title("Глава 69", "page", 4), "Глава 69 — Страница 5");
        let long = build_title(&"а".repeat(80), "original", 0);
        assert!(long.chars().count() <= 42 + " — Оригинал".chars().count());
        assert!(long.contains('…'));
        assert_eq!(shorten_title("  ", 10), "Без названия");
    }

    #[test]
    fn registry_allocates_unique_labels_and_tracks_lifecycle() {
        let registry = WindowRegistry::default();
        let first = registry.next_label();
        let second = registry.next_label();
        assert_eq!(first, "view-1");
        assert_eq!(second, "view-2");
        registry.insert(WindowInfo {
            id: first.clone(),
            kind: "original".into(),
            page_index: 0,
            document_title: "Глава".into(),
            title: "Глава — Оригинал".into(),
            width: 800,
            height: 600,
            created_at: 1,
        });
        assert!(registry.contains(&first));
        assert_eq!(registry.list().len(), 1);
        assert_eq!(registry.remove(&first).map(|window| window.id), Some(first));
        assert!(registry.list().is_empty());
    }

    #[test]
    fn snapshot_and_dirty_state_are_shared() {
        let registry = WindowRegistry::default();
        assert!(registry.snapshot().is_none());
        registry.set_snapshot(serde_json::json!({"rev": 3, "items": []}));
        assert_eq!(registry.snapshot().unwrap()["rev"], 3);

        registry.set_dirty(true);
        assert!(registry.is_dirty());
        assert!(!registry.close_allowed());
        registry.set_dirty(false);
        assert!(!registry.is_dirty());

        registry.set_dirty(true);
        registry.allow_close();
        assert!(registry.close_allowed());
    }

    #[test]
    fn workspaces_round_trip_and_reject_corruption() {
        let dir = temp_dir("roundtrip");
        let path = dir.join("workspaces.json");
        let list = vec![serde_json::json!({
            "id": "ws-1",
            "name": "Глава 69",
            "windows": [{"kind": "original"}],
        })];
        write_workspaces_to(&path, &list).unwrap();
        let loaded = read_workspaces_from(&path);
        assert_eq!(loaded.len(), 1);
        assert_eq!(loaded[0]["name"], "Глава 69");

        std::fs::write(&path, b"{broken").unwrap();
        assert!(read_workspaces_from(&path).is_empty());
        std::fs::write(&path, b"{}").unwrap();
        assert!(read_workspaces_from(&path).is_empty());
        assert!(read_workspaces_from(&dir.join("missing.json")).is_empty());
        std::fs::remove_dir_all(&dir).ok();
    }

    #[test]
    fn workspaces_are_capped_and_atomic() {
        let dir = temp_dir("cap");
        let path = dir.join("workspaces.json");
        let list: Vec<Value> = (0..30)
            .map(|index| serde_json::json!({"id": format!("ws-{index}"), "name": "W"}))
            .collect();
        write_workspaces_to(&path, &list).unwrap();
        assert_eq!(read_workspaces_from(&path).len(), 20);
        assert!(!path.with_extension("json.tmp").exists());
        std::fs::remove_dir_all(&dir).ok();
    }
}
