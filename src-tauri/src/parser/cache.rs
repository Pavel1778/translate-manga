//! Per-chapter cache of collected image URLs.

use crate::parser::sites::ImageRef;
use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};

#[derive(Debug, Serialize, Deserialize)]
struct CacheEntry {
    chapter: u32,
    images: Vec<ImageRef>,
}

pub fn cache_path(dir: &Path, chapter: u32) -> PathBuf {
    dir.join(format!("chapter_{chapter}.json"))
}

pub fn load(dir: &Path, chapter: u32) -> Option<Vec<ImageRef>> {
    let bytes = std::fs::read(cache_path(dir, chapter)).ok()?;
    let entry: CacheEntry = serde_json::from_slice(&bytes).ok()?;
    if entry.chapter != chapter || entry.images.is_empty() {
        return None;
    }
    Some(entry.images)
}

pub fn store(dir: &Path, chapter: u32, images: &[ImageRef]) -> Result<PathBuf, String> {
    std::fs::create_dir_all(dir)
        .map_err(|error| format!("не удалось создать {}: {error}", dir.display()))?;
    let path = cache_path(dir, chapter);
    let entry = CacheEntry {
        chapter,
        images: images.to_vec(),
    };
    let bytes = serde_json::to_vec_pretty(&entry)
        .map_err(|error| format!("не удалось сериализовать кэш: {error}"))?;
    let mut temp = path.as_os_str().to_os_string();
    temp.push(format!(".part-{}", std::process::id()));
    let temp = PathBuf::from(temp);
    std::fs::write(&temp, bytes)
        .map_err(|error| format!("не удалось записать {}: {error}", temp.display()))?;
    std::fs::rename(&temp, &path).map_err(|error| {
        let _ = std::fs::remove_file(&temp);
        format!("не удалось завершить запись {}: {error}", path.display())
    })?;
    Ok(path)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn image(url: &str) -> ImageRef {
        ImageRef {
            url: url.into(),
            width: 800,
            height: 1200,
        }
    }

    #[test]
    fn roundtrips_and_ignores_corruption() {
        let dir = std::env::temp_dir().join(format!("zps-parser-cache-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let images = vec![image("https://x/1.jpg"), image("https://x/2.jpg")];
        let path = store(&dir, 70, &images).unwrap();
        assert_eq!(path.file_name().unwrap(), "chapter_70.json");
        assert_eq!(load(&dir, 70).unwrap(), images);
        assert!(load(&dir, 71).is_none());

        std::fs::write(cache_path(&dir, 70), b"not json").unwrap();
        assert!(load(&dir, 70).is_none());
        let _ = std::fs::remove_dir_all(&dir);
    }
}
