use crate::project::{self, LoadedProject};
use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};

#[derive(Serialize, Deserialize, Default, Clone, Debug)]
#[serde(rename_all = "camelCase")]
struct Session {
    project_path: Option<String>,
    updated_at: u64,
    clean: bool,
}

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

fn write_session(session: &Session) -> Result<(), String> {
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

fn read_session() -> Option<Session> {
    let path = session_path().ok()?;
    let bytes = std::fs::read(path).ok()?;
    serde_json::from_slice(&bytes).ok()
}

pub fn mark_dirty(project_path: Option<&Path>) {
    let session = Session {
        project_path: project_path.map(|path| path.display().to_string()),
        updated_at: now(),
        clean: false,
    };
    let _ = write_session(&session);
}

fn remove_autosave() {
    let Ok(autosave) = project::autosave_path() else {
        return;
    };
    if autosave.is_dir() {
        let _ = std::fs::remove_dir_all(&autosave);
    }
    let backup_name = autosave
        .file_name()
        .and_then(|value| value.to_str())
        .map(|value| format!("{value}.backup"));
    if let Some(name) = backup_name {
        let backup = autosave.with_file_name(name);
        if backup.is_dir() {
            let _ = std::fs::remove_dir_all(&backup);
        }
    }
}

pub fn mark_saved(project_path: &Path) -> Result<(), String> {
    let session = Session {
        project_path: Some(project_path.display().to_string()),
        updated_at: now(),
        clean: true,
    };
    write_session(&session)?;
    remove_autosave();
    Ok(())
}

pub fn mark_clean_exit() {
    let session = Session {
        project_path: read_session().and_then(|value| value.project_path),
        updated_at: now(),
        clean: true,
    };
    let _ = write_session(&session);
    remove_autosave();
}

pub fn recovery_info() -> RecoveryInfo {
    let autosave = match project::autosave_path() {
        Ok(path) => path,
        Err(error) => {
            return RecoveryInfo {
                pending: false,
                autosave_path: None,
                project_path: None,
                saved_at: None,
                valid: false,
                reason: Some(error),
                width: None,
                height: None,
                items: 0,
            }
        }
    };
    let session = read_session();
    let exists = autosave.is_dir();
    let clean = session.as_ref().map(|value| value.clean).unwrap_or(true);
    let summary = project::inspect(&autosave);
    let pending = exists && !clean;
    RecoveryInfo {
        pending,
        autosave_path: if exists {
            Some(autosave.display().to_string())
        } else {
            None
        },
        project_path: session.and_then(|value| value.project_path),
        saved_at: summary.saved_at,
        valid: summary.valid,
        reason: summary.reason,
        width: summary.width,
        height: summary.height,
        items: summary.items,
    }
}

pub fn recover() -> Result<LoadedProject, String> {
    let info = recovery_info();
    if !info.pending {
        return Err("Нет незавершённой сессии для восстановления".to_string());
    }
    if !info.valid {
        return Err(info
            .reason
            .unwrap_or_else(|| "Автосохранение повреждено".to_string()));
    }
    let autosave = project::autosave_path()?;
    if let Some(project_path) = info.project_path.as_ref() {
        let path = PathBuf::from(project_path);
        if path.is_dir() {
            project::backup(&path)?;
        }
    }
    project::load_project(&autosave)
}

pub fn discard() -> Result<(), String> {
    let autosave = project::autosave_path()?;
    if autosave.is_dir() {
        std::fs::remove_dir_all(&autosave)
            .map_err(|error| format!("Не удалось удалить автосохранение: {error}"))?;
    }
    remove_autosave();
    if let Ok(path) = session_path() {
        let _ = std::fs::remove_file(path);
    }
    Ok(())
}
