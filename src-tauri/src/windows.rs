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
const MAX_VIEW_WINDOWS: usize = 12;
const MAX_WORKSPACES: usize = 20;
const MIN_VISIBLE_AREA: i64 = 96 * 96;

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
    #[serde(default)]
    pub x: Option<i32>,
    #[serde(default)]
    pub y: Option<i32>,
    #[serde(default)]
    pub maximized: bool,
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

    /// Atomically accepts a snapshot only when it is newer than the stored one.
    pub fn accept_snapshot(&self, value: Value) -> bool {
        let Ok(mut snapshot) = self.snapshot.lock() else {
            return false;
        };
        if !should_accept_snapshot(snapshot.as_ref(), &value) {
            return false;
        }
        *snapshot = Some(value);
        true
    }

    pub fn snapshot(&self) -> Option<Value> {
        self.snapshot.lock().ok().and_then(|value| value.clone())
    }

    pub fn set_dirty(&self, dirty: bool) {
        self.dirty.store(dirty, Ordering::SeqCst);
    }

    pub fn is_dirty(&self) -> bool {
        self.dirty.load(Ordering::SeqCst)
    }

    pub fn allow_close(&self) {
        self.allow_close.store(true, Ordering::SeqCst);
    }

    pub fn deny_close(&self) {
        self.allow_close.store(false, Ordering::SeqCst);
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

fn snapshot_seq(value: &Value) -> u64 {
    value.get("seq").and_then(Value::as_u64).unwrap_or(0)
}

fn snapshot_updated_at(value: &Value) -> u64 {
    value.get("updatedAt").and_then(Value::as_u64).unwrap_or(0)
}

/// A stale publish must never overwrite a newer snapshot. Sequence is
/// monotonic per editor session; `updatedAt` is only a legacy fallback.
pub fn should_accept_snapshot(current: Option<&Value>, incoming: &Value) -> bool {
    let Some(current) = current else {
        return true;
    };
    let current_seq = snapshot_seq(current);
    let incoming_seq = snapshot_seq(incoming);
    if incoming_seq != current_seq {
        return incoming_seq > current_seq;
    }
    if incoming_seq == 0 {
        return snapshot_updated_at(incoming) > snapshot_updated_at(current);
    }
    false
}

/// True when another satellite window may be opened.
pub fn can_create_view_window(open_windows: usize) -> bool {
    open_windows < MAX_VIEW_WINDOWS
}

/// True when at least a small part of the window is visible on a monitor.
pub fn position_is_visible(
    monitors: &[(i32, i32, u32, u32)],
    x: i32,
    y: i32,
    width: u32,
    height: u32,
) -> bool {
    if monitors.is_empty() {
        return false;
    }
    let left = i64::from(x);
    let top = i64::from(y);
    let right = left + i64::from(width);
    let bottom = top + i64::from(height);
    monitors.iter().any(|(mx, my, mw, mh)| {
        let mleft = i64::from(*mx);
        let mtop = i64::from(*my);
        let mright = mleft + i64::from(*mw);
        let mbottom = mtop + i64::from(*mh);
        let overlap_w = (right.min(mright) - left.max(mleft)).max(0);
        let overlap_h = (bottom.min(mbottom) - top.max(mtop)).max(0);
        overlap_w * overlap_h >= MIN_VISIBLE_AREA
    })
}

fn monitor_rects(app: &AppHandle) -> Vec<(i32, i32, u32, u32)> {
    app.available_monitors()
        .unwrap_or_default()
        .into_iter()
        .map(|monitor| {
            let position = monitor.position();
            let size = monitor.size();
            (position.x, position.y, size.width, size.height)
        })
        .collect()
}

#[tauri::command]
#[allow(clippy::too_many_arguments)]
pub fn create_view_window(
    app: AppHandle,
    registry: State<'_, WindowRegistry>,
    kind: String,
    page_index: usize,
    document_title: String,
    width: Option<u32>,
    height: Option<u32>,
    x: Option<i32>,
    y: Option<i32>,
    maximized: Option<bool>,
) -> Result<WindowInfo, String> {
    let kind = kind.trim().to_string();
    if !VIEW_KINDS.contains(&kind.as_str()) {
        return Err(format!("Неподдерживаемый тип окна: {kind}"));
    }
    if !can_create_view_window(registry.list().len()) {
        return Err(format!(
            "Достигнут лимит дополнительных окон ({MAX_VIEW_WINDOWS})"
        ));
    }
    let label = registry.next_label();
    let title = build_title(&document_title, &kind, page_index);
    let (default_width, default_height) = default_size(&kind);
    let width = width.unwrap_or(default_width).clamp(320, 4000);
    let height = height.unwrap_or(default_height).clamp(320, 4000);
    let position = match (x, y) {
        (Some(x), Some(y)) => {
            let scale = app
                .primary_monitor()
                .ok()
                .flatten()
                .map(|monitor| monitor.scale_factor())
                .unwrap_or(1.0);
            let physical_x = (f64::from(x) * scale).round() as i32;
            let physical_y = (f64::from(y) * scale).round() as i32;
            let physical_w = (f64::from(width) * scale).round() as u32;
            let physical_h = (f64::from(height) * scale).round() as u32;
            if position_is_visible(
                &monitor_rects(&app),
                physical_x,
                physical_y,
                physical_w,
                physical_h,
            ) {
                Some((x, y))
            } else {
                None
            }
        }
        _ => None,
    };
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
        x: position.map(|(x, _)| x),
        y: position.map(|(_, y)| y),
        maximized: maximized.unwrap_or(false),
        created_at: now_millis(),
    };
    registry.insert(info.clone());

    let mut builder = WebviewWindowBuilder::new(&app, &label, WebviewUrl::App("index.html".into()))
        .title(title)
        .inner_size(width as f64, height as f64)
        .min_inner_size(360.0, 320.0)
        .initialization_script(&script);
    if let Some((x, y)) = position {
        builder = builder.position(x as f64, y as f64);
    }
    if info.maximized {
        builder = builder.maximized(true);
    }
    if let Err(error) = builder.build() {
        registry.remove(&label);
        return Err(format!("Не удалось создать окно: {error}"));
    }
    let _ = app.emit(WINDOWS_CHANGED, registry.list());
    Ok(info)
}

#[tauri::command]
pub fn list_view_windows(app: AppHandle, registry: State<'_, WindowRegistry>) -> Vec<WindowInfo> {
    let mut windows = registry.list();
    for info in &mut windows {
        if let Some(window) = app.get_webview_window(&info.id) {
            let scale = window.scale_factor().unwrap_or(1.0);
            if let Ok(position) = window.outer_position() {
                let logical = position.to_logical::<f64>(scale);
                info.x = Some(logical.x.round() as i32);
                info.y = Some(logical.y.round() as i32);
            }
            if let Ok(size) = window.inner_size() {
                let logical = size.to_logical::<f64>(scale);
                info.width = logical.width.round() as u32;
                info.height = logical.height.round() as u32;
            }
            info.maximized = window.is_maximized().unwrap_or(info.maximized);
        }
    }
    windows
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
pub fn focus_main_window(app: AppHandle) -> Result<(), String> {
    let window = app
        .get_webview_window(MAIN_LABEL)
        .ok_or_else(|| "Основное окно недоступно".to_string())?;
    window.show().map_err(|error| error.to_string())?;
    window.set_focus().map_err(|error| error.to_string())
}

#[tauri::command]
pub fn publish_window_snapshot(
    app: AppHandle,
    registry: State<'_, WindowRegistry>,
    snapshot: Value,
) -> Result<(), String> {
    if !registry.accept_snapshot(snapshot.clone()) {
        return Ok(());
    }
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
pub fn close_main_window(
    app: AppHandle,
    registry: State<'_, WindowRegistry>,
) -> Result<(), String> {
    registry.allow_close();
    let Some(window) = app.get_webview_window(MAIN_LABEL) else {
        registry.deny_close();
        return Err("Основное окно недоступно".into());
    };
    if let Err(error) = window.close() {
        registry.deny_close();
        return Err(error.to_string());
    }
    Ok(())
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
    let capped: Vec<&Value> = workspaces.iter().take(MAX_WORKSPACES).collect();
    let bytes = serde_json::to_vec_pretty(&capped).map_err(|error| error.to_string())?;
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
            // The editor always defers to the frontend, even when the dirty flag
            // has not reached Rust yet. Otherwise a fast edit followed by an OS
            // close could bypass the save prompt and lose data.
            if label == MAIN_LABEL && !registry.close_allowed() {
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
            x: Some(10),
            y: Some(20),
            maximized: false,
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
        assert!(registry.accept_snapshot(serde_json::json!({"seq": 2, "rev": 3, "items": []})));
        assert_eq!(registry.snapshot().unwrap()["rev"], 3);
        assert!(!registry.accept_snapshot(serde_json::json!({"seq": 1, "rev": 2})));
        assert_eq!(registry.snapshot().unwrap()["rev"], 3);
        assert!(registry.accept_snapshot(serde_json::json!({"seq": 3, "rev": 4})));
        assert_eq!(registry.snapshot().unwrap()["rev"], 4);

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

    #[test]
    fn stale_snapshots_are_rejected() {
        let first = serde_json::json!({"seq": 1, "updatedAt": 10, "items": []});
        assert!(should_accept_snapshot(None, &first));
        let newer = serde_json::json!({"seq": 3, "updatedAt": 12, "items": []});
        let older = serde_json::json!({"seq": 2, "updatedAt": 11, "items": []});
        assert!(!should_accept_snapshot(Some(&newer), &first));
        assert!(should_accept_snapshot(Some(&first), &newer));
        assert!(!should_accept_snapshot(Some(&newer), &older));
        assert!(!should_accept_snapshot(Some(&newer), &newer));
        let legacy_old = serde_json::json!({"updatedAt": 10});
        let legacy_new = serde_json::json!({"updatedAt": 20});
        assert!(should_accept_snapshot(Some(&legacy_old), &legacy_new));
        assert!(!should_accept_snapshot(Some(&legacy_new), &legacy_old));
    }

    #[test]
    fn window_positions_must_stay_on_a_monitor() {
        let monitors = [(0, 0, 1920, 1080), (1920, 0, 1280, 1024)];
        assert!(position_is_visible(&monitors, 100, 100, 1000, 900));
        assert!(position_is_visible(&monitors, 1900, 100, 1000, 900));
        assert!(position_is_visible(&monitors, 3000, 100, 1000, 900));
        assert!(!position_is_visible(&monitors, -1200, 100, 1000, 900));
        assert!(!position_is_visible(&monitors, 5000, 2000, 800, 600));
        assert!(!position_is_visible(&[], 0, 0, 800, 600));
    }

    #[test]
    fn view_window_limit_is_enforced() {
        assert!(can_create_view_window(0));
        assert!(can_create_view_window(MAX_VIEW_WINDOWS - 1));
        assert!(!can_create_view_window(MAX_VIEW_WINDOWS));
        assert!(!can_create_view_window(MAX_VIEW_WINDOWS + 3));
    }

    #[test]
    fn window_info_accepts_legacy_payloads_without_geometry() {
        let info: WindowInfo = serde_json::from_value(serde_json::json!({
            "id": "view-1",
            "kind": "original",
            "pageIndex": 0,
            "documentTitle": "Глава",
            "title": "Глава — Оригинал",
            "width": 800,
            "height": 600,
            "createdAt": 1
        }))
        .expect("legacy payload");
        assert_eq!(info.x, None);
        assert_eq!(info.y, None);
        assert!(!info.maximized);
    }
}
