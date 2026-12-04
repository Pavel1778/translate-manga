use image::{Rgb, RgbImage, Rgba};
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

pub fn blend_pixel(dst: &mut Rgb<u8>, color: [u8; 4]) {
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

pub fn blend_rgba(dst: &mut Rgba<u8>, color: [u8; 4]) {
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
    let dst_w = dst.width() as i32;
    let dst_h = dst.height() as i32;
    for sy in 0..src.height() as i32 {
        let ty = y + sy;
        if ty < 0 || ty >= dst_h {
            continue;
        }
        for sx in 0..src.width() as i32 {
            let tx = x + sx;
            if tx < 0 || tx >= dst_w {
                continue;
            }
            let pixel = *src.get_pixel(sx as u32, sy as u32);
            dst.put_pixel(tx as u32, ty as u32, pixel);
        }
    }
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

/// Copies a tile into an RGBA byte buffer. Rows are read in bulk so canvas
/// scrolling does not pay for a bounds-checked `get_pixel` per pixel.
pub fn tile_rgba(image: &RgbImage, x: u32, y: u32, width: u32, height: u32) -> Vec<u8> {
    let width = width.min(image.width().saturating_sub(x));
    let height = height.min(image.height().saturating_sub(y));
    let mut bytes = vec![0u8; (width as usize) * (height as usize) * 4];
    if width == 0 || height == 0 {
        return bytes;
    }
    let source = image.as_raw();
    let stride = image.width() as usize * 3;
    let row_bytes = width as usize * 3;
    let out_stride = width as usize * 4;
    for row in 0..height as usize {
        let start = (y as usize + row) * stride + x as usize * 3;
        let end = start + row_bytes;
        if end > source.len() {
            break;
        }
        let dst_start = row * out_stride;
        let dst = &mut bytes[dst_start..dst_start + out_stride];
        for (pixel, out) in source[start..end]
            .chunks_exact(3)
            .zip(dst.chunks_exact_mut(4))
        {
            out[0] = pixel[0];
            out[1] = pixel[1];
            out[2] = pixel[2];
            out[3] = 255;
        }
    }
    bytes
}
