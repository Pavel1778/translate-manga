use image::{Rgb, RgbImage, Rgba, RgbaImage};
use serde_json::Value;
use std::cmp::Ordering;

pub fn parse_color(value: &str, default_alpha: u8) -> [u8; 4] {
    let text = value.trim().trim_start_matches('#');
    match text.len() {
        3 => {
            let r = u8::from_str_radix(&text[0..1].repeat(2), 16).unwrap_or(0);
            let g = u8::from_str_radix(&text[1..2].repeat(2), 16).unwrap_or(0);
            let b = u8::from_str_radix(&text[2..3].repeat(2), 16).unwrap_or(0);
            [r, g, b, default_alpha]
        }
        6 => {
            let r = u8::from_str_radix(&text[0..2], 16).unwrap_or(0);
            let g = u8::from_str_radix(&text[2..4], 16).unwrap_or(0);
            let b = u8::from_str_radix(&text[4..6], 16).unwrap_or(0);
            [r, g, b, default_alpha]
        }
        8 => {
            let a = u8::from_str_radix(&text[0..2], 16).unwrap_or(default_alpha);
            let r = u8::from_str_radix(&text[2..4], 16).unwrap_or(0);
            let g = u8::from_str_radix(&text[4..6], 16).unwrap_or(0);
            let b = u8::from_str_radix(&text[6..8], 16).unwrap_or(0);
            [r, g, b, a]
        }
        _ => [255, 255, 255, default_alpha],
    }
}

pub fn value_f32(value: &Value, key: &str, default: f32) -> f32 {
    value
        .get(key)
        .and_then(|item| item.as_f64())
        .map(|item| item as f32)
        .unwrap_or(default)
}

pub fn value_u32(value: &Value, key: &str, default: u32) -> u32 {
    value
        .get(key)
        .and_then(|item| item.as_u64())
        .map(|item| item as u32)
        .unwrap_or(default)
}

pub fn value_bool(value: &Value, key: &str, default: bool) -> bool {
    value
        .get(key)
        .and_then(|item| item.as_bool())
        .unwrap_or(default)
}

pub fn value_str(value: &Value, key: &str, default: &str) -> String {
    value
        .get(key)
        .and_then(|item| item.as_str())
        .unwrap_or(default)
        .to_string()
}

pub fn blend_rgb_bytes(dst: &mut [u8], color: [u8; 4]) {
    let alpha = color[3] as f32 / 255.0;
    if alpha <= 0.0 {
        return;
    }
    for channel in 0..3 {
        dst[channel] = (color[channel] as f32 * alpha + dst[channel] as f32 * (1.0 - alpha))
            .round()
            .clamp(0.0, 255.0) as u8;
    }
}

pub fn blend_pixel(dst: &mut Rgb<u8>, color: [u8; 4]) {
    blend_rgb_bytes(&mut dst.0[..], color);
}

pub fn blend_rgba_bytes(dst: &mut [u8], color: [u8; 4]) {
    let src_a = color[3] as f32 / 255.0;
    if src_a <= 0.0 {
        return;
    }
    let dst_a = dst[3] as f32 / 255.0;
    let out_a = src_a + dst_a * (1.0 - src_a);
    if out_a <= 0.0 {
        return;
    }
    for channel in 0..3 {
        dst[channel] =
            ((color[channel] as f32 * src_a + dst[channel] as f32 * dst_a * (1.0 - src_a)) / out_a)
                .round()
                .clamp(0.0, 255.0) as u8;
    }
    dst[3] = (out_a * 255.0).round().clamp(0.0, 255.0) as u8;
}

pub fn blend_rgba(dst: &mut Rgba<u8>, color: [u8; 4]) {
    blend_rgba_bytes(&mut dst.0[..], color);
}

pub fn crop_clamped(image: &RgbImage, x: i32, y: i32, width: u32, height: u32) -> RgbImage {
    let img_w = image.width() as i32;
    let img_h = image.height() as i32;
    let x0 = x.clamp(0, img_w);
    let y0 = y.clamp(0, img_h);
    let x1 = (x + width as i32).clamp(0, img_w);
    let y1 = (y + height as i32).clamp(0, img_h);
    if x1 <= x0 || y1 <= y0 {
        return RgbImage::new(1, 1);
    }
    image::imageops::crop_imm(
        image,
        x0 as u32,
        y0 as u32,
        (x1 - x0) as u32,
        (y1 - y0) as u32,
    )
    .to_image()
}

pub fn blit(dst: &mut RgbImage, src: &RgbImage, x: i32, y: i32) {
    let dst_w = dst.width() as i64;
    let dst_h = dst.height() as i64;
    let left = (x as i64).max(0);
    let top = (y as i64).max(0);
    let right = (x as i64 + src.width() as i64).min(dst_w);
    let bottom = (y as i64 + src.height() as i64).min(dst_h);
    if right <= left || bottom <= top {
        return;
    }
    let copy_width = (right - left) as usize;
    let src_x = (left - x as i64) as usize;
    let src_y = (top - y as i64) as usize;
    let src_stride = src.width() as usize * 3;
    let dst_stride = dst.width() as usize * 3;
    let source = src.as_raw();
    let target = dst.as_mut();
    for row in 0..(bottom - top) as usize {
        let from = (src_y + row) * src_stride + src_x * 3;
        let to = (top as usize + row) * dst_stride + left as usize * 3;
        target[to..to + copy_width * 3].copy_from_slice(&source[from..from + copy_width * 3]);
    }
}

/// Convert a clipped RGB rectangle to an RGBA image in one pass.
///
/// Tiles, export slices and PSD composites all need the same conversion. Doing
/// it row by row on the raw buffers avoids a bounds-checked `get_pixel` /
/// `put_pixel` pair per pixel, which dominated export on long chapters.
pub fn rgba_region(image: &RgbImage, x: u32, y: u32, w: u32, h: u32) -> RgbaImage {
    let x0 = x.min(image.width().saturating_sub(1));
    let y0 = y.min(image.height().saturating_sub(1));
    let width = w.min(image.width() - x0).max(1);
    let height = h.min(image.height() - y0).max(1);
    let mut out = RgbaImage::new(width, height);
    let src_stride = image.width() as usize * 3;
    let dst_stride = width as usize * 4;
    let source = image.as_raw();
    let target = out.as_mut();
    for row in 0..height as usize {
        let from = (y0 as usize + row) * src_stride + x0 as usize * 3;
        let line = &source[from..from + width as usize * 3];
        let to = row * dst_stride;
        let pixels = &mut target[to..to + dst_stride];
        for (chunk, pixel) in line
            .as_chunks::<3>()
            .0
            .iter()
            .zip(pixels.as_chunks_mut::<4>().0)
        {
            pixel[0] = chunk[0];
            pixel[1] = chunk[1];
            pixel[2] = chunk[2];
            pixel[3] = 255;
        }
    }
    out
}

pub fn luma(pixel: &Rgb<u8>) -> f32 {
    0.299 * pixel[0] as f32 + 0.587 * pixel[1] as f32 + 0.114 * pixel[2] as f32
}

fn chunks(value: &str) -> Vec<String> {
    let mut result = Vec::new();
    let mut current = String::new();
    let mut digit_state: Option<bool> = None;
    for character in value.chars() {
        let is_digit = character.is_ascii_digit();
        if let Some(previous) = digit_state {
            if previous != is_digit {
                result.push(current.clone());
                current.clear();
            }
        }
        current.push(character);
        digit_state = Some(is_digit);
    }
    if !current.is_empty() {
        result.push(current);
    }
    result
}

pub fn natural_cmp(left: &str, right: &str) -> Ordering {
    let left_chunks = chunks(&left.to_lowercase());
    let right_chunks = chunks(&right.to_lowercase());
    for (a, b) in left_chunks.iter().zip(right_chunks.iter()) {
        let ordering = if a.chars().all(|c| c.is_ascii_digit())
            && b.chars().all(|c| c.is_ascii_digit())
            && !a.is_empty()
            && !b.is_empty()
        {
            let a_trim = a.trim_start_matches('0');
            let b_trim = b.trim_start_matches('0');
            a_trim
                .len()
                .cmp(&b_trim.len())
                .then_with(|| a_trim.cmp(b_trim))
        } else {
            a.cmp(b)
        };
        if ordering != Ordering::Equal {
            return ordering;
        }
    }
    left_chunks.len().cmp(&right_chunks.len())
}

/// The `image` crate caps decoded allocations (512 MB by default), which a
/// long webtoon chapter can legitimately exceed: a 1200x248000 strip is 297 MP.
/// Raise the caps to the same ceiling the rest of the pipeline allows.
pub const MAX_DECODE_PIXELS: u64 = 600_000_000;

/// Reject an allocation that would exceed the decoder budget before the bytes
/// are requested, so a corrupt or extreme project fails with a message instead
/// of an OOM.
pub fn check_pixel_budget(width: u32, height: u32, label: &str) -> Result<(), String> {
    let pixels = u64::from(width) * u64::from(height);
    if pixels > MAX_DECODE_PIXELS {
        return Err(format!(
            "{label}: {width}x{height} px = {} МП превышает бюджет {} МП",
            pixels / 1_000_000,
            MAX_DECODE_PIXELS / 1_000_000
        ));
    }
    Ok(())
}

pub fn decode_limits() -> image::Limits {
    let mut limits = image::Limits::no_limits();
    limits.max_image_width = Some(65_535);
    limits.max_image_height = Some(1_000_000);
    limits.max_alloc = Some(MAX_DECODE_PIXELS.saturating_mul(4) + 64 * 1024 * 1024);
    limits
}

#[cfg(test)]
mod tests {
    use super::*;
    use image::Rgb;

    #[test]
    fn blit_copies_inside_bounds() {
        let mut dst = RgbImage::from_pixel(6, 6, Rgb([0, 0, 0]));
        let src = RgbImage::from_pixel(2, 2, Rgb([10, 20, 30]));
        blit(&mut dst, &src, 2, 3);
        assert_eq!(dst.get_pixel(2, 3).0, [10, 20, 30]);
        assert_eq!(dst.get_pixel(3, 4).0, [10, 20, 30]);
        assert_eq!(dst.get_pixel(1, 3).0, [0, 0, 0]);
        assert_eq!(dst.get_pixel(2, 5).0, [0, 0, 0]);
    }

    #[test]
    fn blit_clips_negative_and_overflowing_origins() {
        let mut dst = RgbImage::from_pixel(4, 4, Rgb([0, 0, 0]));
        let src = RgbImage::from_pixel(3, 3, Rgb([9, 8, 7]));
        blit(&mut dst, &src, -1, -1);
        assert_eq!(dst.get_pixel(0, 0).0, [9, 8, 7]);
        assert_eq!(dst.get_pixel(1, 1).0, [9, 8, 7]);
        assert_eq!(dst.get_pixel(2, 2).0, [0, 0, 0]);
        let mut dst = RgbImage::from_pixel(4, 4, Rgb([0, 0, 0]));
        blit(&mut dst, &src, 3, 3);
        assert_eq!(dst.get_pixel(3, 3).0, [9, 8, 7]);
        assert_eq!(dst.get_pixel(0, 0).0, [0, 0, 0]);
    }

    #[test]
    fn rgba_region_converts_pixels_and_clips() {
        let mut image = RgbImage::new(4, 3);
        for (x, y, pixel) in image.enumerate_pixels_mut() {
            *pixel = Rgb([x as u8, y as u8, 77]);
        }
        let region = rgba_region(&image, 1, 1, 10, 10);
        assert_eq!(region.dimensions(), (3, 2));
        assert_eq!(region.get_pixel(0, 0).0, [1, 1, 77, 255]);
        assert_eq!(region.get_pixel(2, 1).0, [3, 2, 77, 255]);
        let empty = rgba_region(&image, 10, 10, 5, 5);
        assert_eq!(empty.dimensions(), (1, 1));
    }

    #[test]
    fn pixel_budget_accepts_600_mp_and_rejects_above() {
        assert!(check_pixel_budget(800, 750_000, "strip").is_ok());
        assert!(check_pixel_budget(800, 750_001, "strip").is_err());
        assert!(check_pixel_budget(1_000_000, 1_000_000, "strip").is_err());
    }
}
