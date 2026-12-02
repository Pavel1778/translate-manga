use image::RgbImage;
use serde_json::{json, Value};
use std::fs::File;
use std::path::{Path, PathBuf};

#[derive(Debug)]
pub struct LoadedProject {
    pub clean: RgbImage,
    pub original: RgbImage,
    pub items: Vec<Value>,
    pub layers: Value,
    pub meta: Value,
}

pub fn normalize(path: &Path) -> PathBuf {
    if path.extension().and_then(|value| value.to_str()) == Some("zpproj") {
        path.to_path_buf()
    } else {
        PathBuf::from(format!("{}.zpproj", path.display()))
    }
}

pub fn save_project(
    path: &Path,
    clean: &RgbImage,
    original: &RgbImage,
    items: &[Value],
    layers: &Value,
    meta: &Value,
) -> Result<PathBuf, String> {
    let directory = normalize(path);
    std::fs::create_dir_all(&directory)
        .map_err(|error| format!("Не удалось создать папку проекта: {error}"))?;

    let clean_path = directory.join("clean.png");
    let clean_temporary = directory.join("clean.tmp.png");
    clean
        .save(&clean_temporary)
        .map_err(|error| format!("Не удалось сохранить clean.png: {error}"))?;
    std::fs::rename(&clean_temporary, &clean_path)
        .map_err(|error| format!("Не удалось заменить clean.png: {error}"))?;

    let original_path = directory.join("original.jpg");
    let original_temporary = directory.join("original.tmp.jpg");
    let file = File::create(&original_temporary)
        .map_err(|error| format!("Не удалось создать original.jpg: {error}"))?;
    let mut encoder = image::codecs::jpeg::JpegEncoder::new_with_quality(file, 88);
    encoder
        .encode_image(original)
        .map_err(|error| format!("Не удалось сохранить original.jpg: {error}"))?;
    std::fs::rename(&original_temporary, &original_path)
        .map_err(|error| format!("Не удалось заменить original.jpg: {error}"))?;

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
    });
    let manifest_bytes = serde_json::to_vec_pretty(&manifest)
        .map_err(|error| format!("Ошибка сериализации проекта: {error}"))?;
    let temporary = directory.join("project.json.tmp");
    std::fs::write(&temporary, manifest_bytes)
        .map_err(|error| format!("Не удалось записать project.json: {error}"))?;
    std::fs::rename(&temporary, directory.join("project.json"))
        .map_err(|error| format!("Не удалось заменить project.json: {error}"))?;

    Ok(directory)
}

pub fn load_project(path: &Path) -> Result<LoadedProject, String> {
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
    let manifest_bytes = std::fs::read(&manifest_path)
        .map_err(|error| format!("Не удалось прочитать project.json: {error}"))?;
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

    let clean = image::open(directory.join("clean.png"))
        .map_err(|error| format!("Не удалось открыть clean.png: {error}"))?
        .to_rgb8();
    let original_path = directory.join("original.jpg");
    let original = if original_path.is_file() {
        image::open(&original_path)
            .map_err(|error| format!("Не удалось открыть original.jpg: {error}"))?
            .to_rgb8()
    } else {
        clean.clone()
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
    let data_dir = dirs::data_dir()
        .ok_or_else(|| "Не удалось определить каталог данных пользователя".to_string())?;
    let directory = data_dir.join("zato-pereveli-studio");
    std::fs::create_dir_all(&directory)
        .map_err(|error| format!("Не удалось создать каталог автосохранения: {error}"))?;
    Ok(directory.join("autosave.zpproj"))
}
