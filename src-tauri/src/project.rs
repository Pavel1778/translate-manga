use image::{ImageEncoder, RgbImage};
use serde_json::{json, Value};
use std::fs::File;
use std::io::Write;
use std::path::{Path, PathBuf};

#[derive(Debug, Clone)]
pub struct ProjectSummary {
    pub valid: bool,
    pub reason: Option<String>,
    pub width: Option<u32>,
    pub height: Option<u32>,
    pub saved_at: Option<u64>,
    pub items: usize,
}

#[derive(Debug)]
pub struct LoadedProject {
    pub clean: RgbImage,
    pub original: RgbImage,
    pub items: Vec<Value>,
    pub layers: Value,
    pub meta: Value,
}

pub fn normalize(path: &Path) -> PathBuf {
    // The GTK save dialog may append the filter extension even when the user typed it,
    // so collapse "name.zpproj.zpproj" back to a single suffix.
    let text = path.to_string_lossy();
    let base = text.trim_end_matches(".zpproj");
    PathBuf::from(format!("{base}.zpproj"))
}

fn image_hash(image: &RgbImage) -> u64 {
    use std::hash::{Hash, Hasher};
    let mut hasher = std::collections::hash_map::DefaultHasher::new();
    image.width().hash(&mut hasher);
    image.height().hash(&mut hasher);
    image.as_raw().hash(&mut hasher);
    hasher.finish()
}

fn previous_original_hash(directory: &Path) -> Option<u64> {
    let bytes = read_manifest(&directory.join("project.json")).ok()?;
    let manifest: Value = serde_json::from_slice(&bytes).ok()?;
    manifest
        .get("original_hash")
        .and_then(|value| value.as_u64())
}

fn backup_existing(directory: &Path) -> Result<(), String> {
    if !directory.join("project.json").is_file() {
        return Ok(());
    }
    let name = directory
        .file_name()
        .and_then(|value| value.to_str())
        .unwrap_or("project");
    let parent = directory
        .parent()
        .filter(|value| !value.as_os_str().is_empty())
        .unwrap_or_else(|| Path::new("."));
    let target = parent.join(format!("{name}.backup"));
    if target.is_dir() {
        std::fs::remove_dir_all(&target)
            .map_err(|error| format!("Не удалось обновить резервную копию: {error}"))?;
    }
    std::fs::create_dir_all(&target)
        .map_err(|error| format!("Не удалось создать резервную копию: {error}"))?;
    for file in ["project.json", "clean.png", "original.jpg", "original.png"] {
        let source = directory.join(file);
        if !source.is_file() {
            continue;
        }
        let destination = target.join(file);
        // Hard links keep the previous save without copying a multi-megabyte image.
        if std::fs::hard_link(&source, &destination).is_err() {
            std::fs::copy(&source, &destination)
                .map_err(|error| format!("Не удалось скопировать {file} в резерв: {error}"))?;
        }
    }
    Ok(())
}

pub fn save_project(
    path: &Path,
    clean: &RgbImage,
    original: &RgbImage,
    items: &[Value],
    layers: &Value,
    meta: &Value,
) -> Result<PathBuf, String> {
    save_project_with_limit(
        path,
        clean,
        original,
        items,
        layers,
        meta,
        MAX_PROJECT_PIXELS,
    )
}

fn save_project_with_limit(
    path: &Path,
    clean: &RgbImage,
    original: &RgbImage,
    items: &[Value],
    layers: &Value,
    meta: &Value,
    max_pixels: u64,
) -> Result<PathBuf, String> {
    // Reject before creating directories, backups or temporary files. Both
    // layers must be loadable even when they have different dimensions.
    validate_project_limits(clean.width(), clean.height(), "clean.png", max_pixels)?;
    let original_name = original_file_name(original);
    validate_project_limits(
        original.width(),
        original.height(),
        original_name,
        max_pixels,
    )?;
    let directory = normalize(path);
    std::fs::create_dir_all(&directory)
        .map_err(|error| format!("Не удалось создать папку проекта: {error}"))?;
    backup_existing(&directory)?;

    let clean_path = directory.join("clean.png");
    let clean_temporary = directory.join("clean.tmp.png");
    let original_path = directory.join(original_name);
    let original_png = original_name.ends_with(".png");
    let original_hash = image_hash(original);
    // The original layer is lossy JPEG; re-encoding it on every save degrades
    // it even when no page operation touched it. Keep the existing file when
    // the pixels are identical.
    let reuse_original =
        original_path.is_file() && previous_original_hash(&directory) == Some(original_hash);

    // Encode both layers in parallel. clean.png is lossless with the fast
    // deflate level; original.jpg is only re-encoded when its pixels changed.
    let encode_clean = || -> Result<Vec<u8>, String> {
        let mut bytes: Vec<u8> = Vec::new();
        image::codecs::png::PngEncoder::new_with_quality(
            &mut bytes,
            image::codecs::png::CompressionType::Fast,
            image::codecs::png::FilterType::Sub,
        )
        .write_image(
            clean.as_raw(),
            clean.width(),
            clean.height(),
            image::ExtendedColorType::Rgb8,
        )
        .map_err(|error| format!("Не удалось закодировать clean.png: {error}"))?;
        Ok(bytes)
    };
    let encode_original = || -> Result<Vec<u8>, String> {
        let mut bytes: Vec<u8> = Vec::new();
        if original_png {
            // JPEG caps each side at 65535 px; a long webtoon strip exceeds it.
            image::codecs::png::PngEncoder::new_with_quality(
                &mut bytes,
                image::codecs::png::CompressionType::Fast,
                image::codecs::png::FilterType::Sub,
            )
            .write_image(
                original.as_raw(),
                original.width(),
                original.height(),
                image::ExtendedColorType::Rgb8,
            )
            .map_err(|error| format!("Не удалось сохранить {original_name}: {error}"))?;
        } else {
            image::codecs::jpeg::JpegEncoder::new_with_quality(&mut bytes, 88)
                .encode_image(original)
                .map_err(|error| format!("Не удалось сохранить {original_name}: {error}"))?;
        }
        Ok(bytes)
    };
    let (clean_png, original_jpeg) = if reuse_original {
        (encode_clean()?, None)
    } else {
        let (clean_bytes, original_bytes) = rayon::join(encode_clean, encode_original);
        (clean_bytes?, Some(original_bytes?))
    };

    let mut clean_file = File::create(&clean_temporary)
        .map_err(|error| format!("Не удалось создать clean.png: {error}"))?;
    clean_file
        .write_all(&clean_png)
        .map_err(|error| format!("Не удалось записать clean.png: {error}"))?;
    clean_file
        .sync_all()
        .map_err(|error| format!("Не удалось синхронизировать clean.png: {error}"))?;
    drop(clean_file);

    if let Some(original_bytes) = original_jpeg {
        let temporary_name = if original_png {
            "original.tmp.png"
        } else {
            "original.tmp.jpg"
        };
        let original_temporary = directory.join(temporary_name);
        let mut file = File::create(&original_temporary)
            .map_err(|error| format!("Не удалось создать {original_name}: {error}"))?;
        file.write_all(&original_bytes)
            .map_err(|error| format!("Не удалось записать {original_name}: {error}"))?;
        file.sync_all()
            .map_err(|error| format!("Не удалось синхронизировать {original_name}: {error}"))?;
        drop(file);
        std::fs::rename(&original_temporary, &original_path)
            .map_err(|error| format!("Не удалось заменить {original_name}: {error}"))?;
        // A format switch (short -> tall or back) must not leave a stale layer
        // that `load_project` could pick instead.
        let stale = directory.join(if original_png {
            "original.jpg"
        } else {
            "original.png"
        });
        let _ = std::fs::remove_file(stale);
    }
    // Only replace the old clean layer after every new file has been encoded:
    // a disk-full error while encoding original.jpg must leave the previous
    // project intact.
    std::fs::rename(&clean_temporary, &clean_path)
        .map_err(|error| format!("Не удалось заменить clean.png: {error}"))?;

    let saved_at = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|value| value.as_secs())
        .unwrap_or(0);
    let manifest = json!({
        "format": "zato-pereveli-studio",
        "version": 1,
        "saved_at": saved_at,
        "width": clean.width(),
        "height": clean.height(),
        "items": items,
        "layers": layers,
        "meta": meta,
        "original_hash": original_hash,
    });
    let manifest_bytes = serde_json::to_vec_pretty(&manifest)
        .map_err(|error| format!("Ошибка сериализации проекта: {error}"))?;
    let temporary = directory.join("project.json.tmp");
    let mut manifest_file = File::create(&temporary)
        .map_err(|error| format!("Не удалось создать project.json: {error}"))?;
    manifest_file
        .write_all(&manifest_bytes)
        .map_err(|error| format!("Не удалось записать project.json: {error}"))?;
    manifest_file
        .sync_all()
        .map_err(|error| format!("Не удалось синхронизировать project.json: {error}"))?;
    drop(manifest_file);
    std::fs::rename(&temporary, directory.join("project.json"))
        .map_err(|error| format!("Не удалось заменить project.json: {error}"))?;

    Ok(directory)
}

const MAX_PROJECT_PIXELS: u64 = 600_000_000;
const MAX_MANIFEST_BYTES: u64 = 64 * 1024 * 1024;

fn validate_project_limits(
    width: u32,
    height: u32,
    label: &str,
    max_pixels: u64,
) -> Result<(), String> {
    if u64::from(width) * u64::from(height) > max_pixels {
        return Err(format!(
            "{label} слишком большой: {width}x{height} px (лимит {max_pixels} пикселей)."
        ));
    }
    Ok(())
}

/// JPEG cannot encode a side longer than 65535 px; long webtoon strips are
/// stored as lossless PNG instead.
fn original_file_name(original: &RgbImage) -> &'static str {
    if original.width() > 65_000 || original.height() > 65_000 {
        "original.png"
    } else {
        "original.jpg"
    }
}

fn read_manifest(path: &Path) -> Result<Vec<u8>, String> {
    let metadata = std::fs::metadata(path)
        .map_err(|error| format!("Не удалось открыть project.json: {error}"))?;
    if metadata.len() > MAX_MANIFEST_BYTES {
        return Err(format!(
            "project.json слишком большой: {} МБ (лимит {} МБ)",
            metadata.len() / (1024 * 1024),
            MAX_MANIFEST_BYTES / (1024 * 1024)
        ));
    }
    std::fs::read(path).map_err(|error| format!("Не удалось прочитать project.json: {error}"))
}

fn validate_project_image_header(
    path: &Path,
    label: &str,
    max_pixels: u64,
) -> Result<(u32, u32), String> {
    let reader = image::ImageReader::open(path)
        .map_err(|error| format!("Не удалось открыть {label}: {error}"))?;
    let reader = reader
        .with_guessed_format()
        .map_err(|error| format!("Не удалось определить формат {label}: {error}"))?;
    let (width, height) = reader
        .into_dimensions()
        .map_err(|error| format!("Не удалось прочитать размеры {label}: {error}"))?;
    validate_project_limits(width, height, label, max_pixels)?;
    Ok((width, height))
}

fn load_project_image(path: &Path, label: &str, max_pixels: u64) -> Result<RgbImage, String> {
    validate_project_image_header(path, label, max_pixels)?;
    let mut reader = image::ImageReader::open(path)
        .map_err(|error| format!("Не удалось открыть {label}: {error}"))?
        .with_guessed_format()
        .map_err(|error| format!("Не удалось определить формат {label}: {error}"))?;
    reader.limits(crate::util::decode_limits());
    reader
        .decode()
        .map_err(|error| format!("Не удалось открыть {label}: {error}"))
        .map(|image| image.to_rgb8())
}

pub fn load_project(path: &Path) -> Result<LoadedProject, String> {
    load_project_with_limit(path, MAX_PROJECT_PIXELS)
}

fn load_project_with_limit(path: &Path, max_pixels: u64) -> Result<LoadedProject, String> {
    let directory = if path.is_dir() {
        path.to_path_buf()
    } else {
        return Err("Проект должен быть папкой .zpproj".into());
    };
    let manifest_path = directory.join("project.json");
    if !manifest_path.is_file() {
        return Err(format!(
            "В папке проекта нет project.json: {}",
            directory.display()
        ));
    }
    let manifest_bytes = read_manifest(&manifest_path)?;
    let manifest: Value = serde_json::from_slice(&manifest_bytes)
        .map_err(|error| format!("Повреждён project.json: {error}"))?;
    if manifest
        .get("version")
        .and_then(|value| value.as_u64())
        .unwrap_or(1)
        > 1
    {
        return Err("Проект создан более новой версией программы".into());
    }

    let clean_path = directory.join("clean.png");
    let original_path = ["original.png", "original.jpg"]
        .iter()
        .map(|name| directory.join(name))
        .find(|path| path.is_file());
    let (clean, original) = if let Some(original_path) = original_path {
        let original_label = original_path
            .file_name()
            .map(|name| name.to_string_lossy().to_string())
            .unwrap_or_else(|| "original".into());
        // Two parallel full-strip decodes hold four strips of transient memory
        // at the peak (two decode buffers plus the two results). For large
        // projects decode sequentially to keep the peak at three; ordinary
        // chapters stay parallel because the extra read is noticeable.
        let clean_dims = validate_project_image_header(&clean_path, "clean.png", max_pixels)?;
        let original_dims =
            validate_project_image_header(&original_path, &original_label, max_pixels)?;
        let pixels = (u64::from(clean_dims.0) * u64::from(clean_dims.1))
            .max(u64::from(original_dims.0) * u64::from(original_dims.1));
        if pixels > 40_000_000 {
            let clean = load_project_image(&clean_path, "clean.png", max_pixels)?;
            let original = load_project_image(&original_path, &original_label, max_pixels)?;
            (clean, original)
        } else {
            let (clean, original) = rayon::join(
                || load_project_image(&clean_path, "clean.png", max_pixels),
                || load_project_image(&original_path, &original_label, max_pixels),
            );
            (clean?, original?)
        }
    } else {
        let clean = load_project_image(&clean_path, "clean.png", max_pixels)?;
        let original = clean.clone();
        (clean, original)
    };

    let items = manifest
        .get("items")
        .and_then(|value| value.as_array())
        .cloned()
        .unwrap_or_default();
    let layers = manifest.get("layers").cloned().unwrap_or_else(|| json!({}));
    let meta = manifest.get("meta").cloned().unwrap_or_else(|| json!({}));

    Ok(LoadedProject {
        clean,
        original,
        items,
        layers,
        meta,
    })
}

pub fn autosave_path() -> Result<PathBuf, String> {
    if let Ok(value) = std::env::var("ZPS_DATA_DIR") {
        if !value.trim().is_empty() {
            let directory = PathBuf::from(value);
            std::fs::create_dir_all(&directory)
                .map_err(|error| format!("Не удалось создать каталог автосохранения: {error}"))?;
            return Ok(directory.join("autosave.zpproj"));
        }
    }
    let data_dir = dirs::data_dir()
        .ok_or_else(|| "Не удалось определить каталог данных пользователя".to_string())?;
    let directory = data_dir.join("zato-pereveli-studio");
    std::fs::create_dir_all(&directory)
        .map_err(|error| format!("Не удалось создать каталог автосохранения: {error}"))?;
    Ok(directory.join("autosave.zpproj"))
}

/// Per-document autosave directory (`autosave-<docId>.zpproj`). Each open
/// document keeps its own recovery snapshot so one document's autosave never
/// overwrites another's.
pub fn autosave_path_for(doc_id: &str) -> Result<PathBuf, String> {
    let safe: String = doc_id
        .chars()
        .map(|c| {
            if c.is_ascii_alphanumeric() || c == '-' || c == '_' {
                c
            } else {
                '_'
            }
        })
        .collect();
    let safe = if safe.is_empty() {
        "doc".to_string()
    } else {
        safe
    };
    let base = autosave_path()?;
    let directory = base
        .parent()
        .map(Path::to_path_buf)
        .ok_or_else(|| "Не удалось определить каталог автосохранения".to_string())?;
    Ok(directory.join(format!("autosave-{safe}.zpproj")))
}

pub fn inspect(directory: &Path) -> ProjectSummary {
    let manifest_path = directory.join("project.json");
    if !directory.is_dir() {
        return ProjectSummary {
            valid: false,
            reason: Some("Папка проекта отсутствует".to_string()),
            width: None,
            height: None,
            saved_at: None,
            items: 0,
        };
    }
    if !manifest_path.is_file() {
        return ProjectSummary {
            valid: false,
            reason: Some("Нет project.json".to_string()),
            width: None,
            height: None,
            saved_at: None,
            items: 0,
        };
    }
    let manifest: Value = match read_manifest(&manifest_path)
        .ok()
        .and_then(|bytes| serde_json::from_slice(&bytes).ok())
    {
        Some(value) => value,
        None => {
            return ProjectSummary {
                valid: false,
                reason: Some("project.json повреждён".to_string()),
                width: None,
                height: None,
                saved_at: None,
                items: 0,
            }
        }
    };
    let version = manifest
        .get("version")
        .and_then(|value| value.as_u64())
        .unwrap_or(1);
    if version > 1 {
        return ProjectSummary {
            valid: false,
            reason: Some("Проект создан более новой версией программы".to_string()),
            width: None,
            height: None,
            saved_at: None,
            items: 0,
        };
    }
    let width = manifest
        .get("width")
        .and_then(|value| value.as_u64())
        .map(|v| v as u32);
    let height = manifest
        .get("height")
        .and_then(|value| value.as_u64())
        .map(|v| v as u32);
    let saved_at = manifest.get("saved_at").and_then(|value| value.as_u64());
    let items = manifest
        .get("items")
        .and_then(|value| value.as_array())
        .map(|value| value.len())
        .unwrap_or(0);
    if !directory.join("clean.png").is_file() {
        return ProjectSummary {
            valid: false,
            reason: Some("Нет clean.png".to_string()),
            width,
            height,
            saved_at,
            items,
        };
    }
    ProjectSummary {
        valid: true,
        reason: None,
        width,
        height,
        saved_at,
        items,
    }
}

pub fn backup(directory: &Path) -> Result<Option<PathBuf>, String> {
    if !directory.is_dir() {
        return Ok(None);
    }
    let stamp = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|value| value.as_secs())
        .unwrap_or(0);
    let name = directory
        .file_name()
        .and_then(|value| value.to_str())
        .unwrap_or("project");
    let target = directory
        .parent()
        .unwrap_or_else(|| Path::new("."))
        .join(format!("{name}.recovery-backup-{stamp}"));
    std::fs::create_dir_all(&target)
        .map_err(|error| format!("Не удалось создать резервную копию: {error}"))?;
    for entry in std::fs::read_dir(directory)
        .map_err(|error| format!("Не удалось прочитать проект для копии: {error}"))?
    {
        let entry = entry.map_err(|error| format!("Ошибка чтения проекта: {error}"))?;
        let path = entry.path();
        if path.is_file() {
            let file_name = entry.file_name();
            std::fs::copy(&path, target.join(file_name))
                .map_err(|error| format!("Не удалось скопировать {}: {error}", path.display()))?;
        }
    }
    Ok(Some(target))
}

#[cfg(test)]
mod project_limit_tests {
    use super::*;
    use image::Rgb;

    #[test]
    fn actual_limit_boundaries_use_checked_u64_arithmetic() {
        assert!(validate_project_limits(599_999_999, 1, "image", MAX_PROJECT_PIXELS).is_ok());
        assert!(validate_project_limits(600_000_000, 1, "image", MAX_PROJECT_PIXELS).is_ok());
        assert!(validate_project_limits(600_000_001, 1, "image", MAX_PROJECT_PIXELS).is_err());
        assert!(validate_project_limits(u32::MAX, u32::MAX, "image", MAX_PROJECT_PIXELS).is_err());
    }

    #[test]
    fn png_headers_are_checked_before_raster_decode() {
        // Valid PNG headers with deliberately incomplete image data. They are
        // tiny: do not decode the at-limit fixture or allocate its raster.
        let root = std::env::temp_dir().join(format!("zps-project-header-{}", std::process::id()));
        std::fs::create_dir_all(&root).unwrap();
        let at_limit = root.join("at-limit.png");
        let over_limit = root.join("over-limit.png");
        std::fs::write(
            &at_limit,
            include_bytes!("../tests/fixtures/header-250m.png"),
        )
        .unwrap();
        std::fs::write(
            &over_limit,
            include_bytes!("../tests/fixtures/header-250m-plus-one.png"),
        )
        .unwrap();
        // The fixtures are 250 MP; keep the header test on a 250 MP budget so
        // it stays independent of the (now larger) production limit.
        let limit = 250_000_000;
        assert!(validate_project_image_header(&at_limit, "clean.png", limit).is_ok());
        let error = load_project_image(&over_limit, "clean.png", limit).unwrap_err();
        assert!(error.contains("слишком большой"), "{error}");
        let _ = std::fs::remove_dir_all(root);
    }

    #[test]
    fn save_and_load_share_limit_and_rejection_preserves_previous_save() {
        let root = std::env::temp_dir().join(format!("zps-project-limit-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        let path = root.join("test.zpproj");
        let meta = json!({});
        for width in [11, 12] {
            let image = RgbImage::from_pixel(width, 1, Rgb([150, 150, 150]));
            save_project_with_limit(&path, &image, &image, &[], &meta, &meta, 12).unwrap();
            let loaded = load_project_with_limit(&path, 12).unwrap();
            assert_eq!(loaded.clean.dimensions(), (width, 1));
            assert_eq!(loaded.original.dimensions(), (width, 1));
        }
        let manifest = std::fs::read(path.join("project.json")).unwrap();
        let clean = std::fs::read(path.join("clean.png")).unwrap();
        let original = std::fs::read(path.join("original.jpg")).unwrap();
        let oversized = RgbImage::from_pixel(13, 1, Rgb([0, 0, 0]));
        let small = RgbImage::from_pixel(1, 1, Rgb([0, 0, 0]));
        for (a, b) in [(&oversized, &small), (&small, &oversized)] {
            assert!(save_project_with_limit(&path, a, b, &[], &meta, &meta, 12).is_err());
            assert_eq!(std::fs::read(path.join("project.json")).unwrap(), manifest);
            assert_eq!(std::fs::read(path.join("clean.png")).unwrap(), clean);
            assert_eq!(std::fs::read(path.join("original.jpg")).unwrap(), original);
            assert_eq!(
                load_project_with_limit(&path, 12).unwrap().clean.width(),
                12
            );
        }
        assert!(load_project_with_limit(&path, 11).is_err());
        let _ = std::fs::remove_dir_all(root);
    }

    #[test]
    fn saves_tall_projects_as_png_and_loads_them() {
        let root = std::env::temp_dir().join(format!("zps-project-tall-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        std::fs::create_dir_all(&root).unwrap();
        let path = root.join("tall.zpproj");
        let meta = json!({});
        let short = RgbImage::from_pixel(8, 8, Rgb([1, 2, 3]));
        save_project(&path, &short, &short, &[], &meta, &meta).unwrap();
        assert!(path.join("original.jpg").is_file());

        // JPEG caps a side at 65535 px; a real webtoon strip is taller.
        let tall = RgbImage::from_pixel(8, 70_000, Rgb([4, 5, 6]));
        save_project(&path, &tall, &tall, &[], &meta, &meta).unwrap();
        assert!(
            path.join("original.png").is_file(),
            "tall strip must be PNG"
        );
        assert!(
            !path.join("original.jpg").exists(),
            "stale JPEG would shadow the tall layer"
        );
        let loaded = load_project(&path).unwrap();
        assert_eq!(loaded.original.dimensions(), (8, 70_000));
        assert_eq!(loaded.original.get_pixel(0, 69_999), &Rgb([4, 5, 6]));

        // Switching back to a short strip returns to JPEG and drops the PNG.
        save_project(&path, &short, &short, &[], &meta, &meta).unwrap();
        assert!(path.join("original.jpg").is_file());
        assert!(!path.join("original.png").exists());
        assert_eq!(load_project(&path).unwrap().original.dimensions(), (8, 8));
        let _ = std::fs::remove_dir_all(&root);
    }
}
