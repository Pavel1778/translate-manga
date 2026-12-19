//! Minimal layered PSD writer (RGB/8-bit, raw channel data).
//!
//! Photoshop-compatible PSD files are simple enough to emit without a crate:
//! a fixed header, an empty color-mode/resource section, layer records with
//! raw channel planes, and a flattened composite. This keeps the export free
//! of extra dependencies and preserves one raster layer per text/shape object.

use image::RgbaImage;
use std::borrow::Cow;
use std::fs::OpenOptions;
use std::io::{BufWriter, Write};
use std::path::{Path, PathBuf};

/// Removes the temp file on drop unless the write was committed, so a failed
/// PSD export (ENOSPC, permission denied, cancel) leaves no truncated file.
struct TempGuard {
    tmp: PathBuf,
    final_path: PathBuf,
    done: bool,
}

impl TempGuard {
    fn new(tmp: PathBuf, final_path: PathBuf) -> Self {
        Self {
            tmp,
            final_path,
            done: false,
        }
    }

    fn commit(mut self) -> Result<(), String> {
        std::fs::rename(&self.tmp, &self.final_path).map_err(|error| {
            format!(
                "Не удалось завершить запись {}: {error}",
                self.final_path.display()
            )
        })?;
        self.done = true;
        Ok(())
    }
}

impl Drop for TempGuard {
    fn drop(&mut self) {
        if !self.done {
            let _ = std::fs::remove_file(&self.tmp);
        }
    }
}

fn temp_sibling(path: &Path) -> PathBuf {
    let mut name = path
        .file_name()
        .map(|value| value.to_os_string())
        .unwrap_or_default();
    name.push(format!(".part-{}", std::process::id()));
    path.with_file_name(name)
}

pub struct PsdLayer {
    pub name: String,
    pub image: RgbaImage,
    pub left: i32,
    pub top: i32,
}

impl PsdLayer {
    pub fn new(name: impl Into<String>, image: RgbaImage, left: i32, top: i32) -> Self {
        Self {
            name: name.into(),
            image,
            left,
            top,
        }
    }
}

fn write_u16(buffer: &mut Vec<u8>, value: u16) {
    buffer.extend_from_slice(&value.to_be_bytes());
}

fn write_i16(buffer: &mut Vec<u8>, value: i16) {
    buffer.extend_from_slice(&value.to_be_bytes());
}

fn write_u32(buffer: &mut Vec<u8>, value: u32) {
    buffer.extend_from_slice(&value.to_be_bytes());
}

fn write_i32(buffer: &mut Vec<u8>, value: i32) {
    buffer.extend_from_slice(&value.to_be_bytes());
}

fn pascal_name(name: &str, fallback: &str) -> Vec<u8> {
    let cleaned: String = name
        .chars()
        .filter(|character| character.is_ascii_graphic() || *character == ' ')
        .take(200)
        .collect();
    let chosen = if cleaned.trim().is_empty() {
        fallback.to_string()
    } else {
        cleaned.trim().to_string()
    };
    let bytes = chosen.as_bytes();
    let mut out = Vec::with_capacity(bytes.len() + 4);
    out.push(bytes.len() as u8);
    out.extend_from_slice(bytes);
    while out.len() % 4 != 0 {
        out.push(0);
    }
    out
}

struct ClippedLayer<'a> {
    name: String,
    image: Cow<'a, RgbaImage>,
    left: i32,
    top: i32,
}

/// Clip one layer to the PSD canvas. Fully visible layers are borrowed instead
/// of copied; only a partially visible layer allocates a cropped image.
fn clip_layer(layer: &PsdLayer, width: u32, height: u32) -> Option<ClippedLayer<'_>> {
    let source_width = layer.image.width() as i32;
    let source_height = layer.image.height() as i32;
    if source_width <= 0 || source_height <= 0 {
        return None;
    }
    let x0 = layer.left.max(0);
    let y0 = layer.top.max(0);
    let x1 = (layer.left + source_width).min(width as i32);
    let y1 = (layer.top + source_height).min(height as i32);
    if x1 <= x0 || y1 <= y0 {
        return None;
    }
    if x0 == layer.left && y0 == layer.top && x1 - x0 == source_width && y1 - y0 == source_height {
        return Some(ClippedLayer {
            name: layer.name.clone(),
            image: Cow::Borrowed(&layer.image),
            left: x0,
            top: y0,
        });
    }
    let crop_x = (x0 - layer.left) as u32;
    let crop_y = (y0 - layer.top) as u32;
    let image = image::imageops::crop_imm(
        &layer.image,
        crop_x,
        crop_y,
        (x1 - x0) as u32,
        (y1 - y0) as u32,
    )
    .to_image();
    Some(ClippedLayer {
        name: layer.name.clone(),
        image: Cow::Owned(image),
        left: x0,
        top: y0,
    })
}

/// Writes a layered PSD. Layers are stored bottom-to-top; `composite` is the
/// flattened preview Photoshop shows when layers are collapsed.
pub fn write_psd(
    path: &Path,
    width: u32,
    height: u32,
    layers: &[PsdLayer],
    composite: &RgbaImage,
) -> Result<(), String> {
    if width == 0 || height == 0 {
        return Err("Нельзя записать PSD нулевого размера".into());
    }
    if composite.width() != width || composite.height() != height {
        return Err("Составное изображение не совпадает с размером PSD".into());
    }
    if layers.len() > i16::MAX as usize {
        return Err("Слишком много слоёв для PSD".into());
    }

    let clipped: Vec<ClippedLayer> = layers
        .iter()
        .filter_map(|layer| clip_layer(layer, width, height))
        .collect();

    let mut records = Vec::new();
    write_i16(&mut records, clipped.len() as i16);
    for (index, layer) in clipped.iter().enumerate() {
        let layer_width = layer.image.width() as i32;
        let layer_height = layer.image.height() as i32;
        let top = layer.top;
        let left = layer.left;
        write_i32(&mut records, top);
        write_i32(&mut records, left);
        write_i32(&mut records, top + layer_height);
        write_i32(&mut records, left + layer_width);
        write_u16(&mut records, 4);
        let plane = 2 + (layer_width as u32) * (layer_height as u32);
        for channel in [0i16, 1, 2, -1] {
            write_i16(&mut records, channel);
            write_u32(&mut records, plane);
        }
        records.extend_from_slice(b"8BIM");
        records.extend_from_slice(b"norm");
        records.push(255); // opacity
        records.push(0); // clipping
        records.push(0); // flags: visible
        records.push(0); // filler

        let fallback = format!("Layer {}", index + 1);
        let name = pascal_name(&layer.name, &fallback);
        let extra_length = 4 + 4 + name.len() as u32;
        write_u32(&mut records, extra_length);
        write_u32(&mut records, 0); // layer mask data
        write_u32(&mut records, 0); // blending ranges
        records.extend_from_slice(&name);
    }

    for layer in &clipped {
        let raw = layer.image.as_raw();
        for channel in 0..4 {
            write_u16(&mut records, 0); // raw compression
                                        // Planar channel without a bounds-checked get_pixel per pixel.
            records.extend(raw.iter().skip(channel).step_by(4).copied());
        }
    }

    while records.len() % 2 != 0 {
        records.push(0);
    }

    if path.exists() {
        return Err(format!(
            "Файл уже существует: {}. Выберите пустую папку или удалите старые файлы экспорта.",
            path.display()
        ));
    }
    let tmp = temp_sibling(path);
    let guard = TempGuard::new(tmp.clone(), path.to_path_buf());
    let file = OpenOptions::new()
        .write(true)
        .create_new(true)
        .open(&tmp)
        .map_err(|error| {
            if error.kind() == std::io::ErrorKind::AlreadyExists {
                format!(
                    "Файл уже существует: {}. Выберите пустую папку или удалите старые файлы экспорта.",
                    path.display()
                )
            } else {
                format!("Не удалось создать {}: {error}", path.display())
            }
        })?;
    let mut out = BufWriter::new(file);

    // Header: 8BPS, version 1, 4 channels (RGBA), 8 bits, RGB mode.
    out.write_all(b"8BPS").map_err(|e| e.to_string())?;
    out.write_all(&1u16.to_be_bytes())
        .map_err(|e| e.to_string())?;
    out.write_all(&[0u8; 6]).map_err(|e| e.to_string())?;
    out.write_all(&4u16.to_be_bytes())
        .map_err(|e| e.to_string())?;
    out.write_all(&height.to_be_bytes())
        .map_err(|e| e.to_string())?;
    out.write_all(&width.to_be_bytes())
        .map_err(|e| e.to_string())?;
    out.write_all(&8u16.to_be_bytes())
        .map_err(|e| e.to_string())?;
    out.write_all(&3u16.to_be_bytes())
        .map_err(|e| e.to_string())?;

    // Color mode data and image resources are empty.
    out.write_all(&0u32.to_be_bytes())
        .map_err(|e| e.to_string())?;
    out.write_all(&0u32.to_be_bytes())
        .map_err(|e| e.to_string())?;

    // Layer and mask information section.
    let section_length = 4 + records.len() as u32 + 4;
    out.write_all(&section_length.to_be_bytes())
        .map_err(|e| e.to_string())?;
    out.write_all(&(records.len() as u32).to_be_bytes())
        .map_err(|e| e.to_string())?;
    out.write_all(&records).map_err(|e| e.to_string())?;
    out.write_all(&0u32.to_be_bytes())
        .map_err(|e| e.to_string())?; // global mask

    // Composite image data: raw planar RGBA.
    out.write_all(&0u16.to_be_bytes())
        .map_err(|e| e.to_string())?;
    let composite_raw = composite.as_raw();
    let mut plane = Vec::with_capacity(width as usize * height as usize);
    for channel in 0..4 {
        out.write_all(&0u16.to_be_bytes())
            .map_err(|e| e.to_string())?;
        plane.clear();
        plane.extend(composite_raw.iter().skip(channel).step_by(4).copied());
        out.write_all(&plane).map_err(|e| e.to_string())?;
    }
    out.flush().map_err(|e| e.to_string())?;
    drop(out);
    guard.commit()?;
    Ok(())
}

pub fn rgba_from_rgb(image: &image::RgbImage) -> RgbaImage {
    crate::util::rgba_region(image, 0, 0, image.width(), image.height())
}

#[cfg(test)]
mod tests {
    use super::*;
    use image::Rgba;

    fn temp_path(name: &str) -> std::path::PathBuf {
        std::env::temp_dir().join(format!("zps-psd-{}-{}.psd", name, std::process::id()))
    }

    fn layer(color: [u8; 4], width: u32, height: u32) -> RgbaImage {
        RgbaImage::from_pixel(width, height, Rgba(color))
    }

    fn padded_name_len(name: &str) -> usize {
        let mut len = 1 + name.len();
        while !len.is_multiple_of(4) {
            len += 1;
        }
        len
    }

    fn second_record_offset(first_name: &str) -> usize {
        // 44 bytes of fixed sections + count, then the full first record.
        44 + 16 + 2 + 4 * 6 + 8 + 4 + 4 + 4 + 4 + padded_name_len(first_name)
    }

    fn read_i32(bytes: &[u8], offset: usize) -> i32 {
        i32::from_be_bytes([
            bytes[offset],
            bytes[offset + 1],
            bytes[offset + 2],
            bytes[offset + 3],
        ])
    }

    #[test]
    fn writes_valid_header_and_layer_count() {
        let path = temp_path("header");
        let composite = layer([10, 20, 30, 255], 8, 6);
        write_psd(
            &path,
            8,
            6,
            &[
                PsdLayer::new("Background", composite.clone(), 0, 0),
                PsdLayer::new("Text 1", layer([255, 0, 0, 128], 4, 2), 2, 3),
            ],
            &composite,
        )
        .expect("psd written");
        let bytes = std::fs::read(&path).expect("read psd");
        assert_eq!(&bytes[0..4], b"8BPS");
        assert_eq!(u16::from_be_bytes([bytes[4], bytes[5]]), 1);
        assert_eq!(u16::from_be_bytes([bytes[12], bytes[13]]), 4);
        assert_eq!(
            u32::from_be_bytes([bytes[14], bytes[15], bytes[16], bytes[17]]),
            6
        );
        assert_eq!(
            u32::from_be_bytes([bytes[18], bytes[19], bytes[20], bytes[21]]),
            8
        );
        assert_eq!(u16::from_be_bytes([bytes[22], bytes[23]]), 8);
        assert_eq!(u16::from_be_bytes([bytes[24], bytes[25]]), 3);
        // Layer count is the first i16 of the layer info section.
        assert_eq!(i16::from_be_bytes([bytes[42], bytes[43]]), 2);
        // Second layer rect: top=3, left=2, bottom=5, right=6.
        let second_rect = second_record_offset("Background");
        assert_eq!(read_i32(&bytes, second_rect), 3);
        assert_eq!(read_i32(&bytes, second_rect + 4), 2);
        assert_eq!(read_i32(&bytes, second_rect + 8), 5);
        assert_eq!(read_i32(&bytes, second_rect + 12), 6);
        let _ = std::fs::remove_file(path);
    }

    #[test]
    fn clips_layers_to_canvas() {
        let path = temp_path("clip");
        let composite = layer([0, 0, 0, 255], 10, 10);
        write_psd(
            &path,
            10,
            10,
            &[
                PsdLayer::new("Background", composite.clone(), 0, 0),
                PsdLayer::new("Offset", layer([1, 2, 3, 255], 10, 10), -5, -5),
            ],
            &composite,
        )
        .expect("psd written");
        let bytes = std::fs::read(&path).expect("read psd");
        let second_rect = second_record_offset("Background");
        let rect = [
            read_i32(&bytes, second_rect),
            read_i32(&bytes, second_rect + 4),
            read_i32(&bytes, second_rect + 8),
            read_i32(&bytes, second_rect + 12),
        ];
        assert_eq!(rect, [0, 0, 5, 5]);
        let _ = std::fs::remove_file(path);
    }

    #[test]
    #[ignore]
    fn writes_sample_for_external_validation() {
        let path = std::path::PathBuf::from("/tmp/zps-psd-sample.psd");
        let mut composite = RgbaImage::from_pixel(64, 48, Rgba([30, 40, 60, 255]));
        for y in 8..24 {
            for x in 8..40 {
                composite.put_pixel(x, y, Rgba([240, 200, 40, 255]));
            }
        }
        let mut text = RgbaImage::new(30, 12);
        for y in 0..12 {
            for x in 0..30 {
                text.put_pixel(x, y, Rgba([255, 255, 255, 220]));
            }
        }
        write_psd(
            &path,
            64,
            48,
            &[
                PsdLayer::new("Background", composite.clone(), 0, 0),
                PsdLayer::new("Text 1", text, 12, 10),
            ],
            &composite,
        )
        .expect("sample psd");
    }

    #[test]
    fn rejects_mismatched_composite() {
        let path = temp_path("mismatch");
        let composite = layer([0, 0, 0, 255], 4, 4);
        let result = write_psd(&path, 8, 8, &[], &composite);
        assert!(result.is_err());
    }

    #[test]
    fn borrowed_layers_reflect_later_mutations() {
        let first_path = temp_path("borrow-first");
        let second_path = temp_path("borrow-second");
        let mut layer = PsdLayer::new("Layer", layer([255, 0, 0, 255], 4, 4), 0, 0);
        let composite = layer.image.clone();
        write_psd(&first_path, 4, 4, std::slice::from_ref(&layer), &composite).expect("first psd");
        layer.image = self::layer([0, 0, 255, 255], 4, 4);
        let composite = layer.image.clone();
        write_psd(&second_path, 4, 4, std::slice::from_ref(&layer), &composite)
            .expect("second psd");
        let first = std::fs::read(&first_path).unwrap();
        let second = std::fs::read(&second_path).unwrap();
        assert_ne!(first, second, "PSD must not cache borrowed layer pixels");
        let _ = std::fs::remove_file(first_path);
        let _ = std::fs::remove_file(second_path);
    }
}
