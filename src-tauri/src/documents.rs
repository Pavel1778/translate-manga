//! Multi-document registry.
//!
//! The editor keeps exactly one document "live" in [`crate::state::AppState::doc`]
//! at a time; every existing command operates on that live document. This module
//! stores the *other* open documents (each with its own raster layers and its own
//! undo/redo history inside [`Document`]) and swaps them with the live slot on
//! activation.
//!
//! Keeping the live document in `AppState::doc` means the ~40 document commands
//! and 80 lock sites stay untouched. The trade-off is that only one document is
//! raster-live at a time; switching stashes the live document and restores the
//! target. `Document` already carries an independent history, page table and
//! title/path, so inactive documents keep their own state while stashed.

use crate::state::{AppState, Document};
use std::collections::HashMap;
use std::sync::Mutex;

/// Stable identifier of an open document. Never derived from a path alone:
/// the same path may be opened, edited, closed and reopened as a new document.
pub type DocId = String;

#[derive(Clone, Debug)]
pub struct DocMeta {
    pub id: DocId,
    pub title: String,
    pub project_path: Option<String>,
    pub source_path: Option<String>,
    pub kind: String,
}

#[derive(Default)]
struct MultiState {
    active: Option<DocId>,
    /// Inactive documents (the active one lives in `AppState::doc`).
    inactive: HashMap<DocId, Document>,
    /// Documents whose raster was evicted (clean, saved ones) and is reloaded
    /// from the project on activation.
    evicted: std::collections::HashSet<DocId>,
    meta: HashMap<DocId, DocMeta>,
    order: Vec<DocId>,
    counter: u64,
}

/// How many inactive documents may stay raster-resident at once. Only clean,
/// save-backed documents are evicted, so unsaved work is never dropped.
const MAX_RESIDENT_INACTIVE: usize = 6;

/// Evict the oldest clean, saved inactive documents until the resident count is
/// within budget. Never evicts a document that is not clean or has no project.
fn evict_locked(guard: &mut MultiState) {
    while guard.inactive.len() > MAX_RESIDENT_INACTIVE {
        let candidate = guard.order.iter().find_map(|id| {
            let meta = guard.meta.get(id)?;
            let project_path = meta.project_path.as_ref()?;
            if !std::path::Path::new(project_path).is_dir() {
                return None;
            }
            if crate::recovery::doc_clean_flag(id) != Some(true) {
                return None;
            }
            if guard.inactive.contains_key(id) && !guard.evicted.contains(id) {
                Some(id.clone())
            } else {
                None
            }
        });
        match candidate {
            Some(id) => {
                guard.inactive.remove(&id);
                guard.evicted.insert(id);
            }
            None => break,
        }
    }
}

#[derive(Default)]
pub struct MultiDocs {
    inner: Mutex<MultiState>,
}

fn lock(docs: &MultiDocs) -> Result<std::sync::MutexGuard<'_, MultiState>, String> {
    docs.inner
        .lock()
        .map_err(|_| "Реестр документов повреждён".to_string())
}

fn doc_lock(state: &AppState) -> Result<std::sync::MutexGuard<'_, Option<Document>>, String> {
    state
        .doc
        .lock()
        .map_err(|_| "Документ повреждён".to_string())
}

fn next_id(counter: &mut u64) -> DocId {
    *counter += 1;
    let millis = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|value| value.as_millis())
        .unwrap_or(0);
    format!("doc-{}-{}", millis, *counter)
}

fn normalize_path(value: &str) -> String {
    value.replace('\\', "/").trim_end_matches('/').to_string()
}

/// Register whatever document currently sits in `AppState::doc` as a new open
/// document and make it active. Used right after a legacy open command filled
/// the live slot.
pub fn register_active(
    state: &AppState,
    title: String,
    kind: String,
    project_path: Option<String>,
    source_path: Option<String>,
) -> Result<DocId, String> {
    let mut guard = lock(&state.multi)?;
    let id = next_id(&mut guard.counter);
    guard.meta.insert(
        id.clone(),
        DocMeta {
            id: id.clone(),
            title,
            project_path,
            source_path,
            kind,
        },
    );
    guard.order.push(id.clone());
    guard.active = Some(id.clone());
    Ok(id)
}

/// Move the live document into the inactive store (if there is a live one).
/// Leaves `active` untouched until a following register/activate sets it.
pub fn stash_active(state: &AppState) -> Result<(), String> {
    let mut guard = lock(&state.multi)?;
    let Some(active) = guard.active.clone() else {
        // Legacy single-document boot: there is a live doc but no id yet.
        return Ok(());
    };
    let mut live = doc_lock(state)?;
    if let Some(document) = live.take() {
        guard.inactive.insert(active, document);
    }
    drop(live);
    evict_locked(&mut guard);
    Ok(())
}

/// Make `id` the active (live) document.
pub fn activate(state: &AppState, id: &str) -> Result<(), String> {
    let mut guard = lock(&state.multi)?;
    if guard.active.as_deref() == Some(id) {
        // Already active. Only a no-op when the live slot is actually filled.
        if doc_lock(state)?.is_some() {
            return Ok(());
        }
    }
    if !guard.meta.contains_key(id) {
        return Err("Документ не найден".to_string());
    }
    // If the raster was evicted (clean, saved document), reload it from the
    // project on disk. Vector/OCR/translation state is restored by the frontend
    // from its per-document snapshot.
    if !guard.inactive.contains_key(id) && guard.evicted.contains(id) {
        let path = guard
            .meta
            .get(id)
            .and_then(|meta| meta.project_path.clone())
            .ok_or_else(|| "Не удалось восстановить документ: нет пути проекта".to_string())?;
        let loaded = crate::project::load_project(std::path::Path::new(&path))?;
        let title = guard
            .meta
            .get(id)
            .map(|meta| meta.title.clone())
            .unwrap_or_default();
        let page_infos: Vec<crate::stitcher::PageInfo> = loaded
            .meta
            .get("page_infos")
            .and_then(|value| serde_json::from_value(value.clone()).ok())
            .unwrap_or_default();
        let mut document = Document::new(
            loaded.original,
            title,
            Some(std::path::PathBuf::from(&path)),
            0,
            page_infos,
        );
        document.clean = loaded.clean;
        document.ensure_pages();
        guard.inactive.insert(id.to_string(), document);
        guard.evicted.remove(id);
    }
    // Stash current live document.
    if let Some(current) = guard.active.clone() {
        let mut live = doc_lock(state)?;
        if let Some(document) = live.take() {
            guard.inactive.insert(current, document);
        }
    }
    // Pull target document out of the inactive store into the live slot.
    let document = guard
        .inactive
        .remove(id)
        .ok_or_else(|| "Документ уже закрыт".to_string())?;
    *doc_lock(state)? = Some(document);
    guard.active = Some(id.to_string());
    // Keep the number of raster-resident inactive documents bounded. The target
    // is now live, so it cannot be evicted here; only clean, save-backed
    // inactive documents are evicted.
    evict_locked(&mut guard);
    let project_path = guard.meta.get(id).and_then(|m| m.project_path.clone());
    drop(guard);
    if let Ok(mut current) = state.current_project.lock() {
        *current = project_path;
    }
    Ok(())
}

/// Close a document. Closing the active one activates the next remaining
/// document (or clears the live slot when none remain). Closing a background
/// document never changes which document is active.
pub fn close(state: &AppState, id: &str) -> Result<(), String> {
    let mut guard = lock(&state.multi)?;
    if !guard.meta.contains_key(id) {
        return Err("Документ не найден".to_string());
    }
    let was_active = guard.active.as_deref() == Some(id);
    if was_active {
        *doc_lock(state)? = None;
        guard.active = None;
        guard.inactive.remove(id);
    } else {
        guard.inactive.remove(id);
    }
    guard.meta.remove(id);
    guard.evicted.remove(id);
    guard.order.retain(|entry| entry != id);
    let next = if was_active {
        guard.order.last().cloned()
    } else {
        None
    };
    drop(guard);
    match (was_active, next) {
        (true, Some(next)) => activate(state, &next)?,
        (true, None) => {
            if let Ok(mut current) = state.current_project.lock() {
                *current = None;
            }
        }
        (false, _) => {}
    }
    Ok(())
}

/// Identifier of the active document, if any.
pub fn active_id(state: &AppState) -> Option<DocId> {
    lock(&state.multi)
        .ok()
        .and_then(|guard| guard.active.clone())
}

#[derive(Clone, Debug, Default, serde::Serialize)]
#[serde(rename_all = "camelCase")]
pub struct RegistryStats {
    pub open: usize,
    pub live: usize,
    pub resident_inactive: usize,
    pub evicted: usize,
    pub max_resident_inactive: usize,
}

/// Instrumentation for memory profiling: how many documents are open, how many
/// rasters are resident vs evicted.
pub fn stats(state: &AppState) -> RegistryStats {
    let Ok(guard) = lock(&state.multi) else {
        return RegistryStats::default();
    };
    RegistryStats {
        open: guard.meta.len(),
        live: guard.active.as_ref().map(|_| 1).unwrap_or(0),
        resident_inactive: guard.inactive.len(),
        evicted: guard.evicted.len(),
        max_resident_inactive: MAX_RESIDENT_INACTIVE,
    }
}

/// Whether a document id is currently open (active or stashed).
pub fn exists(state: &AppState, id: &str) -> bool {
    lock(&state.multi)
        .map(|guard| guard.meta.contains_key(id))
        .unwrap_or(false)
}

/// Register the live document under an explicit id (used by recovery so a
/// restored document keeps its stable `docId` from the saved session).
pub fn insert_active_with_id(
    state: &AppState,
    id: &str,
    title: String,
    kind: String,
    project_path: Option<String>,
    source_path: Option<String>,
) -> Result<(), String> {
    let mut guard = lock(&state.multi)?;
    guard.meta.insert(
        id.to_string(),
        DocMeta {
            id: id.to_string(),
            title,
            project_path,
            source_path,
            kind,
        },
    );
    if !guard.order.iter().any(|entry| entry == id) {
        guard.order.push(id.to_string());
    }
    guard.active = Some(id.to_string());
    Ok(())
}

/// Serialize a stashed (inactive) document to a project directory. Used by the
/// per-document autosave so an unsaved background document can be recovered.
pub fn save_inactive_to(
    state: &AppState,
    doc_id: &str,
    path: &std::path::Path,
    mut meta: serde_json::Value,
    items: &[serde_json::Value],
    layers: &serde_json::Value,
) -> Result<(), String> {
    let guard = lock(&state.multi)?;
    let doc = guard
        .inactive
        .get(doc_id)
        .ok_or_else(|| "Документ неактивен или закрыт".to_string())?;
    if let Some(object) = meta.as_object_mut() {
        object.insert(
            "page_infos".into(),
            serde_json::to_value(&doc.page_infos).unwrap_or(serde_json::Value::Null),
        );
    }
    crate::project::save_project(path, &doc.clean, &doc.original, items, layers, &meta).map(|_| ())
}

/// Update the stored project path (after "Save As") for the active document.
pub fn set_active_project_path(state: &AppState, path: Option<String>) {
    let Ok(mut guard) = lock(&state.multi) else {
        return;
    };
    let Some(active) = guard.active.clone() else {
        return;
    };
    if let Some(meta) = guard.meta.get_mut(&active) {
        meta.project_path = path;
    }
}

/// Update the title of the active document (e.g. after Save As renames it).
pub fn set_active_title(state: &AppState, title: String) {
    let Ok(mut guard) = lock(&state.multi) else {
        return;
    };
    let Some(active) = guard.active.clone() else {
        return;
    };
    if let Some(meta) = guard.meta.get_mut(&active) {
        meta.title = title;
    }
}

/// Find an already-open document by project or source path. Used to switch to
/// an existing tab instead of loading the same file twice.
pub fn find_by_path(state: &AppState, path: &str) -> Option<String> {
    let guard = lock(&state.multi).ok()?;
    let needle = normalize_path(path);
    guard
        .order
        .iter()
        .find(|id| {
            guard.meta.get(*id).is_some_and(|meta| {
                meta.project_path.as_deref().map(normalize_path).as_deref() == Some(needle.as_str())
                    || meta.source_path.as_deref().map(normalize_path).as_deref()
                        == Some(needle.as_str())
            })
        })
        .cloned()
}

#[derive(Clone, Debug)]
pub struct DocSummary {
    pub id: DocId,
    pub title: String,
    pub active: bool,
    pub project_path: Option<String>,
    pub source_path: Option<String>,
}

/// All open documents in open order.
pub fn list(state: &AppState) -> Vec<DocSummary> {
    let Ok(guard) = lock(&state.multi) else {
        return Vec::new();
    };
    guard
        .order
        .iter()
        .filter_map(|id| {
            let meta = guard.meta.get(id)?;
            Some(DocSummary {
                id: id.clone(),
                title: meta.title.clone(),
                active: guard.active.as_deref() == Some(id.as_str()),
                project_path: meta.project_path.clone(),
                source_path: meta.source_path.clone(),
            })
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use image::RgbImage;

    fn doc(title: &str) -> Document {
        let image = RgbImage::from_pixel(4, 4, image::Rgb([10, 20, 30]));
        Document::new(image, title.to_string(), None, 1, Vec::new())
    }

    fn new_state_with(docs: &[(&str, &str)]) -> AppState {
        let state = AppState::default();
        for (id, title) in docs {
            // Keep each previously registered document: stash it before a new
            // document takes the live slot.
            if active_id(&state).is_some() {
                stash_active(&state).unwrap();
            }
            *state.doc.lock().unwrap() = Some(doc(title));
            register_active(
                &state,
                title.to_string(),
                "chapter".into(),
                Some(format!("/{id}")),
                None,
            )
            .unwrap();
        }
        // Leave every document inactive so `activate` exercises the swap path.
        stash_active(&state).unwrap();
        state
    }

    #[test]
    fn register_and_list_keeps_stable_ids() {
        let state = AppState::default();
        *state.doc.lock().unwrap() = Some(doc("A"));
        let a = register_active(
            &state,
            "A".into(),
            "project".into(),
            Some("/a".into()),
            None,
        )
        .unwrap();
        let a2 = find_by_path(&state, "/a").unwrap();
        assert_eq!(a, a2);
        let ids: Vec<_> = list(&state).into_iter().map(|d| d.id).collect();
        assert!(ids.contains(&a));
    }

    #[test]
    fn two_documents_have_independent_raster_state() {
        let state = new_state_with(&[("a", "A"), ("b", "B")]);
        let ids = list(&state);
        assert_eq!(ids.len(), 2);
        let a = ids.iter().find(|d| d.title == "A").unwrap().id.clone();
        let b = ids.iter().find(|d| d.title == "B").unwrap().id.clone();

        activate(&state, &a).unwrap();
        state.doc.lock().unwrap().as_mut().unwrap().clean =
            RgbImage::from_pixel(4, 4, image::Rgb([1, 1, 1]));
        let a_history_len = {
            // Mutate A's history to prove histories are independent.
            let mut live = state.doc.lock().unwrap();
            let d = live.as_mut().unwrap();
            d.push(crate::state::HistoryEntry::Replace {
                before: Vec::new(),
                after: Vec::new(),
                label: "a-edit".into(),
            });
            d.history.len()
        };

        activate(&state, &b).unwrap();
        {
            let live = state.doc.lock().unwrap();
            let d = live.as_ref().unwrap();
            assert_eq!(d.title, "B");
            assert_eq!(d.history.len(), 0, "B must not see A's history");
            assert_eq!(d.clean.get_pixel(0, 0).0, [10, 20, 30]);
        }

        activate(&state, &a).unwrap();
        {
            let live = state.doc.lock().unwrap();
            let d = live.as_ref().unwrap();
            assert_eq!(d.title, "A");
            assert_eq!(d.history.len(), a_history_len);
            assert_eq!(d.clean.get_pixel(0, 0).0, [1, 1, 1]);
        }
    }

    #[test]
    fn closing_active_document_activates_another() {
        let state = new_state_with(&[("a", "A"), ("b", "B")]);
        let ids = list(&state);
        let a = ids.iter().find(|d| d.title == "A").unwrap().id.clone();
        let b = ids.iter().find(|d| d.title == "B").unwrap().id.clone();
        activate(&state, &b).unwrap();
        close(&state, &b).unwrap();
        let remaining = list(&state);
        assert_eq!(remaining.len(), 1);
        assert_eq!(remaining[0].id, a);
        assert!(remaining[0].active);
        assert_eq!(state.doc.lock().unwrap().as_ref().unwrap().title, "A");
    }

    #[test]
    fn closing_last_document_clears_live_slot() {
        let state = new_state_with(&[("a", "A")]);
        let a = list(&state)[0].id.clone();
        activate(&state, &a).unwrap();
        close(&state, &a).unwrap();
        assert!(list(&state).is_empty());
        assert!(state.doc.lock().unwrap().is_none());
    }

    #[test]
    fn missing_document_errors() {
        let state = AppState::default();
        assert!(activate(&state, "nope").is_err());
        assert!(close(&state, "nope").is_err());
    }

    #[test]
    fn never_evicts_documents_without_a_saved_clean_state() {
        // Many open documents, but no session says they are clean, so the
        // memory policy must keep them all resident (never drop unsaved work).
        let state = new_state_with(&[
            ("a", "A"),
            ("b", "B"),
            ("c", "C"),
            ("d", "D"),
            ("e", "E"),
            ("f", "F"),
            ("g", "G"),
            ("h", "H"),
        ]);
        let stats = stats(&state);
        assert_eq!(stats.open, 8);
        assert_eq!(stats.evicted, 0, "unknown/clean state must not be evicted");
        assert_eq!(stats.resident_inactive, 8);
    }
}
