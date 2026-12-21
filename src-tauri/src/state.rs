use crate::stitcher::PageInfo;
use crate::util;
use image::codecs::png::{CompressionType, FilterType as PngFilter, PngEncoder};
use image::{ExtendedColorType, ImageEncoder, RgbImage};
use std::path::PathBuf;
use std::sync::atomic::AtomicBool;
use std::sync::{Arc, Mutex};

/// Full-image page operations are rare but expensive. Storing them compressed
/// keeps undo history usable for long webtoon strips.
const MAX_HISTORY_BYTES: usize = 512 * 1024 * 1024;
const MAX_HISTORY_ENTRIES: usize = 60;

/// History snapshots are write-once and are decoded on undo. Measured on the
/// real 800x41240 chapter (per encode / file size):
///
/// | setting        | time   | size   |
/// | -------------- | ------ | ------ |
/// | Fast + Sub     | 286 ms | 34 MB  |
/// | Fast + Up      | 245 ms | 30 MB  |
/// | Fast + none    | 389 ms | 97 MB  |
/// | Level(1) + Sub | 625 ms | 33 MB  |
///
/// `Up` wins on both axes, so it is used for snapshots.
const SNAPSHOT_COMPRESSION: CompressionType = CompressionType::Fast;
const SNAPSHOT_FILTER: PngFilter = PngFilter::Up;

pub enum HistoryEntry {
    Patch {
        x: u32,
        y: u32,
        before: RgbImage,
        after: RgbImage,
    },
    Replace {
        before: Vec<u8>,
        after: Vec<u8>,
        label: String,
    },
    #[allow(dead_code)]
    Pages {
        before: Vec<PageInfo>,
        after: Vec<PageInfo>,
        before_count: usize,
        after_count: usize,
        label: String,
    },
    Snapshot {
        before_pages: Vec<PageInfo>,
        after_pages: Vec<PageInfo>,
        before_count: usize,
        after_count: usize,
        before_clean: Arc<Vec<u8>>,
        after_clean: Arc<Vec<u8>>,
        before_original: Arc<Vec<u8>>,
        after_original: Arc<Vec<u8>>,
        label: String,
    },
}

fn entry_bytes(entry: &HistoryEntry) -> usize {
    match entry {
        HistoryEntry::Patch { before, after, .. } => before.as_raw().len() + after.as_raw().len(),
        HistoryEntry::Replace { before, after, .. } => before.len() + after.len(),
        HistoryEntry::Pages { .. } => 1024,
        HistoryEntry::Snapshot {
            before_clean,
            after_clean,
            before_original,
            after_original,
            ..
        } => before_clean.len() + after_clean.len() + before_original.len() + after_original.len(),
    }
}

pub fn encode_png(image: &RgbImage) -> Result<Vec<u8>, String> {
    let mut bytes: Vec<u8> = Vec::new();
    PngEncoder::new_with_quality(&mut bytes, SNAPSHOT_COMPRESSION, SNAPSHOT_FILTER)
        .write_image(
            image.as_raw(),
            image.width(),
            image.height(),
            ExtendedColorType::Rgb8,
        )
        .map_err(|error| format!("Не удалось сжать снимок изображения: {error}"))?;
    Ok(bytes)
}

pub fn decode_png(bytes: &[u8]) -> Result<RgbImage, String> {
    let mut reader = image::ImageReader::new(std::io::Cursor::new(bytes))
        .with_guessed_format()
        .map_err(|error| format!("Не удалось восстановить снимок изображения: {error}"))?;
    reader.limits(util::decode_limits());
    let decoded = reader
        .decode()
        .map_err(|error| format!("Не удалось восстановить снимок изображения: {error}"))?;
    Ok(decoded.to_rgb8())
}

/// Undo snapshots are raw RGB compressed with zstd, not PNG. Undo latency is
/// bound by decoding, and zstd decompress is several times faster than the PNG
/// inflate+filter path on a full webtoon strip. Layout: `width u32 | height
/// u32 | zstd frame`; the header carries the geometry PNG used to read from
/// the IHDR chunk.
pub fn encode_snapshot(image: &RgbImage) -> Result<Vec<u8>, String> {
    let compressed = zstd::bulk::compress(image.as_raw(), 1)
        .map_err(|error| format!("Не удалось сжать снимок истории: {error}"))?;
    let mut bytes = Vec::with_capacity(8 + compressed.len());
    bytes.extend_from_slice(&image.width().to_le_bytes());
    bytes.extend_from_slice(&image.height().to_le_bytes());
    bytes.extend_from_slice(&compressed);
    Ok(bytes)
}

fn snapshot_dims(bytes: &[u8]) -> Result<(u32, u32), String> {
    if bytes.len() < 8 {
        return Err("Снимок истории повреждён: нет заголовка".into());
    }
    Ok((
        u32::from_le_bytes(bytes[0..4].try_into().unwrap()),
        u32::from_le_bytes(bytes[4..8].try_into().unwrap()),
    ))
}

pub fn decode_snapshot(bytes: &[u8]) -> Result<RgbImage, String> {
    let (width, height) = snapshot_dims(bytes)?;
    util::check_pixel_budget(width, height, "снимок истории")?;
    let expected = width as usize * height as usize * 3;
    let raw = zstd::bulk::decompress(&bytes[8..], expected)
        .map_err(|error| format!("Не удалось восстановить снимок истории: {error}"))?;
    if raw.len() != expected {
        return Err(format!(
            "Снимок истории повреждён: {} байт вместо {expected}",
            raw.len()
        ));
    }
    RgbImage::from_raw(width, height, raw)
        .ok_or_else(|| "Не удалось восстановить снимок истории".to_string())
}

/// Decode a snapshot straight into an existing strip when the geometry matches,
/// so undo reuses the buffer instead of holding the old and the new full strip
/// at the same time. Falls back to a fresh allocation when the size changed
/// (page operations can resize the strip).
fn decode_snapshot_into(bytes: &[u8], target: &mut RgbImage) -> Result<(), String> {
    let (width, height) = snapshot_dims(bytes)?;
    util::check_pixel_budget(width, height, "снимок истории")?;
    if target.dimensions() != (width, height) {
        *target = decode_snapshot(bytes)?;
        return Ok(());
    }
    let buffer: &mut [u8] = &mut *target;
    let written = zstd::bulk::decompress_to_buffer(&bytes[8..], buffer)
        .map_err(|error| format!("Не удалось восстановить снимок истории: {error}"))?;
    if written != buffer.len() {
        return Err(format!(
            "Снимок истории повреждён: {} байт вместо {}",
            written,
            buffer.len()
        ));
    }
    Ok(())
}

type LayerPair = (Arc<Vec<u8>>, Arc<Vec<u8>>);

/// Encode the clean and original layers, sharing one buffer when they hold the
/// same pixels (the common case before any cleaning was done).
fn encode_layer_pair(clean: &RgbImage, original: &RgbImage) -> Result<LayerPair, String> {
    if clean.dimensions() == original.dimensions() && clean.as_raw() == original.as_raw() {
        let shared = Arc::new(encode_snapshot(clean)?);
        return Ok((shared.clone(), shared));
    }
    let (clean_bytes, original_bytes) =
        rayon::join(|| encode_snapshot(clean), || encode_snapshot(original));
    Ok((Arc::new(clean_bytes?), Arc::new(original_bytes?)))
}

/// Restore both layers from their snapshots, reusing the live strips. When the
/// snapshots share one buffer (the untouched-layer case) decode once and copy;
/// otherwise decode each in place.
fn restore_layer_pair(
    clean_snapshot: &Arc<Vec<u8>>,
    original_snapshot: &Arc<Vec<u8>>,
    clean: &mut RgbImage,
    original: &mut RgbImage,
) -> Result<(), String> {
    decode_snapshot_into(clean_snapshot, clean)?;
    if Arc::ptr_eq(clean_snapshot, original_snapshot) {
        *original = clean.clone();
    } else {
        decode_snapshot_into(original_snapshot, original)?;
    }
    Ok(())
}

pub struct Document {
    pub original: RgbImage,
    pub clean: RgbImage,
    pub history: Vec<HistoryEntry>,
    pub index: usize,
    pub title: String,
    pub path: Option<PathBuf>,
    pub pages: usize,
    pub page_infos: Vec<PageInfo>,
}

impl Document {
    pub fn new(
        original: RgbImage,
        title: String,
        path: Option<PathBuf>,
        pages: usize,
        page_infos: Vec<PageInfo>,
    ) -> Self {
        let clean = original.clone();
        Self {
            original,
            clean,
            history: Vec::new(),
            index: 0,
            title,
            path,
            pages,
            page_infos,
        }
    }

    pub fn width(&self) -> u32 {
        self.clean.width()
    }

    pub fn height(&self) -> u32 {
        self.clean.height()
    }

    pub fn rev(&self) -> u64 {
        self.index as u64
    }

    /// Projects saved before page metadata existed get a single page covering
    /// the whole strip so page operations keep working.
    pub fn ensure_pages(&mut self) {
        if self.page_infos.is_empty() {
            self.page_infos = vec![PageInfo {
                index: 0,
                name: "Страница 1".into(),
                path: String::new(),
                width: self.width(),
                height: self.height(),
                y: 0,
                format: "png".into(),
                extension_mismatch: false,
            }];
        }
        self.pages = self.page_infos.len();
    }

    fn trim_history(&mut self) {
        while self.history.len() > MAX_HISTORY_ENTRIES {
            self.history.remove(0);
            self.index = self.index.saturating_sub(1);
        }
        while self.history.len() > 1
            && self.history.iter().map(entry_bytes).sum::<usize>() > MAX_HISTORY_BYTES
        {
            self.history.remove(0);
            self.index = self.index.saturating_sub(1);
        }
        self.index = self.index.min(self.history.len());
    }

    pub fn push(&mut self, entry: HistoryEntry) {
        self.history.truncate(self.index);
        self.history.push(entry);
        self.index += 1;
        self.trim_history();
    }

    pub fn undo(&mut self) -> bool {
        if self.index == 0 {
            return false;
        }
        let index = self.index - 1;
        let ok = {
            let Document {
                history,
                clean,
                original,
                page_infos,
                pages,
                ..
            } = self;
            match &history[index] {
                HistoryEntry::Patch { x, y, before, .. } => {
                    util::blit(clean, before, *x as i32, *y as i32);
                    true
                }
                HistoryEntry::Replace { before, .. } => match decode_snapshot(before) {
                    Ok(image) => {
                        *clean = image;
                        true
                    }
                    Err(error) => {
                        eprintln!("{error}");
                        false
                    }
                },
                HistoryEntry::Pages {
                    before,
                    before_count,
                    ..
                } => {
                    *page_infos = before.clone();
                    *pages = *before_count;
                    true
                }
                HistoryEntry::Snapshot {
                    before_pages,
                    before_count,
                    before_clean,
                    before_original,
                    ..
                } => match restore_layer_pair(before_clean, before_original, clean, original) {
                    Ok(()) => {
                        *page_infos = before_pages.clone();
                        *pages = *before_count;
                        true
                    }
                    Err(error) => {
                        eprintln!("{error}");
                        false
                    }
                },
            }
        };
        if ok {
            self.index = index;
        }
        ok
    }

    pub fn redo(&mut self) -> bool {
        if self.index >= self.history.len() {
            return false;
        }
        let index = self.index;
        let ok = {
            let Document {
                history,
                clean,
                original,
                page_infos,
                pages,
                ..
            } = self;
            match &history[index] {
                HistoryEntry::Patch { x, y, after, .. } => {
                    util::blit(clean, after, *x as i32, *y as i32);
                    true
                }
                HistoryEntry::Replace { after, .. } => match decode_snapshot(after) {
                    Ok(image) => {
                        *clean = image;
                        true
                    }
                    Err(error) => {
                        eprintln!("{error}");
                        false
                    }
                },
                HistoryEntry::Pages {
                    after, after_count, ..
                } => {
                    *page_infos = after.clone();
                    *pages = *after_count;
                    true
                }
                HistoryEntry::Snapshot {
                    after_pages,
                    after_count,
                    after_clean,
                    after_original,
                    ..
                } => match restore_layer_pair(after_clean, after_original, clean, original) {
                    Ok(()) => {
                        *page_infos = after_pages.clone();
                        *pages = *after_count;
                        true
                    }
                    Err(error) => {
                        eprintln!("{error}");
                        false
                    }
                },
            }
        };
        if ok {
            self.index = index + 1;
        }
        ok
    }

    /// Record a local pixel patch. Exposed for benchmarks and tests; the tool
    /// commands go through `apply_patch`.
    pub fn apply_local_patch(&mut self, x: u32, y: u32, before: RgbImage, after: RgbImage) {
        util::blit(&mut self.clean, &after, x as i32, y as i32);
        self.push(HistoryEntry::Patch {
            x,
            y,
            before,
            after,
        });
    }

    pub fn apply_patch(&mut self, patch: crate::cleaner::Patch) {
        util::blit(
            &mut self.clean,
            &patch.after,
            patch.x as i32,
            patch.y as i32,
        );
        self.push(HistoryEntry::Patch {
            x: patch.x,
            y: patch.y,
            before: patch.before,
            after: patch.after,
        });
    }

    /// Replace the clean layer only, keeping page metadata.
    pub fn apply_replace(&mut self, new_image: RgbImage, label: &str) {
        let before = match encode_snapshot(&self.clean) {
            Ok(bytes) => bytes,
            Err(error) => {
                eprintln!("{error}");
                return;
            }
        };
        self.clean = new_image;
        let after = match encode_snapshot(&self.clean) {
            Ok(bytes) => bytes,
            Err(error) => {
                eprintln!("{error}");
                return;
            }
        };
        self.push(HistoryEntry::Replace {
            before,
            after,
            label: label.to_string(),
        });
    }

    /// Apply a page-level operation to both layers and the page table.
    ///
    /// The four snapshot encodes (before/after × clean/original) run in
    /// parallel; `clean` and `original` are frequently byte-identical, in which
    /// case one encode is shared through `Arc` instead of being repeated.
    pub fn apply_page_operation(
        &mut self,
        new_clean: RgbImage,
        new_original: RgbImage,
        new_pages: Vec<PageInfo>,
        label: &str,
    ) {
        let before_pages = self.page_infos.clone();
        let before_count = self.pages;

        // The before and after snapshots are independent. Encoding them one
        // pair after the other leaves half the cores idle while the UI waits;
        // rayon's pool bounds the actual concurrency.
        let before_layers = (&self.clean, &self.original);
        let after_layers = (&new_clean, &new_original);
        // Four concurrent PNG encoders on an extreme strip would add a few
        // hundred MB of transient buffers. Real chapters stay on the parallel
        // path; only strips above ~80 MP are encoded sequentially.
        let pixels = (self.clean.width() as u64 * self.clean.height() as u64)
            .max(new_clean.width() as u64 * new_clean.height() as u64);
        let (before_pair, after_pair) = if pixels <= 80_000_000 {
            rayon::join(
                || encode_layer_pair(before_layers.0, before_layers.1),
                || encode_layer_pair(after_layers.0, after_layers.1),
            )
        } else {
            (
                encode_layer_pair(before_layers.0, before_layers.1),
                encode_layer_pair(after_layers.0, after_layers.1),
            )
        };
        let ((before_clean, before_original), (after_clean, after_original)) =
            match (before_pair, after_pair) {
                (Ok(before), Ok(after)) => (before, after),
                (Err(error), _) | (_, Err(error)) => {
                    eprintln!("{error}");
                    return;
                }
            };

        self.clean = new_clean;
        self.original = new_original;
        self.page_infos = new_pages;
        self.pages = self.page_infos.len();

        self.push(HistoryEntry::Snapshot {
            before_pages,
            after_pages: self.page_infos.clone(),
            before_count,
            after_count: self.pages,
            before_clean,
            after_clean,
            before_original,
            after_original,
            label: label.to_string(),
        });
    }

    /// Page table change without touching pixels.
    #[allow(dead_code)]
    pub fn apply_page_table(&mut self, new_pages: Vec<PageInfo>, label: &str) {
        let before_pages = self.page_infos.clone();
        let before_count = self.pages;
        self.page_infos = new_pages;
        self.pages = self.page_infos.len();
        self.push(HistoryEntry::Pages {
            before: before_pages,
            after: self.page_infos.clone(),
            before_count,
            after_count: self.pages,
            label: label.to_string(),
        });
    }

    /// Rectangle touched by the entry at `index`, when it is a local patch.
    /// The frontend uses it to invalidate only the affected canvas tiles after
    /// an undo/redo instead of refetching the whole chapter.
    pub fn history_rect(&self, index: usize) -> Option<(u32, u32, u32, u32)> {
        match self.history.get(index)? {
            HistoryEntry::Patch { x, y, before, .. } => {
                Some((*x, *y, before.width(), before.height()))
            }
            _ => None,
        }
    }

    pub fn history_labels(&self) -> Vec<(String, bool)> {
        self.history
            .iter()
            .enumerate()
            .map(|(index, entry)| {
                let label = match entry {
                    HistoryEntry::Patch { .. } => "Пиксельная правка".to_string(),
                    HistoryEntry::Replace { label, .. }
                    | HistoryEntry::Pages { label, .. }
                    | HistoryEntry::Snapshot { label, .. } => label.clone(),
                };
                (label, index < self.index)
            })
            .collect()
    }
}

pub struct AppState {
    pub doc: Mutex<Option<Document>>,
    pub startup_path: Mutex<Option<String>>,
    /// All startup paths (multi-file "open with" / acceptance launches).
    pub startup_paths: Mutex<Vec<String>>,
    pub current_project: Mutex<Option<String>>,
    pub ocr_cancel: AtomicBool,
    /// Cancels an in-flight chapter download started from the parser dialog.
    pub parser_cancel: AtomicBool,
    /// Registry of the other open documents (see `crate::documents`).
    pub multi: crate::documents::MultiDocs,
}

impl Default for AppState {
    fn default() -> Self {
        let all: Vec<String> = std::env::args()
            .skip(1)
            .filter(|value| !value.trim().is_empty())
            .collect();
        let first = all.first().cloned();
        Self {
            doc: Mutex::new(None),
            startup_path: Mutex::new(first),
            startup_paths: Mutex::new(all),
            current_project: Mutex::new(None),
            ocr_cancel: AtomicBool::new(false),
            parser_cancel: AtomicBool::new(false),
            multi: crate::documents::MultiDocs::default(),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use image::Rgb;

    fn doc() -> Document {
        let mut image = image::RgbImage::new(10, 20);
        for (_, _, pixel) in image.enumerate_pixels_mut() {
            *pixel = Rgb([30, 40, 50]);
        }
        let pages = vec![
            PageInfo {
                index: 0,
                name: "a.png".into(),
                path: String::new(),
                width: 10,
                height: 10,
                y: 0,
                format: "png".into(),
                extension_mismatch: false,
            },
            PageInfo {
                index: 1,
                name: "b.png".into(),
                path: String::new(),
                width: 10,
                height: 10,
                y: 10,
                format: "png".into(),
                extension_mismatch: false,
            },
        ];
        Document::new(image, "t".into(), None, 2, pages)
    }

    #[test]
    fn page_snapshot_undo_restores_images_and_pages() {
        let mut document = doc();
        let cropped = image::RgbImage::new(10, 10);
        document.apply_page_operation(cropped, image::RgbImage::new(10, 10), Vec::new(), "crop");
        assert_eq!(document.height(), 10);
        assert_eq!(document.pages, 0);
        assert!(document.undo());
        assert_eq!(document.height(), 20);
        assert_eq!(document.pages, 2);
        assert_eq!(document.page_infos.len(), 2);
        assert!(document.redo());
        assert_eq!(document.height(), 10);
    }

    #[test]
    fn page_table_undo_restores_metadata_only() {
        let mut document = doc();
        let mut pages = document.page_infos.clone();
        pages[0].height = 4;
        pages[1].y = 4;
        document.apply_page_table(pages, "split");
        assert_eq!(document.page_infos[0].height, 4);
        assert!(document.undo());
        assert_eq!(document.page_infos[0].height, 10);
    }

    #[test]
    fn page_snapshot_shares_one_buffer_for_identical_layers() {
        let mut document = doc();
        let cropped = image::RgbImage::new(10, 10);
        document.apply_page_operation(cropped, image::RgbImage::new(10, 10), Vec::new(), "crop");
        let entry = document.history.last().expect("snapshot pushed");
        match entry {
            HistoryEntry::Snapshot {
                before_clean,
                before_original,
                after_clean,
                after_original,
                ..
            } => {
                // clean and original were byte-identical before and after, so the
                // buffers are shared instead of encoded twice.
                assert!(Arc::ptr_eq(before_clean, before_original));
                assert!(Arc::ptr_eq(after_clean, after_original));
            }
            _ => panic!("expected a snapshot entry"),
        }
    }

    #[test]
    fn page_snapshot_keeps_distinct_layers_separate() {
        let mut document = doc();
        // Clean has been edited, so it no longer matches the original layer.
        for (_, _, pixel) in document.clean.enumerate_pixels_mut() {
            *pixel = Rgb([250, 250, 250]);
        }
        let original = document.original.clone();
        let pages = document.page_infos.clone();
        document.apply_page_operation(original.clone(), original, pages, "clean");
        match document.history.last().unwrap() {
            HistoryEntry::Snapshot {
                before_clean,
                before_original,
                ..
            } => assert!(!Arc::ptr_eq(before_clean, before_original)),
            _ => panic!("expected a snapshot entry"),
        }
    }

    #[test]
    fn png_roundtrip_preserves_pixels() {
        let image = image::RgbImage::from_pixel(4, 3, Rgb([12, 34, 56]));
        let bytes = encode_png(&image).unwrap();
        let decoded = decode_png(&bytes).unwrap();
        assert_eq!(decoded.dimensions(), (4, 3));
        assert_eq!(decoded.get_pixel(1, 1), &Rgb([12, 34, 56]));
    }

    #[test]
    fn decode_png_accepts_snapshots_above_the_default_image_limit() {
        // 1200x150000 RGB is 540 MB decoded: over the `image` crate's 512 MB
        // default allocation cap, which used to fail undo on long chapters.
        let mut image = image::RgbImage::new(1200, 150_000);
        for (x, y, pixel) in image.enumerate_pixels_mut() {
            *pixel = Rgb([(x % 251) as u8, (y % 253) as u8, 7]);
        }
        let bytes = encode_png(&image).expect("encode");
        let decoded = decode_png(&bytes).expect("decode past the default limit");
        assert_eq!(decoded.dimensions(), (1200, 150_000));
        assert_eq!(
            decoded.get_pixel(1199, 149_999),
            &Rgb([(1199 % 251) as u8, (149_999 % 253) as u8, 7])
        );
    }

    #[test]
    fn ensure_pages_syncs_counter_for_loaded_project() {
        let mut document = Document::new(
            image::RgbImage::new(5, 7),
            "project".into(),
            None,
            0,
            vec![
                PageInfo {
                    index: 0,
                    name: "1".into(),
                    path: String::new(),
                    width: 5,
                    height: 3,
                    y: 0,
                    format: "png".into(),
                    extension_mismatch: false,
                },
                PageInfo {
                    index: 1,
                    name: "2".into(),
                    path: String::new(),
                    width: 5,
                    height: 4,
                    y: 3,
                    format: "png".into(),
                    extension_mismatch: false,
                },
            ],
        );
        document.ensure_pages();
        assert_eq!(document.pages, 2);
    }

    #[test]
    fn ensure_pages_creates_single_page_for_legacy_project() {
        let mut document = Document::new(
            image::RgbImage::new(5, 7),
            "legacy".into(),
            None,
            0,
            Vec::new(),
        );
        document.ensure_pages();
        assert_eq!(document.pages, 1);
        assert_eq!(document.page_infos[0].height, 7);
    }

    #[test]
    fn snapshot_roundtrip_preserves_pixels_and_uses_zstd() {
        let mut image = image::RgbImage::new(32, 24);
        for (x, y, pixel) in image.enumerate_pixels_mut() {
            *pixel = Rgb([(x * 3) as u8, (y * 5) as u8, 77]);
        }
        let bytes = encode_snapshot(&image).unwrap();
        assert_eq!(&bytes[0..4], &32u32.to_le_bytes());
        assert_eq!(&bytes[4..8], &24u32.to_le_bytes());
        // zstd frame magic, not a PNG signature.
        assert_eq!(&bytes[8..12], &[0x28, 0xB5, 0x2F, 0xFD]);
        let decoded = decode_snapshot(&bytes).unwrap();
        assert_eq!(decoded.dimensions(), (32, 24));
        assert_eq!(decoded.get_pixel(31, 23), &Rgb([93, 115, 77]));
    }

    #[test]
    fn decode_snapshot_rejects_corrupt_or_oversized_headers() {
        assert!(decode_snapshot(&[0, 1, 2]).is_err());
        // Header claims 1e6 x 1e6 = 1e12 px, over the 600 MP budget: reject
        // before asking zstd for a terabyte buffer.
        let mut bytes = Vec::new();
        bytes.extend_from_slice(&1_000_000u32.to_le_bytes());
        bytes.extend_from_slice(&1_000_000u32.to_le_bytes());
        assert!(decode_snapshot(&bytes).unwrap_err().contains("бюджет"));
    }

    #[test]
    fn undo_snapshot_restores_pixels_quickly() {
        let image = image::RgbImage::from_pixel(512, 512, Rgb([10, 20, 30]));
        let mut document = Document::new(image.clone(), "undo".into(), None, 1, Vec::new());
        document.ensure_pages();
        let mut changed = image;
        changed.put_pixel(0, 0, Rgb([200, 100, 50]));
        let pages = document.page_infos.clone();
        document.apply_page_operation(changed.clone(), changed, pages, "edit");
        let started = std::time::Instant::now();
        assert!(document.undo());
        let elapsed = started.elapsed();
        assert_eq!(document.clean.get_pixel(0, 0), &Rgb([10, 20, 30]));
        assert!(
            elapsed.as_millis() < 250,
            "undo of a 512x512 snapshot took {elapsed:?}"
        );
    }
}
