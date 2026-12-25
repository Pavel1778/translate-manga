use crate::project::{self, LoadedProject};
use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};

fn default_true() -> bool {
    true
}

/// One open document as remembered in the multi-document session.
#[derive(Serialize, Deserialize, Clone, Debug)]
#[serde(rename_all = "camelCase")]
pub struct SessionDoc {
    pub doc_id: String,
    #[serde(default)]
    pub title: String,
    #[serde(default)]
    pub kind: String,
    #[serde(default)]
    pub project_path: Option<String>,
    #[serde(default)]
    pub source_path: Option<String>,
    #[serde(default)]
    pub active: bool,
    #[serde(default)]
    pub order: usize,
    #[serde(default = "default_true")]
    pub clean: bool,
    #[serde(default)]
    pub updated_at: u64,
    /// Opaque per-document workspace (page/zoom/scroll/split/compare), owned by
    /// the frontend and restored with the document.
    #[serde(default)]
    pub workspace: Option<serde_json::Value>,
}

#[derive(Serialize, Deserialize, Default, Clone, Debug)]
#[serde(rename_all = "camelCase")]
struct MultiSession {
    #[serde(default)]
    version: u32,
    #[serde(default)]
    docs: Vec<SessionDoc>,
    // Legacy single-document fields, kept so old session.json still parses and
    // so a single-document reader keeps working.
    #[serde(default)]
    project_path: Option<String>,
    #[serde(default)]
    updated_at: u64,
    #[serde(default)]
    clean: bool,
}

/// Legacy single-document recovery summary shown by the old modal.
#[derive(Serialize, Clone, Debug)]
#[serde(rename_all = "camelCase")]
pub struct RecoveryInfo {
    pub pending: bool,
    pub autosave_path: Option<String>,
    pub project_path: Option<String>,
    pub saved_at: Option<u64>,
    pub valid: bool,
    pub reason: Option<String>,
    pub width: Option<u32>,
    pub height: Option<u32>,
    pub items: usize,
}

/// One recoverable per-document autosave.
#[derive(Serialize, Clone, Debug)]
#[serde(rename_all = "camelCase")]
pub struct DocRecovery {
    pub doc_id: String,
    pub title: String,
    pub kind: String,
    pub project_path: Option<String>,
    pub source_path: Option<String>,
    pub active: bool,
    pub order: usize,
    pub legacy: bool,
    pub valid: bool,
    pub reason: Option<String>,
    pub saved_at: Option<u64>,
    pub width: Option<u32>,
    pub height: Option<u32>,
    pub items: usize,
    /// Per-document workspace to restore with this document.
    pub workspace: Option<serde_json::Value>,
}

fn directory() -> Result<PathBuf, String> {
    if let Ok(value) = std::env::var("ZPS_DATA_DIR") {
        if !value.trim().is_empty() {
            let path = PathBuf::from(value);
            std::fs::create_dir_all(&path)
                .map_err(|error| format!("Не удалось создать каталог данных: {error}"))?;
            return Ok(path);
        }
    }
    let data_dir = dirs::data_dir()
        .ok_or_else(|| "Не удалось определить каталог данных пользователя".to_string())?;
    let path = data_dir.join("zato-pereveli-studio");
    std::fs::create_dir_all(&path)
        .map_err(|error| format!("Не удалось создать каталог данных: {error}"))?;
    Ok(path)
}

fn session_path() -> Result<PathBuf, String> {
    Ok(directory()?.join("session.json"))
}

fn now() -> u64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|value| value.as_secs())
        .unwrap_or(0)
}

fn read_multi() -> MultiSession {
    let Ok(path) = session_path() else {
        return MultiSession::default();
    };
    let Ok(bytes) = std::fs::read(path) else {
        return MultiSession::default();
    };
    serde_json::from_slice(&bytes).unwrap_or_default()
}

fn write_multi(session: &MultiSession) -> Result<(), String> {
    let path = session_path()?;
    let bytes = serde_json::to_vec_pretty(session)
        .map_err(|error| format!("Не удалось сериализовать сессию: {error}"))?;
    let temporary = path.with_extension("json.tmp");
    std::fs::write(&temporary, bytes)
        .map_err(|error| format!("Не удалось записать сессию: {error}"))?;
    std::fs::rename(&temporary, &path)
        .map_err(|error| format!("Не удалось заменить сессию: {error}"))?;
    Ok(())
}

fn remove_dir_if_present(path: &Path) {
    if path.is_dir() {
        let _ = std::fs::remove_dir_all(path);
    }
    let backup_name = path
        .file_name()
        .and_then(|value| value.to_str())
        .map(|value| format!("{value}.backup"));
    if let Some(name) = backup_name {
        let backup = path.with_file_name(name);
        if backup.is_dir() {
            let _ = std::fs::remove_dir_all(&backup);
        }
    }
}

/// Mark the active (single) document dirty. Keeps the multi-document list.
pub fn mark_dirty(project_path: Option<&Path>) {
    let mut session = read_multi();
    session.project_path = project_path.map(|path| path.display().to_string());
    session.updated_at = now();
    session.clean = false;
    let _ = write_multi(&session);
}

/// Record that a document's autosave was written: its session entry is dirty.
pub fn mark_doc_dirty(doc_id: &str, title: &str, kind: &str, project_path: Option<&str>) {
    let mut session = read_multi();
    session.version = 2;
    session.updated_at = now();
    session.clean = false;
    if let Some(entry) = session.docs.iter_mut().find(|doc| doc.doc_id == doc_id) {
        entry.clean = false;
        entry.updated_at = now();
        if project_path.is_some() {
            entry.project_path = project_path.map(str::to_string);
        }
    } else {
        let order = session.docs.len();
        session.docs.push(SessionDoc {
            doc_id: doc_id.to_string(),
            title: title.to_string(),
            kind: kind.to_string(),
            project_path: project_path.map(str::to_string),
            source_path: None,
            active: false,
            order,
            clean: false,
            updated_at: now(),
            workspace: None,
        });
    }
    let _ = write_multi(&session);
}

/// Persist the full multi-document session (called by the frontend whenever the
/// tab set / dirty flags / order change).
pub fn save_session(mut docs: Vec<SessionDoc>) -> Result<(), String> {
    let mut session = read_multi();
    session.version = 2;
    session.updated_at = now();
    // Preserve source/project paths the frontend may not track (e.g. chapter
    // folder), so recovery and duplicate detection keep working.
    for doc in docs.iter_mut() {
        if let Some(prev) = session.docs.iter().find(|entry| entry.doc_id == doc.doc_id) {
            if doc.project_path.is_none() {
                doc.project_path = prev.project_path.clone();
            }
            if doc.source_path.is_none() {
                doc.source_path = prev.source_path.clone();
            }
            if doc.workspace.is_none() {
                doc.workspace = prev.workspace.clone();
            }
        }
    }
    session.clean = docs.iter().all(|doc| doc.clean);
    session.project_path = docs
        .iter()
        .find(|doc| doc.active)
        .and_then(|doc| doc.project_path.clone())
        .or(session.project_path);
    session.docs = docs;
    write_multi(&session)
}

pub fn load_session_docs() -> Vec<SessionDoc> {
    read_multi().docs
}

/// Dirty flag of an open document according to the saved session, or `None` if
/// the document is unknown. Used by the memory policy to only evict documents
/// whose content is already on disk (clean).
pub fn doc_clean_flag(doc_id: &str) -> Option<bool> {
    read_multi()
        .docs
        .iter()
        .find(|doc| doc.doc_id == doc_id)
        .map(|doc| doc.clean)
}

/// A saved document was written to its main file: it is clean.
pub fn mark_saved(project_path: &Path) -> Result<(), String> {
    let mut session = read_multi();
    session.version = 2;
    session.project_path = Some(project_path.display().to_string());
    session.updated_at = now();
    session.clean = true;
    // The active document just saved; mark matching entries clean.
    let saved = project_path.display().to_string();
    for doc in session.docs.iter_mut() {
        if doc.project_path.as_deref() == Some(saved.as_str()) {
            doc.clean = true;
            doc.updated_at = now();
        }
    }
    write_multi(&session)?;
    remove_dir_if_present(&project::autosave_path()?);
    Ok(())
}

pub fn mark_clean_exit() {
    let mut session = read_multi();
    session.updated_at = now();
    // Do not delete dirty per-document autosaves on a clean exit: keeping them
    // lets an unsaved document be recovered. Only the legacy single autosave is
    // removed once everything is clean.
    session.clean = session.docs.iter().all(|doc| doc.clean);
    let _ = write_multi(&session);
    if session.clean {
        if let Ok(path) = project::autosave_path() {
            remove_dir_if_present(&path);
        }
    }
}

/// Recoverable per-document autosaves (dirty docs with a valid autosave), plus
/// a legacy single autosave if an older build left one behind.
pub fn recovery_list() -> Vec<DocRecovery> {
    let mut out = Vec::new();
    let session = read_multi();
    for doc in session.docs.iter().filter(|doc| !doc.clean) {
        let Ok(path) = project::autosave_path_for(&doc.doc_id) else {
            continue;
        };
        if !path.is_dir() {
            continue;
        }
        let summary = project::inspect(&path);
        out.push(DocRecovery {
            doc_id: doc.doc_id.clone(),
            title: doc.title.clone(),
            kind: doc.kind.clone(),
            project_path: doc.project_path.clone(),
            source_path: doc.source_path.clone(),
            active: doc.active,
            order: doc.order,
            legacy: false,
            valid: summary.valid,
            reason: summary.reason,
            saved_at: summary.saved_at,
            width: summary.width,
            height: summary.height,
            items: summary.items,
            workspace: doc.workspace.clone(),
        });
    }
    // Legacy single-document autosave (pre-Multi-Document builds).
    if let Ok(path) = project::autosave_path() {
        if path.is_dir() && !session.clean {
            let summary = project::inspect(&path);
            out.push(DocRecovery {
                doc_id: "legacy".to_string(),
                title: "Восстановленная сессия".to_string(),
                kind: "project".to_string(),
                project_path: session.project_path.clone(),
                source_path: None,
                active: true,
                order: 0,
                legacy: true,
                valid: summary.valid,
                reason: summary.reason,
                saved_at: summary.saved_at,
                width: summary.width,
                height: summary.height,
                items: summary.items,
                workspace: None,
            });
        }
    }
    out
}

fn autosave_dir_for(doc_id: &str) -> Result<PathBuf, String> {
    if doc_id == "legacy" {
        project::autosave_path()
    } else {
        project::autosave_path_for(doc_id)
    }
}

pub fn recover_doc(doc_id: &str) -> Result<LoadedProject, String> {
    let autosave = autosave_dir_for(doc_id)?;
    if !autosave.is_dir() {
        return Err("Нет автосохранения для этого документа".to_string());
    }
    let summary = project::inspect(&autosave);
    if !summary.valid {
        return Err(summary
            .reason
            .unwrap_or_else(|| "Автосохранение повреждено".to_string()));
    }
    let session = read_multi();
    let project_path = session
        .docs
        .iter()
        .find(|doc| doc.doc_id == doc_id)
        .and_then(|doc| doc.project_path.clone())
        .or_else(|| session.project_path.clone());
    if let Some(path) = project_path.as_ref() {
        let path = PathBuf::from(path);
        if path.is_dir() {
            project::backup(&path)?;
        }
    }
    project::load_project(&autosave)
}

pub fn discard_doc(doc_id: &str) -> Result<(), String> {
    let path = autosave_dir_for(doc_id)?;
    if path.is_dir() {
        std::fs::remove_dir_all(&path)
            .map_err(|error| format!("Не удалось удалить автосохранение: {error}"))?;
    }
    remove_dir_if_present(&path);
    let mut session = read_multi();
    if let Some(doc) = session.docs.iter_mut().find(|doc| doc.doc_id == doc_id) {
        doc.clean = true;
        doc.updated_at = now();
    }
    let _ = write_multi(&session);
    Ok(())
}

// ---- Legacy single-document API (kept for backward compatibility) ----

pub fn recovery_info() -> RecoveryInfo {
    let mut out = RecoveryInfo {
        pending: false,
        autosave_path: None,
        project_path: None,
        saved_at: None,
        valid: true,
        reason: None,
        width: None,
        height: None,
        items: 0,
    };
    let list = recovery_list();
    if let Some(first) = list.first() {
        out.pending = true;
        out.project_path = first.project_path.clone();
        out.saved_at = first.saved_at;
        out.valid = first.valid;
        out.reason = first.reason.clone();
        out.width = first.width;
        out.height = first.height;
        out.items = first.items;
        out.autosave_path = autosave_dir_for(&first.doc_id)
            .ok()
            .map(|path| path.display().to_string());
    }
    out
}

pub fn recover() -> Result<LoadedProject, String> {
    let list = recovery_list();
    let first = list
        .first()
        .ok_or_else(|| "Нет незавершённой сессии для восстановления".to_string())?;
    recover_doc(&first.doc_id)
}

pub fn discard() -> Result<(), String> {
    for entry in recovery_list() {
        let _ = discard_doc(&entry.doc_id);
    }
    if let Ok(path) = project::autosave_path() {
        remove_dir_if_present(&path);
    }
    if let Ok(path) = session_path() {
        let _ = std::fs::remove_file(path);
    }
    Ok(())
}
