//! Safe ZIP/CBZ chapter import.
//!
//! Archives are untrusted input: names are validated before anything is
//! written, only image entries are extracted, and both declared and actual
//! sizes are bounded so a zip bomb cannot exhaust memory or disk. Extraction
//! happens in a private temporary directory that is removed on success and on
//! every error path.

use crate::stitcher::{self, StitchResult};
use std::collections::HashSet;
use std::fs;
use std::io::{Read, Write};
use std::path::{Component, Path, PathBuf};
use std::time::{SystemTime, UNIX_EPOCH};

const IMAGE_EXTENSIONS: &[&str] = &[
    "png", "jpg", "jpeg", "webp", "bmp", "gif", "tif", "tiff", "avif",
];

/// Compressed archive size accepted from the user.
pub const MAX_ARCHIVE_BYTES: u64 = 512 * 1024 * 1024;
/// Uncompressed size of a single extracted entry.
pub const MAX_ENTRY_BYTES: u64 = 64 * 1024 * 1024;
/// Uncompressed size of all extracted entries together.
pub const MAX_TOTAL_BYTES: u64 = 512 * 1024 * 1024;
/// Total entries in the archive, including directories and skipped files.
pub const MAX_ENTRIES: usize = 4096;
/// Maximum number of page images imported from one archive.
pub const MAX_PAGES: usize = 1000;

#[derive(Debug, Clone)]
pub struct Limits {
    pub archive_bytes: u64,
    pub entry_bytes: u64,
    pub total_bytes: u64,
    pub entries: usize,
    pub pages: usize,
}

impl Default for Limits {
    fn default() -> Self {
        Self {
            archive_bytes: MAX_ARCHIVE_BYTES,
            entry_bytes: MAX_ENTRY_BYTES,
            total_bytes: MAX_TOTAL_BYTES,
            entries: MAX_ENTRIES,
            pages: MAX_PAGES,
        }
    }
}

pub fn is_supported_archive(path: &Path) -> bool {
    path.extension()
        .and_then(|value| value.to_str())
        .map(|extension| {
            extension.eq_ignore_ascii_case("zip") || extension.eq_ignore_ascii_case("cbz")
        })
        .unwrap_or(false)
}

fn is_image_name(path: &Path) -> bool {
    path.extension()
        .and_then(|value| value.to_str())
        .map(|extension| IMAGE_EXTENSIONS.contains(&extension.to_lowercase().as_str()))
        .unwrap_or(false)
}

fn is_system_entry(path: &Path) -> bool {
    let hidden = path
        .file_name()
        .and_then(|value| value.to_str())
        .map(|name| {
            name.starts_with('.')
                || name.starts_with("._")
                || name.eq_ignore_ascii_case("Thumbs.db")
                || name.eq_ignore_ascii_case("desktop.ini")
        })
        .unwrap_or(true);
    hidden
        || path.components().any(|component| match component {
            Component::Normal(name) => {
                name == std::ffi::OsStr::new("__MACOSX") || name.to_string_lossy().starts_with('.')
            }
            _ => false,
        })
}

/// Normalise an archive member name into a relative path that cannot escape
/// the destination directory. Both `/` and `\` are treated as separators.
fn safe_relative_path(raw: &str) -> Result<PathBuf, String> {
    let normalised = raw.replace('\\', "/");
    if normalised.starts_with('/') {
        return Err(format!("абсолютный путь в архиве запрещён: {raw}"));
    }
    if normalised.len() >= 2 && normalised.as_bytes()[1] == b':' {
        return Err(format!("путь с буквой диска запрещён: {raw}"));
    }
    if normalised.contains('\0') {
        return Err("имя записи содержит NUL".to_string());
    }
    let mut relative = PathBuf::new();
    for part in normalised.split('/') {
        if part.is_empty() || part == "." {
            continue;
        }
        if part == ".." {
            return Err(format!("выход за пределы каталога запрещён: {raw}"));
        }
        if part.contains(':') {
            return Err(format!("двоеточие в имени записи запрещено: {raw}"));
        }
        if part.ends_with('.') || part.ends_with(' ') {
            return Err(format!(
                "имя записи оканчивается точкой или пробелом: {raw}"
            ));
        }
        let stem = part.split('.').next().unwrap_or(part).to_ascii_uppercase();
        if matches!(
            stem.as_str(),
            "CON"
                | "PRN"
                | "AUX"
                | "NUL"
                | "COM1"
                | "COM2"
                | "COM3"
                | "COM4"
                | "COM5"
                | "COM6"
                | "COM7"
                | "COM8"
                | "COM9"
                | "LPT1"
                | "LPT2"
                | "LPT3"
                | "LPT4"
                | "LPT5"
                | "LPT6"
                | "LPT7"
                | "LPT8"
                | "LPT9"
        ) {
            return Err(format!("зарезервированное имя Windows в архиве: {raw}"));
        }
        relative.push(part);
    }
    if relative.as_os_str().is_empty() {
        return Err("пустое имя записи в архиве".to_string());
    }
    Ok(relative)
}

fn is_symlink<R: Read>(entry: &zip::read::ZipFile<'_, R>) -> bool {
    entry
        .unix_mode()
        .map(|mode| mode & 0o170000 == 0o120000)
        .unwrap_or(false)
}

/// A private directory that removes itself on drop, including on error paths.
pub struct TempDir {
    path: PathBuf,
}

impl TempDir {
    pub fn new() -> Result<Self, String> {
        let base = std::env::temp_dir();
        let stamp = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map(|value| value.as_nanos())
            .unwrap_or(0);
        for attempt in 0..64u32 {
            let path = base.join(format!(
                "zps-import-{}-{stamp}-{attempt}",
                std::process::id()
            ));
            match fs::create_dir(&path) {
                Ok(()) => {
                    #[cfg(unix)]
                    {
                        use std::os::unix::fs::PermissionsExt;
                        let _ = fs::set_permissions(&path, fs::Permissions::from_mode(0o700));
                    }
                    return Ok(Self { path });
                }
                Err(error) if error.kind() == std::io::ErrorKind::AlreadyExists => continue,
                Err(error) => return Err(format!("Не удалось создать временный каталог: {error}")),
            }
        }
        Err("Не удалось создать уникальный временный каталог".to_string())
    }

    pub fn path(&self) -> &Path {
        &self.path
    }
}

impl Drop for TempDir {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.path);
    }
}

/// Extract supported images from `archive` into the existing `dest` directory.
///
/// The caller owns `dest`; this function never writes outside it.
pub(crate) fn extract_images(
    archive: &Path,
    dest: &Path,
    limits: &Limits,
) -> Result<Vec<PathBuf>, String> {
    let metadata = fs::metadata(archive)
        .map_err(|error| format!("Архив не найден или недоступен: {error}"))?;
    if !metadata.is_file() {
        return Err("Выбранный путь не является файлом архива".to_string());
    }
    if metadata.len() > limits.archive_bytes {
        return Err(format!(
            "Архив слишком большой: {} МБ (лимит {} МБ)",
            metadata.len() / (1024 * 1024),
            limits.archive_bytes / (1024 * 1024)
        ));
    }

    let file = fs::File::open(archive).map_err(|error| format!("Архив не открылся: {error}"))?;
    let mut zip = zip::ZipArchive::new(file)
        .map_err(|error| format!("Архив повреждён или не является ZIP: {error}"))?;

    if zip.is_empty() {
        return Err("Архив пуст".to_string());
    }
    if zip.len() > limits.entries {
        return Err(format!(
            "В архиве слишком много записей: {} (лимит {})",
            zip.len(),
            limits.entries
        ));
    }

    let mut extracted = Vec::new();
    let mut seen = HashSet::new();
    let mut total: u64 = 0;

    for index in 0..zip.len() {
        let entry = zip
            .by_index(index)
            .map_err(|error| format!("Ошибка чтения записи архива: {error}"))?;

        if entry.is_dir() {
            continue;
        }
        let raw_name = entry
            .name()
            .map_err(|error| format!("Ошибка имени в архиве: {error}"))?
            .to_string();
        if is_symlink(&entry) {
            return Err(format!(
                "Символические ссылки в архиве запрещены: {raw_name}"
            ));
        }

        let relative = safe_relative_path(&raw_name)?;
        if is_system_entry(&relative) {
            continue;
        }
        if !is_image_name(&relative) {
            continue;
        }
        if extracted.len() >= limits.pages {
            return Err(format!(
                "В архиве слишком много страниц (лимит {})",
                limits.pages
            ));
        }

        let key = relative.to_string_lossy().to_lowercase();
        if !seen.insert(key) {
            return Err(format!(
                "В архиве повторяется имя файла: {}",
                relative.display()
            ));
        }

        if entry.size() > limits.entry_bytes {
            return Err(format!(
                "Файл {} слишком большой: {} МБ (лимит {} МБ)",
                relative.display(),
                entry.size() / (1024 * 1024),
                limits.entry_bytes / (1024 * 1024)
            ));
        }

        let mut buffer = Vec::with_capacity(entry.size().min(limits.entry_bytes) as usize);
        entry
            .take(limits.entry_bytes + 1)
            .read_to_end(&mut buffer)
            .map_err(|error| format!("Ошибка распаковки {}: {error}", relative.display()))?;
        if buffer.len() as u64 > limits.entry_bytes {
            return Err(format!(
                "Файл {} превышает лимит распаковки",
                relative.display()
            ));
        }
        total = total.saturating_add(buffer.len() as u64);
        if total > limits.total_bytes {
            return Err(format!(
                "Суммарный объём распаковки превышает лимит {} МБ",
                limits.total_bytes / (1024 * 1024)
            ));
        }

        let target = dest.join(&relative);
        if !target.starts_with(dest) {
            return Err(format!(
                "Путь записи выходит за пределы каталога: {}",
                relative.display()
            ));
        }
        if let Some(parent) = target.parent() {
            fs::create_dir_all(parent)
                .map_err(|error| format!("Не удалось создать каталог: {error}"))?;
        }
        let mut output = fs::OpenOptions::new()
            .write(true)
            .create_new(true)
            .open(&target)
            .map_err(|error| format!("Не удалось записать {}: {error}", relative.display()))?;
        output
            .write_all(&buffer)
            .map_err(|error| format!("Не удалось записать {}: {error}", relative.display()))?;
        extracted.push(target);
    }

    if extracted.is_empty() {
        return Err(
            "В архиве нет поддерживаемых изображений (JPG, PNG, WEBP, GIF, BMP, TIFF, AVIF)"
                .to_string(),
        );
    }
    Ok(extracted)
}

/// Import a ZIP/CBZ chapter into a stitched document.
///
/// The temporary extraction directory is removed before this function returns.
pub fn import_archive(archive: &Path) -> Result<StitchResult, String> {
    import_archive_with_limits(archive, &Limits::default())
}

pub(crate) fn import_archive_with_limits(
    archive: &Path,
    limits: &Limits,
) -> Result<StitchResult, String> {
    if !is_supported_archive(archive) {
        return Err("Поддерживаются только архивы .zip и .cbz".to_string());
    }
    let temp = TempDir::new()?;
    extract_images(archive, temp.path(), limits)?;
    let mut result = stitcher::stitch_folder(temp.path(), true)?;

    for page in &mut result.page_infos {
        if let Ok(relative) = Path::new(&page.path).strip_prefix(temp.path()) {
            page.path = format!(
                "{}::{}",
                archive.display(),
                relative.to_string_lossy().replace('\\', "/")
            );
        }
    }
    Ok(result)
}
