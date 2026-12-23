use crate::util::{blend_pixel, crop_clamped, parse_color};
use image::{Rgb, RgbImage};
use rayon::prelude::*;

pub struct Patch {
    pub x: u32,
    pub y: u32,
    pub before: RgbImage,
    pub after: RgbImage,
}

fn clamp_rect(
    width: u32,
    height: u32,
    x: i32,
    y: i32,
    w: u32,
    h: u32,
) -> Option<(u32, u32, u32, u32)> {
    let x0 = (x as i64).clamp(0, width as i64);
    let y0 = (y as i64).clamp(0, height as i64);
    let x1 = (x as i64 + w as i64).clamp(0, width as i64);
    let y1 = (y as i64 + h as i64).clamp(0, height as i64);
    if x1 <= x0 || y1 <= y0 {
        return None;
    }
    Some((x0 as u32, y0 as u32, (x1 - x0) as u32, (y1 - y0) as u32))
}

fn bbox(points: &[[f32; 2]], radius: f32, width: u32, height: u32) -> Option<(u32, u32, u32, u32)> {
    if points.is_empty() {
        return None;
    }
    let mut min_x = f32::MAX;
    let mut min_y = f32::MAX;
    let mut max_x = f32::MIN;
    let mut max_y = f32::MIN;
    for point in points {
        min_x = min_x.min(point[0]);
        min_y = min_y.min(point[1]);
        max_x = max_x.max(point[0]);
        max_y = max_y.max(point[1]);
    }
    clamp_rect(
        width,
        height,
        (min_x - radius).floor() as i32,
        (min_y - radius).floor() as i32,
        (max_x - min_x + radius * 2.0).ceil().max(1.0) as u32,
        (max_y - min_y + radius * 2.0).ceil().max(1.0) as u32,
    )
}

fn stamps(points: &[[f32; 2]], spacing: f32) -> Vec<[f32; 2]> {
    if points.is_empty() {
        return Vec::new();
    }
    if points.len() == 1 {
        return vec![points[0]];
    }
    let mut result = Vec::new();
    for pair in points.windows(2) {
        let (start, end) = (pair[0], pair[1]);
        let distance = ((end[0] - start[0]).powi(2) + (end[1] - start[1]).powi(2)).sqrt();
        let steps = ((distance / spacing.max(0.5)).ceil() as usize).max(1);
        for index in 0..steps {
            let ratio = index as f32 / steps as f32;
            result.push([
                start[0] + (end[0] - start[0]) * ratio,
                start[1] + (end[1] - start[1]) * ratio,
            ]);
        }
    }
    if let Some(last) = points.last() {
        result.push(*last);
    }
    result
}

fn brush_mask(diameter: f32, hardness: f32) -> (u32, Vec<f32>) {
    let size = if diameter.is_finite() {
        diameter.ceil().clamp(1.0, 2048.0) as u32
    } else {
        1
    };
    let radius = size as f32 / 2.0;
    let hardness = hardness.clamp(0.0, 0.999);
    let mut mask = vec![0.0f32; (size * size) as usize];
    for y in 0..size {
        for x in 0..size {
            let dx = x as f32 + 0.5 - radius;
            let dy = y as f32 + 0.5 - radius;
            let distance = (dx * dx + dy * dy).sqrt() / radius;
            let alpha = if distance >= 1.0 {
                0.0
            } else if distance <= hardness {
                1.0
            } else {
                (1.0 - distance) / (1.0 - hardness)
            };
            mask[(y * size + x) as usize] = alpha;
        }
    }
    (size, mask)
}

pub fn brush_stroke(
    image: &mut RgbImage,
    points: &[[f32; 2]],
    size: f32,
    hardness: f32,
    color: &str,
    opacity: f32,
) -> Option<Patch> {
    let diameter = size.max(1.0);
    let (x0, y0, width, height) =
        bbox(points, diameter / 2.0 + 2.0, image.width(), image.height())?;
    let before = crop_clamped(image, x0 as i32, y0 as i32, width, height);
    let mut patch = before.clone();
    let (mask_size, mask) = brush_mask(diameter, hardness);
    let base_color = parse_color(color, 255);
    let mask_half = mask_size as i32 / 2;
    let mask_side = mask_size as usize;
    let patch_stride = width as usize * 3;
    let patch_raw = patch.as_mut();

    for stamp in stamps(points, (diameter * 0.12).max(1.0)) {
        let mask_left = stamp[0].round() as i32 - mask_half;
        let mask_top = stamp[1].round() as i32 - mask_half;
        // Clip the stamp to the patch once instead of testing every mask pixel.
        let start_x = (x0 as i32 - mask_left).max(0);
        let end_x = (x0 as i32 + width as i32 - mask_left).min(mask_size as i32);
        let start_y = (y0 as i32 - mask_top).max(0);
        let end_y = (y0 as i32 + height as i32 - mask_top).min(mask_size as i32);
        if start_x >= end_x || start_y >= end_y {
            continue;
        }
        for mask_y in start_y..end_y {
            let py = (mask_top + mask_y - y0 as i32) as usize;
            let mask_row = mask_y as usize * mask_side;
            for mask_x in start_x..end_x {
                let alpha = mask[mask_row + mask_x as usize] * opacity;
                if alpha <= 0.002 {
                    continue;
                }
                let px = (mask_left + mask_x - x0 as i32) as usize;
                let offset = py * patch_stride + px * 3;
                crate::util::blend_rgb_bytes(
                    &mut patch_raw[offset..offset + 3],
                    [
                        base_color[0],
                        base_color[1],
                        base_color[2],
                        (alpha.clamp(0.0, 1.0) * base_color[3] as f32).round() as u8,
                    ],
                );
            }
        }
    }

    image::imageops::replace(image, &patch, x0 as i64, y0 as i64);
    let after = crop_clamped(image, x0 as i32, y0 as i32, width, height);
    Some(Patch {
        x: x0,
        y: y0,
        before,
        after,
    })
}

pub fn stamp_stroke(
    image: &mut RgbImage,
    points: &[[f32; 2]],
    source: [f32; 2],
    size: f32,
) -> Option<Patch> {
    if points.is_empty() {
        return None;
    }
    let diameter = size.max(4.0);
    let radius = diameter / 2.0;
    let (x0, y0, width, height) = bbox(points, radius + 2.0, image.width(), image.height())?;
    let before = crop_clamped(image, x0 as i32, y0 as i32, width, height);
    let mut patch = before.clone();

    let offset = [source[0] - points[0][0], source[1] - points[0][1]];
    let sx0 = (x0 as i32 + offset[0].round() as i32 - 2).max(0) as u32;
    let sy0 = (y0 as i32 + offset[1].round() as i32 - 2).max(0) as u32;
    let sx1 =
        ((x0 + width) as i32 + offset[0].round() as i32 + 2).clamp(0, image.width() as i32) as u32;
    let sy1 = ((y0 + height) as i32 + offset[1].round() as i32 + 2).clamp(0, image.height() as i32)
        as u32;
    if sx1 <= sx0 || sy1 <= sy0 {
        return None;
    }
    let snapshot = crop_clamped(image, sx0 as i32, sy0 as i32, sx1 - sx0, sy1 - sy0);
    let (mask_size, mask) = brush_mask(diameter, 0.92);
    let mask_half = mask_size as i32 / 2;
    let mask_side = mask_size as usize;
    let offset_x = offset[0].round() as i32;
    let offset_y = offset[1].round() as i32;
    let snapshot_width = snapshot.width() as i32;
    let snapshot_height = snapshot.height() as i32;
    let patch_stride = width as usize * 3;
    let snapshot_stride = snapshot.width() as usize * 3;
    let patch_raw = patch.as_mut();
    let snapshot_raw = snapshot.as_raw();

    for stamp in stamps(points, (diameter * 0.25).max(1.0)) {
        let mask_left = stamp[0].round() as i32 - mask_half;
        let mask_top = stamp[1].round() as i32 - mask_half;
        // Intersect the destination patch and the shifted source snapshot once
        // per stamp instead of bounds-checking every mask pixel twice.
        let start_x = (x0 as i32 - mask_left)
            .max(sx0 as i32 - offset_x - mask_left)
            .max(0);
        let end_x = (x0 as i32 + width as i32 - mask_left)
            .min(sx0 as i32 + snapshot_width - offset_x - mask_left)
            .min(mask_size as i32);
        let start_y = (y0 as i32 - mask_top)
            .max(sy0 as i32 - offset_y - mask_top)
            .max(0);
        let end_y = (y0 as i32 + height as i32 - mask_top)
            .min(sy0 as i32 + snapshot_height - offset_y - mask_top)
            .min(mask_size as i32);
        if start_x >= end_x || start_y >= end_y {
            continue;
        }
        for mask_y in start_y..end_y {
            let ly = (mask_top + mask_y - y0 as i32) as usize;
            let source_y = (mask_top + mask_y + offset_y - sy0 as i32) as usize;
            let mask_row = mask_y as usize * mask_side;
            let patch_row = ly * patch_stride;
            let source_row = source_y * snapshot_stride;
            for mask_x in start_x..end_x {
                let alpha = mask[mask_row + mask_x as usize];
                if alpha <= 0.002 {
                    continue;
                }
                let lx = (mask_left + mask_x - x0 as i32) as usize;
                let source_x = (mask_left + mask_x + offset_x - sx0 as i32) as usize;
                let source_offset = source_row + source_x * 3;
                let sample = &snapshot_raw[source_offset..source_offset + 3];
                let patch_offset = patch_row + lx * 3;
                crate::util::blend_rgb_bytes(
                    &mut patch_raw[patch_offset..patch_offset + 3],
                    [
                        sample[0],
                        sample[1],
                        sample[2],
                        (alpha * 255.0).round() as u8,
                    ],
                );
            }
        }
    }

    image::imageops::replace(image, &patch, x0 as i64, y0 as i64);
    let after = crop_clamped(image, x0 as i32, y0 as i32, width, height);
    Some(Patch {
        x: x0,
        y: y0,
        before,
        after,
    })
}

fn text_mask(image: &RgbImage, sensitivity: f32, dilate: u32) -> Vec<u8> {
    let (width, height) = (image.width() as usize, image.height() as usize);
    let blurred = image::imageops::blur(image, 6.0);
    let mut mask = vec![0u8; width * height];
    let mut count = 0usize;
    let original_raw = image.as_raw();
    let blurred_raw = blurred.as_raw();
    for (index, mask_value) in mask.iter_mut().enumerate() {
        let offset = index * 3;
        let original = 0.299 * original_raw[offset] as f32
            + 0.587 * original_raw[offset + 1] as f32
            + 0.114 * original_raw[offset + 2] as f32;
        let background = 0.299 * blurred_raw[offset] as f32
            + 0.587 * blurred_raw[offset + 1] as f32
            + 0.114 * blurred_raw[offset + 2] as f32;
        if (original - background).abs() > sensitivity {
            *mask_value = 255;
            count += 1;
        }
    }
    let total = (width * height) as f32;
    if total > 0.0 && count as f32 / total > 0.9 {
        return vec![255; width * height];
    }

    // Square dilation as two 1-D passes: (2*grow+1) checks per pixel instead of
    // the full (2*grow+1)^2 neighbourhood.
    let grow = dilate.clamp(1, 6) as usize;
    let mut horizontal = vec![0u8; width * height];
    for y in 0..height {
        let row = y * width;
        for x in 0..width {
            let start = x.saturating_sub(grow);
            let end = (x + grow + 1).min(width);
            if mask[row + start..row + end].iter().any(|value| *value != 0) {
                horizontal[row + x] = 255;
            }
        }
    }
    let mut dilated = vec![0u8; width * height];
    for y in 0..height {
        let start = y.saturating_sub(grow);
        let end = (y + grow + 1).min(height);
        for x in 0..width {
            if (start..end).any(|row| horizontal[row * width + x] != 0) {
                dilated[y * width + x] = 255;
            }
        }
    }
    dilated
}

/// Restore dark ink connected to the border of `rect` (bubble outline, artwork)
/// that a cleaning pass may have erased. A tight OCR box can include the outline;
/// glyphs are interior components, so only long/thin or large border-connected
/// components are restored. Returns the number of restored pixels.
pub fn protect_border_ink(
    clean: &mut RgbImage,
    original: &RgbImage,
    rect: (i32, i32, u32, u32),
) -> usize {
    let (ax, ay, aw, ah) = rect;
    let x0 = ax.max(0);
    let y0 = ay.max(0);
    let x1 = (ax + aw as i32).min(original.width() as i32);
    let y1 = (ay + ah as i32).min(original.height() as i32);
    let w = (x1 - x0).max(0) as usize;
    let h = (y1 - y0).max(0) as usize;
    if w == 0 || h == 0 {
        return 0;
    }
    let luma = |pixel: &image::Rgb<u8>| {
        0.299 * pixel[0] as f32 + 0.587 * pixel[1] as f32 + 0.114 * pixel[2] as f32
    };
    let mut dark = vec![false; w * h];
    for yy in 0..h {
        for xx in 0..w {
            let pixel = original.get_pixel((x0 + xx as i32) as u32, (y0 + yy as i32) as u32);
            dark[yy * w + xx] = luma(pixel) < 110.0;
        }
    }
    let mut seen = vec![false; w * h];
    let mut restored = 0usize;
    let mut stack: Vec<usize> = Vec::new();
    for start in 0..w * h {
        if !dark[start] || seen[start] {
            continue;
        }
        let mut component = Vec::new();
        let mut touches_border = false;
        let mut min_x = w;
        let mut max_x = 0usize;
        let mut min_y = h;
        let mut max_y = 0usize;
        seen[start] = true;
        stack.push(start);
        while let Some(index) = stack.pop() {
            component.push(index);
            let cx = index % w;
            let cy = index / w;
            min_x = min_x.min(cx);
            max_x = max_x.max(cx);
            min_y = min_y.min(cy);
            max_y = max_y.max(cy);
            if cx == 0 || cy == 0 || cx == w - 1 || cy == h - 1 {
                touches_border = true;
            }
            for dy in -1i32..=1 {
                for dx in -1i32..=1 {
                    if dx == 0 && dy == 0 {
                        continue;
                    }
                    let nx = cx as i32 + dx;
                    let ny = cy as i32 + dy;
                    if nx < 0 || ny < 0 || nx >= w as i32 || ny >= h as i32 {
                        continue;
                    }
                    let next = ny as usize * w + nx as usize;
                    if dark[next] && !seen[next] {
                        seen[next] = true;
                        stack.push(next);
                    }
                }
            }
        }
        if touches_border {
            let span = (max_x - min_x + 1).max(max_y - min_y + 1);
            let bbox = ((max_x - min_x + 1) * (max_y - min_y + 1)) as f32;
            let fill = component.len() as f32 / bbox.max(1.0);
            let long_thin = span as f32 >= 0.55 * w.min(h) as f32 && fill < 0.6;
            let large = component.len() as f32 >= 0.15 * (w * h) as f32;
            if long_thin || large {
                for index in component {
                    let cx = (index % w) as i32 + x0;
                    let cy = (index / w) as i32 + y0;
                    let pixel = *original.get_pixel(cx as u32, cy as u32);
                    clean.put_pixel(cx as u32, cy as u32, pixel);
                    restored += 1;
                }
            }
        }
    }
    restored
}

/// Flat bubble interiors look worse after diffusion inpainting (a grey haze
/// remains). When the unmasked border is bright and uniform the masked pixels
/// are painted with that colour instead, which is what a white bubble needs.
fn flatten_uniform_background(patch: &mut RgbImage, mask: &[u8]) {
    let (width, height) = (patch.width() as usize, patch.height() as usize);
    let count = width * height;
    let mut sum = [0f64; 3];
    let mut samples = 0f64;
    let raw = patch.as_raw();
    for index in 0..count {
        if mask.get(index).copied().unwrap_or(0) != 0 {
            continue;
        }
        let offset = index * 3;
        for channel in 0..3 {
            sum[channel] += raw[offset + channel] as f64;
        }
        samples += 1.0;
    }
    if samples < 10.0 {
        return;
    }
    let mean = [
        (sum[0] / samples) as u8,
        (sum[1] / samples) as u8,
        (sum[2] / samples) as u8,
    ];
    let mean_luma = 0.299 * mean[0] as f64 + 0.587 * mean[1] as f64 + 0.114 * mean[2] as f64;
    if mean_luma < 205.0 {
        return;
    }
    let raw = patch.as_mut();
    for index in 0..count {
        if mask.get(index).copied().unwrap_or(0) == 0 {
            continue;
        }
        let offset = index * 3;
        raw[offset] = mean[0];
        raw[offset + 1] = mean[1];
        raw[offset + 2] = mean[2];
    }
}

#[allow(clippy::too_many_arguments)]
pub fn inpaint_rect(
    image: &mut RgbImage,
    x: i32,
    y: i32,
    width: u32,
    height: u32,
    radius: u32,
    method: &str,
    smart: bool,
) -> Option<Patch> {
    let (x0, y0, w, h) = clamp_rect(image.width(), image.height(), x, y, width, height)?;
    let before = crop_clamped(image, x0 as i32, y0 as i32, w, h);
    let mask = if smart {
        text_mask(&before, 22.0, radius)
    } else {
        vec![255u8; (w * h) as usize]
    };
    let mut filled = inpaint_patch(&before, &mask, method);
    if smart {
        flatten_uniform_background(&mut filled, &mask);
    }
    image::imageops::replace(image, &filled, x0 as i64, y0 as i64);
    let after = crop_clamped(image, x0 as i32, y0 as i32, w, h);
    Some(Patch {
        x: x0,
        y: y0,
        before,
        after,
    })
}

/// Result of a smart erase. `mask_fraction` is the share of the box that looked
/// like text; a high value means the box is mostly artwork and was left alone.
#[derive(Debug, Clone, Copy)]
pub struct EraseReport {
    pub applied: bool,
    pub mask_fraction: f32,
    pub background_luma: f32,
    pub uniform: bool,
}

/// Fills each masked stroke with the mean of the unmasked pixels in a local
/// window. This follows the bubble's shading (grey at the top, white in the
/// centre) instead of pasting one global colour, which produced bright blobs.
fn local_background_fill(image: &mut RgbImage, mask: &[u8], radius: i32, fallback: [u8; 3]) {
    let width = image.width() as i32;
    let height = image.height() as i32;
    let raw = image.as_raw().to_vec();
    let mut output = raw.clone();
    for y in 0..height {
        for x in 0..width {
            let index = (y * width + x) as usize;
            if mask.get(index).copied().unwrap_or(0) == 0 {
                continue;
            }
            let mut sum = [0u32; 3];
            let mut samples = 0u32;
            for dy in -radius..=radius {
                let ny = y + dy;
                if ny < 0 || ny >= height {
                    continue;
                }
                for dx in -radius..=radius {
                    let nx = x + dx;
                    if nx < 0 || nx >= width {
                        continue;
                    }
                    let other = (ny * width + nx) as usize;
                    if mask.get(other).copied().unwrap_or(0) != 0 {
                        continue;
                    }
                    let offset = other * 3;
                    sum[0] += raw[offset] as u32;
                    sum[1] += raw[offset + 1] as u32;
                    sum[2] += raw[offset + 2] as u32;
                    samples += 1;
                }
            }
            let offset = index * 3;
            if samples >= 4 {
                output[offset] = (sum[0] / samples) as u8;
                output[offset + 1] = (sum[1] / samples) as u8;
                output[offset + 2] = (sum[2] / samples) as u8;
            } else {
                output[offset] = fallback[0];
                output[offset + 1] = fallback[1];
                output[offset + 2] = fallback[2];
            }
        }
    }
    image.as_mut().copy_from_slice(&output);
}

/// Erases only the text strokes inside a box and never diffuses the whole
/// rectangle. Flat, light backgrounds (white speech bubbles) are filled with
/// their local colour; busy backgrounds fall back to diffusion inpainting of
/// the masked strokes only. Boxes that are mostly "text" are rejected instead
/// of blurring a character's clothing.
/// Number of glyph-like dark pixels in a box. Long/thin components (bubble
/// outline, panel rules) are excluded, so this measures remaining text.
pub fn text_pixel_count(image: &RgbImage, x: i32, y: i32, width: u32, height: u32) -> u32 {
    let Some((x0, y0, w, h)) = clamp_rect(image.width(), image.height(), x, y, width, height)
    else {
        return 0;
    };
    let before = crop_clamped(image, x0 as i32, y0 as i32, w, h);
    let width = w as usize;
    let height = h as usize;
    let count = width * height;
    let raw = before.as_raw();
    let mut dark = vec![false; count];
    for (index, slot) in dark.iter_mut().enumerate() {
        let offset = index * 3;
        let luma = 0.299 * raw[offset] as f32
            + 0.587 * raw[offset + 1] as f32
            + 0.114 * raw[offset + 2] as f32;
        *slot = luma < 150.0;
    }
    let mut visited = vec![false; count];
    let mut stack: Vec<usize> = Vec::new();
    let mut cells: Vec<usize> = Vec::new();
    let mut text_pixels = 0u32;
    for start in 0..count {
        if !dark[start] || visited[start] {
            continue;
        }
        stack.clear();
        cells.clear();
        stack.push(start);
        visited[start] = true;
        let (mut x0b, mut y0b, mut x1b, mut y1b) = (width, height, 0usize, 0usize);
        while let Some(index) = stack.pop() {
            cells.push(index);
            let px = index % width;
            let py = index / width;
            x0b = x0b.min(px);
            x1b = x1b.max(px);
            y0b = y0b.min(py);
            y1b = y1b.max(py);
            if px > 0 {
                let other = index - 1;
                if dark[other] && !visited[other] {
                    visited[other] = true;
                    stack.push(other);
                }
            }
            if px + 1 < width {
                let other = index + 1;
                if dark[other] && !visited[other] {
                    visited[other] = true;
                    stack.push(other);
                }
            }
            if py > 0 {
                let other = index - width;
                if dark[other] && !visited[other] {
                    visited[other] = true;
                    stack.push(other);
                }
            }
            if py + 1 < height {
                let other = index + width;
                if dark[other] && !visited[other] {
                    visited[other] = true;
                    stack.push(other);
                }
            }
        }
        let bw = x1b - x0b + 1;
        let bh = y1b - y0b + 1;
        if cells.len() < count / 5
            && bw as f32 <= width as f32 * 0.55
            && bh as f32 <= height as f32 * 0.55
        {
            text_pixels += cells.len() as u32;
        }
    }
    text_pixels
}

/// Red-on-dark preview of the text mask the cleaner would use. Intended for QA.
pub fn text_mask_preview(
    image: &RgbImage,
    x: i32,
    y: i32,
    width: u32,
    height: u32,
) -> Option<RgbImage> {
    let (x0, y0, w, h) = clamp_rect(image.width(), image.height(), x, y, width, height)?;
    if w < 3 || h < 3 {
        return None;
    }
    let before = crop_clamped(image, x0 as i32, y0 as i32, w, h);
    let mask = text_mask(&before, 20.0, 2);
    Some(RgbImage::from_fn(w, h, |px, py| {
        let index = (py * w + px) as usize;
        if mask.get(index).copied().unwrap_or(0) != 0 {
            Rgb([255, 40, 40])
        } else {
            Rgb([30, 30, 30])
        }
    }))
}

/// Restores long/thin dark structures (bubble outlines, panel rules) that the
/// mask may have swallowed. Text strokes are short components and stay erased.
fn restore_long_dark_components(original: &RgbImage, filled: &mut RgbImage, mask: &[u8]) {
    let width = original.width() as usize;
    let height = original.height() as usize;
    let count = width * height;
    let raw = original.as_raw();
    let mut dark = vec![false; count];
    for (index, slot) in dark.iter_mut().enumerate() {
        let offset = index * 3;
        let luma = 0.299 * raw[offset] as f32
            + 0.587 * raw[offset + 1] as f32
            + 0.114 * raw[offset + 2] as f32;
        *slot = luma < 150.0;
    }
    let mut visited = vec![false; count];
    let mut stack: Vec<usize> = Vec::new();
    let mut cells: Vec<usize> = Vec::new();
    for start in 0..count {
        if !dark[start] || visited[start] {
            continue;
        }
        stack.clear();
        cells.clear();
        stack.push(start);
        visited[start] = true;
        let (mut x0, mut y0, mut x1, mut y1) = (width, height, 0usize, 0usize);
        while let Some(index) = stack.pop() {
            cells.push(index);
            let x = index % width;
            let y = index / width;
            x0 = x0.min(x);
            x1 = x1.max(x);
            y0 = y0.min(y);
            y1 = y1.max(y);
            if x > 0 {
                let other = index - 1;
                if dark[other] && !visited[other] {
                    visited[other] = true;
                    stack.push(other);
                }
            }
            if x + 1 < width {
                let other = index + 1;
                if dark[other] && !visited[other] {
                    visited[other] = true;
                    stack.push(other);
                }
            }
            if y > 0 {
                let other = index - width;
                if dark[other] && !visited[other] {
                    visited[other] = true;
                    stack.push(other);
                }
            }
            if y + 1 < height {
                let other = index + width;
                if dark[other] && !visited[other] {
                    visited[other] = true;
                    stack.push(other);
                }
            }
        }
        let bw = x1 - x0 + 1;
        let bh = y1 - y0 + 1;
        if bw as f32 > width as f32 * 0.55 || bh as f32 > height as f32 * 0.55 {
            for &index in &cells {
                if mask.get(index).copied().unwrap_or(0) == 0 {
                    continue;
                }
                let offset = index * 3;
                filled.as_mut()[offset] = raw[offset];
                filled.as_mut()[offset + 1] = raw[offset + 1];
                filled.as_mut()[offset + 2] = raw[offset + 2];
            }
        }
    }
}

pub fn erase_text_region(
    image: &mut RgbImage,
    x: i32,
    y: i32,
    width: u32,
    height: u32,
    method: &str,
) -> Option<EraseReport> {
    let (x0, y0, w, h) = clamp_rect(image.width(), image.height(), x, y, width, height)?;
    if w < 3 || h < 3 {
        return None;
    }
    let before = crop_clamped(image, x0 as i32, y0 as i32, w, h);
    let mut mask = text_mask(&before, 20.0, 2);
    let count = (w * h) as usize;
    let masked = mask.iter().filter(|value| **value != 0).count();
    let mask_fraction = masked as f32 / count.max(1) as f32;

    let mut sum = [0f64; 3];
    let mut samples = 0f64;
    let mut histograms = [[0u32; 256]; 3];
    let raw = before.as_raw();
    for index in 0..count {
        if mask.get(index).copied().unwrap_or(0) != 0 {
            continue;
        }
        let offset = index * 3;
        for channel in 0..3 {
            sum[channel] += raw[offset + channel] as f64;
            histograms[channel][raw[offset + channel] as usize] += 1;
        }
        samples += 1.0;
    }
    if samples < 10.0 {
        return Some(EraseReport {
            applied: false,
            mask_fraction,
            background_luma: 0.0,
            uniform: false,
        });
    }
    let mean = [
        (sum[0] / samples) as u8,
        (sum[1] / samples) as u8,
        (sum[2] / samples) as u8,
    ];
    let mut background = [255u8; 3];
    for channel in 0..3 {
        let mut running = 0f64;
        for (value, frequency) in histograms[channel].iter().enumerate() {
            running += *frequency as f64;
            if running * 2.0 >= samples {
                background[channel] = value as u8;
                break;
            }
        }
    }
    let mean_luma = 0.299 * mean[0] as f64 + 0.587 * mean[1] as f64 + 0.114 * mean[2] as f64;
    let mut variance = 0f64;
    for index in 0..count {
        if mask.get(index).copied().unwrap_or(0) != 0 {
            continue;
        }
        let offset = index * 3;
        let luma = 0.299 * raw[offset] as f64
            + 0.587 * raw[offset + 1] as f64
            + 0.114 * raw[offset + 2] as f64;
        variance += (luma - mean_luma).powi(2);
    }
    let std_dev = (variance / samples).sqrt();
    let uniform = std_dev < 18.0;

    // More than half the box being "text" means the detector landed on a
    // pattern, a face or clothing. Diffusion there produces the large smudges
    // seen on pages 20 and 36; skip it and report the box for manual review.
    // A flat, light bubble is safe to clean even when the glyphs fill most of
    // the tight box, because masked pixels are painted with the bubble colour.
    let flat_light = mean_luma >= 215.0;
    if flat_light {
        // `text_mask` misses the core of thick strokes (the blurred reference is
        // dark there too). On a light bubble a plain luminance threshold covers
        // the whole glyph; a margin keeps the bubble outline intact.
        for y in 3..h.saturating_sub(3) {
            for x in 10..w.saturating_sub(10) {
                let index = (y * w + x) as usize;
                let offset = index * 3;
                let luma = 0.299 * raw[offset] as f32
                    + 0.587 * raw[offset + 1] as f32
                    + 0.114 * raw[offset + 2] as f32;
                if luma < 200.0 {
                    // Only dark pixels whose neighbourhood is mostly light are
                    // dialogue inside the bubble. Dark night sky outside the
                    // outline must stay untouched.
                    let mut light = 0u32;
                    let mut total = 0u32;
                    for dy in -7i32..=7 {
                        let ny = y as i32 + dy;
                        if ny < 0 || ny >= h as i32 {
                            continue;
                        }
                        for dx in -7i32..=7 {
                            let nx = x as i32 + dx;
                            if nx < 0 || nx >= w as i32 {
                                continue;
                            }
                            let other = (ny as usize * w as usize + nx as usize) * 3;
                            let other_luma = 0.299 * raw[other] as f32
                                + 0.587 * raw[other + 1] as f32
                                + 0.114 * raw[other + 2] as f32;
                            if other_luma >= 200.0 {
                                light += 1;
                            }
                            total += 1;
                        }
                    }
                    if total > 0 && light * 3 >= total * 2 {
                        mask[index] = 255;
                    }
                }
            }
        }
        // Grow the mask through connected dark pixels so the core of a thick
        // stroke is removed too, not just its light-adjacent rim.
        let mut stack: Vec<usize> = (0..count).filter(|index| mask[*index] != 0).collect();
        while let Some(index) = stack.pop() {
            let x = index % w as usize;
            let y = index / w as usize;
            for (nx, ny) in [
                (x as i32 - 1, y as i32),
                (x as i32 + 1, y as i32),
                (x as i32, y as i32 - 1),
                (x as i32, y as i32 + 1),
            ] {
                if nx < 10 || ny < 3 || nx >= w as i32 - 10 || ny >= h as i32 - 3 {
                    continue;
                }
                let other = ny as usize * w as usize + nx as usize;
                if mask[other] != 0 {
                    continue;
                }
                let offset = other * 3;
                let luma = 0.299 * raw[offset] as f32
                    + 0.587 * raw[offset + 1] as f32
                    + 0.114 * raw[offset + 2] as f32;
                if luma < 200.0 {
                    mask[other] = 255;
                    stack.push(other);
                }
            }
        }
    }
    let mask_fraction =
        mask.iter().filter(|value| **value != 0).count() as f32 / count.max(1) as f32;
    if !flat_light && mean_luma < 120.0 {
        return Some(EraseReport {
            applied: false,
            mask_fraction,
            background_luma: mean_luma as f32,
            uniform,
        });
    }
    if mask_fraction > 0.5 && !flat_light {
        return Some(EraseReport {
            applied: false,
            mask_fraction,
            background_luma: mean_luma as f32,
            uniform,
        });
    }

    let mut filled = if flat_light {
        let mut patch = before.clone();
        local_background_fill(&mut patch, &mask, 14, background);
        patch
    } else {
        let mut patch = inpaint_patch(&before, &mask, method);
        flatten_uniform_background(&mut patch, &mask);
        patch
    };
    restore_long_dark_components(&before, &mut filled, &mask);
    // Keep the untouched border identical: only the masked interior is
    // replaced, so no rectangular seam or tint shift appears.
    for index in 0..count {
        if mask.get(index).copied().unwrap_or(0) != 0 {
            continue;
        }
        let offset = index * 3;
        filled.as_mut()[offset..offset + 3].copy_from_slice(&raw[offset..offset + 3]);
    }
    image::imageops::replace(image, &filled, x0 as i64, y0 as i64);
    Some(EraseReport {
        applied: true,
        mask_fraction,
        background_luma: mean_luma as f32,
        uniform,
    })
}

pub fn inpaint_mask(
    image: &mut RgbImage,
    points: &[[f32; 2]],
    brush_radius: u32,
    method: &str,
) -> Option<Patch> {
    let radius = brush_radius.max(1) as f32;
    let (x0, y0, width, height) = bbox(points, radius + 2.0, image.width(), image.height())?;
    let before = crop_clamped(image, x0 as i32, y0 as i32, width, height);
    let mut mask = vec![0u8; (width * height) as usize];

    for stamp in stamps(points, (radius * 0.6).max(1.0)) {
        let cx = stamp[0].round() as i32 - x0 as i32;
        let cy = stamp[1].round() as i32 - y0 as i32;
        let r = radius.round() as i32;
        for dy in -r..=r {
            for dx in -r..=r {
                if dx * dx + dy * dy > r * r {
                    continue;
                }
                let px = cx + dx;
                let py = cy + dy;
                if px >= 0 && py >= 0 && px < width as i32 && py < height as i32 {
                    mask[(py as u32 * width + px as u32) as usize] = 255;
                }
            }
        }
    }

    let filled = inpaint_patch(&before, &mask, method);
    image::imageops::replace(image, &filled, x0 as i64, y0 as i64);
    let after = crop_clamped(image, x0 as i32, y0 as i32, width, height);
    Some(Patch {
        x: x0,
        y: y0,
        before,
        after,
    })
}

pub fn fill_rect(
    image: &mut RgbImage,
    x: i32,
    y: i32,
    width: u32,
    height: u32,
    color: &str,
    alpha: u8,
) -> Option<Patch> {
    let (x0, y0, w, h) = clamp_rect(image.width(), image.height(), x, y, width, height)?;
    let before = crop_clamped(image, x0 as i32, y0 as i32, w, h);
    let mut patch = before.clone();
    let mut fill = parse_color(color, 255);
    fill[3] = alpha;
    for pixel in patch.pixels_mut() {
        blend_pixel(pixel, fill);
    }
    image::imageops::replace(image, &patch, x0 as i64, y0 as i64);
    let after = crop_clamped(image, x0 as i32, y0 as i32, w, h);
    Some(Patch {
        x: x0,
        y: y0,
        before,
        after,
    })
}

pub fn crop_vertical(image: &RgbImage, top: u32, bottom: u32) -> Result<RgbImage, String> {
    let total = top
        .checked_add(bottom)
        .ok_or_else(|| "Слишком большая обрезка: от ленты ничего не останется".to_string())?;
    if total >= image.height() {
        return Err("Слишком большая обрезка: от ленты ничего не останется".into());
    }
    let height = image.height() - total;
    Ok(image::imageops::crop_imm(image, 0, top, image.width(), height).to_image())
}

pub fn remove_band(image: &RgbImage, y0: u32, y1: u32) -> Result<RgbImage, String> {
    let y0 = y0.min(image.height());
    let y1 = y1.min(image.height());
    if y0 >= y1 {
        return Err("Полоса для удаления пустая".into());
    }
    if y1 - y0 >= image.height() {
        return Err("Нельзя удалить всю ленту целиком".into());
    }
    let new_height = image.height() - (y1 - y0);
    let mut output = RgbImage::new(image.width(), new_height);
    if y0 > 0 {
        let top = image::imageops::crop_imm(image, 0, 0, image.width(), y0).to_image();
        image::imageops::replace(&mut output, &top, 0, 0);
    }
    if y1 < image.height() {
        let bottom =
            image::imageops::crop_imm(image, 0, y1, image.width(), image.height() - y1).to_image();
        image::imageops::replace(&mut output, &bottom, 0, y0 as i64);
    }
    Ok(output)
}

pub fn inpaint_patch(image: &RgbImage, mask: &[u8], method: &str) -> RgbImage {
    let width = image.width() as usize;
    let height = image.height() as usize;
    let count = width * height;
    let mut buffer = vec![0f32; count * 3];
    let mut known = vec![false; count];
    let mut unknown: Vec<usize> = Vec::new();
    let mut known_count = 0usize;
    for (index, (chunk, pixel)) in image
        .as_raw()
        .as_chunks::<3>()
        .0
        .iter()
        .zip(buffer.as_chunks_mut::<3>().0.iter_mut())
        .enumerate()
    {
        pixel[0] = chunk[0] as f32;
        pixel[1] = chunk[1] as f32;
        pixel[2] = chunk[2] as f32;
        let is_known = mask.get(index).copied().unwrap_or(0) == 0;
        known[index] = is_known;
        if is_known {
            known_count += 1;
        } else {
            unknown.push(index);
        }
    }

    if known_count == 0 {
        return RgbImage::from_pixel(width as u32, height as u32, Rgb([238, 238, 238]));
    }

    fill_pyramid(&mut buffer, &mut known, width, height, 0);

    let iterations = if method == "ns" { 90 } else { 45 };
    for _ in 0..iterations {
        for &index in &unknown {
            let x = index % width;
            let y = index / width;
            let mut sum = [0f32; 3];
            let mut neighbours = 0f32;
            if x > 0 {
                let other = index - 1;
                for channel in 0..3 {
                    sum[channel] += buffer[other * 3 + channel];
                }
                neighbours += 1.0;
            }
            if x + 1 < width {
                let other = index + 1;
                for channel in 0..3 {
                    sum[channel] += buffer[other * 3 + channel];
                }
                neighbours += 1.0;
            }
            if y > 0 {
                let other = index - width;
                for channel in 0..3 {
                    sum[channel] += buffer[other * 3 + channel];
                }
                neighbours += 1.0;
            }
            if y + 1 < height {
                let other = index + width;
                for channel in 0..3 {
                    sum[channel] += buffer[other * 3 + channel];
                }
                neighbours += 1.0;
            }
            if neighbours > 0.0 {
                for channel in 0..3 {
                    buffer[index * 3 + channel] = sum[channel] / neighbours;
                }
            }
        }
    }

    let mut output = RgbImage::new(width as u32, height as u32);
    for (index, pixel) in output
        .as_mut()
        .as_chunks_mut::<3>()
        .0
        .iter_mut()
        .enumerate()
    {
        pixel[0] = buffer[index * 3].round().clamp(0.0, 255.0) as u8;
        pixel[1] = buffer[index * 3 + 1].round().clamp(0.0, 255.0) as u8;
        pixel[2] = buffer[index * 3 + 2].round().clamp(0.0, 255.0) as u8;
    }
    output
}

fn fill_pyramid(buffer: &mut [f32], known: &mut [bool], width: usize, height: usize, depth: usize) {
    if depth >= 10 || width <= 2 || height <= 2 || known.iter().all(|value| *value) {
        return;
    }

    let new_width = width.div_ceil(2);
    let new_height = height.div_ceil(2);
    let mut coarse = vec![0f32; new_width * new_height * 3];
    let mut coarse_known = vec![false; new_width * new_height];

    for cy in 0..new_height {
        for cx in 0..new_width {
            let mut sum = [0f32; 3];
            let mut count = 0f32;
            for dy in 0..2 {
                for dx in 0..2 {
                    let x = cx * 2 + dx;
                    let y = cy * 2 + dy;
                    if x >= width || y >= height {
                        continue;
                    }
                    let index = y * width + x;
                    if !known[index] {
                        continue;
                    }
                    for channel in 0..3 {
                        sum[channel] += buffer[index * 3 + channel];
                    }
                    count += 1.0;
                }
            }
            let coarse_index = cy * new_width + cx;
            if count > 0.0 {
                for channel in 0..3 {
                    coarse[coarse_index * 3 + channel] = sum[channel] / count;
                }
                coarse_known[coarse_index] = true;
            }
        }
    }

    fill_pyramid(
        &mut coarse,
        &mut coarse_known,
        new_width,
        new_height,
        depth + 1,
    );

    for y in 0..height {
        for x in 0..width {
            let index = y * width + x;
            if known[index] {
                continue;
            }
            let cx = (x * new_width / width).min(new_width - 1);
            let cy = (y * new_height / height).min(new_height - 1);
            let coarse_index = cy * new_width + cx;
            if coarse_known[coarse_index] {
                for channel in 0..3 {
                    buffer[index * 3 + channel] = coarse[coarse_index * 3 + channel];
                }
            }
        }
    }
}

/// A binary selection mask shared by brushes, Magic Wand and the pipeline.
#[derive(Clone, Debug, Default)]
pub struct Mask {
    pub width: u32,
    pub height: u32,
    pub data: Vec<u8>,
}

impl Mask {
    pub fn new(width: u32, height: u32) -> Self {
        Self {
            width,
            height,
            data: vec![0u8; width as usize * height as usize],
        }
    }

    pub fn from_vec(width: u32, height: u32, data: Vec<u8>) -> Result<Self, String> {
        if data.len() != width as usize * height as usize {
            return Err("Размер маски не совпадает с изображением".into());
        }
        Ok(Self {
            width,
            height,
            data,
        })
    }

    pub fn as_slice(&self) -> &[u8] {
        &self.data
    }

    pub fn is_empty(&self) -> bool {
        self.data.iter().all(|value| *value == 0)
    }

    pub fn get(&self, x: u32, y: u32) -> u8 {
        if x >= self.width || y >= self.height {
            return 0;
        }
        self.data[y as usize * self.width as usize + x as usize]
    }
}

/// Photoshop-style Magic Wand: selects pixels within `tolerance` of the seed
/// colour. `contiguous` limits the selection to the 4-connected seed region.
#[derive(Clone, Copy, Debug)]
pub struct MagicWand {
    pub seed: (u32, u32),
    pub tolerance: u8,
    pub contiguous: bool,
}

pub fn magic_wand(image: &RgbImage, config: &MagicWand) -> Result<Mask, String> {
    let (seed_x, seed_y) = config.seed;
    if seed_x >= image.width() || seed_y >= image.height() {
        return Err("Точка Magic Wand вне изображения".into());
    }
    let width = image.width() as usize;
    let height = image.height() as usize;
    let target = *image.get_pixel(seed_x, seed_y);
    let tolerance = config.tolerance as i32;
    let mut data = vec![0u8; width * height];
    let raw = image.as_raw();

    let matches = |offset: usize| {
        (raw[offset] as i32 - target[0] as i32)
            .abs()
            .max((raw[offset + 1] as i32 - target[1] as i32).abs())
            .max((raw[offset + 2] as i32 - target[2] as i32).abs())
            <= tolerance
    };

    if config.contiguous {
        // Scanline flood fill: fill one row span at a time and push one seed
        // per contiguous run above/below. This avoids a stack entry per pixel.
        let mut visited = vec![0u8; width * height];
        let mut stack = vec![(seed_x as usize, seed_y as usize)];
        while let Some((seed_x, seed_y)) = stack.pop() {
            let row = seed_y * width;
            if visited[row + seed_x] != 0 {
                continue;
            }
            let mut left = seed_x;
            while left > 0 && visited[row + left - 1] == 0 && matches((row + left - 1) * 3) {
                left -= 1;
            }
            let mut right = seed_x;
            while right + 1 < width
                && visited[row + right + 1] == 0
                && matches((row + right + 1) * 3)
            {
                right += 1;
            }
            for x in left..=right {
                data[row + x] = 255;
                visited[row + x] = 1;
            }
            for next_y in [
                seed_y.checked_sub(1),
                (seed_y + 1 < height).then_some(seed_y + 1),
            ] {
                let Some(next_y) = next_y else { continue };
                let next_row = next_y * width;
                let mut in_span = false;
                for x in left..=right {
                    let index = next_row + x;
                    let candidate = visited[index] == 0 && matches(index * 3);
                    if candidate && !in_span {
                        stack.push((x, next_y));
                        in_span = true;
                    } else if !candidate {
                        in_span = false;
                    }
                }
            }
        }
    } else if width * height > 1_000_000 {
        data.par_chunks_mut(width)
            .zip(raw.par_chunks(width * 3))
            .for_each(|(out, row)| {
                for (index, chunk) in row.as_chunks::<3>().0.iter().enumerate() {
                    if (chunk[0] as i32 - target[0] as i32)
                        .abs()
                        .max((chunk[1] as i32 - target[1] as i32).abs())
                        .max((chunk[2] as i32 - target[2] as i32).abs())
                        <= tolerance
                    {
                        out[index] = 255;
                    }
                }
            });
    } else {
        for (index, chunk) in raw.as_chunks::<3>().0.iter().enumerate() {
            if (chunk[0] as i32 - target[0] as i32)
                .abs()
                .max((chunk[1] as i32 - target[1] as i32).abs())
                .max((chunk[2] as i32 - target[2] as i32).abs())
                <= tolerance
            {
                data[index] = 255;
            }
        }
    }

    Mask::from_vec(image.width(), image.height(), data)
}

/// Restore pixels from the pristine original layer through a soft brush.
/// This is the real "eraser": it removes brush/inpaint edits without guessing.
pub fn restore_stroke(
    image: &mut RgbImage,
    original: &RgbImage,
    points: &[[f32; 2]],
    size: f32,
    hardness: f32,
) -> Option<Patch> {
    let diameter = size.max(1.0);
    let (x0, y0, width, height) =
        bbox(points, diameter / 2.0 + 2.0, image.width(), image.height())?;
    let before = crop_clamped(image, x0 as i32, y0 as i32, width, height);
    let mut patch = before.clone();
    let (mask_size, mask) = brush_mask(diameter, hardness);
    let mask_half = mask_size as i32 / 2;
    let original_width = original.width() as i32;
    let original_height = original.height() as i32;

    for stamp in stamps(points, (diameter * 0.12).max(1.0)) {
        let center_x = stamp[0].round() as i32;
        let center_y = stamp[1].round() as i32;
        for mask_y in 0..mask_size as i32 {
            for mask_x in 0..mask_size as i32 {
                let alpha = mask[(mask_y as u32 * mask_size + mask_x as u32) as usize];
                if alpha <= 0.002 {
                    continue;
                }
                let px = center_x - mask_half + mask_x;
                let py = center_y - mask_half + mask_y;
                if px < 0 || py < 0 || px >= original_width || py >= original_height {
                    continue;
                }
                let local_x = px - x0 as i32;
                let local_y = py - y0 as i32;
                if local_x < 0 || local_y < 0 || local_x >= width as i32 || local_y >= height as i32
                {
                    continue;
                }
                let source = original.get_pixel(px as u32, py as u32);
                blend_pixel(
                    patch.get_pixel_mut(local_x as u32, local_y as u32),
                    [source[0], source[1], source[2], (alpha * 255.0) as u8],
                );
            }
        }
    }

    image::imageops::replace(image, &patch, x0 as i64, y0 as i64);
    let after = crop_clamped(image, x0 as i32, y0 as i32, width, height);
    Some(Patch {
        x: x0,
        y: y0,
        before,
        after,
    })
}

/// Flood fill with tolerance, bounded to the region actually painted.
pub fn fill_flood(
    image: &mut RgbImage,
    x: i32,
    y: i32,
    color: &str,
    tolerance: u8,
) -> Option<Patch> {
    if x < 0 || y < 0 || x as u32 >= image.width() || y as u32 >= image.height() {
        return None;
    }
    let width = image.width() as usize;
    let height = image.height() as usize;
    let target = *image.get_pixel(x as u32, y as u32);
    let tolerance = tolerance as i32;
    let raw = image.as_raw();
    let start = y as usize * width + x as usize;
    let mut visited = vec![0u8; width * height];
    visited[start] = 1;
    let mut stack: Vec<u32> = vec![start as u32];
    let mut mask: Vec<u32> = Vec::new();
    let mut min_x = x;
    let mut min_y = y;
    let mut max_x = x;
    let mut max_y = y;

    while let Some(index) = stack.pop() {
        let px = index as usize % width;
        let py = index as usize / width;
        mask.push(index);
        let px_i = px as i32;
        let py_i = py as i32;
        min_x = min_x.min(px_i);
        min_y = min_y.min(py_i);
        max_x = max_x.max(px_i);
        max_y = max_y.max(py_i);
        for (nx, ny) in [
            (px_i + 1, py_i),
            (px_i - 1, py_i),
            (px_i, py_i + 1),
            (px_i, py_i - 1),
        ] {
            if nx < 0 || ny < 0 || nx as usize >= width || ny as usize >= height {
                continue;
            }
            let neighbour = ny as usize * width + nx as usize;
            if visited[neighbour] != 0 {
                continue;
            }
            visited[neighbour] = 1;
            let offset = neighbour * 3;
            let distance = (raw[offset] as i32 - target[0] as i32)
                .abs()
                .max((raw[offset + 1] as i32 - target[1] as i32).abs())
                .max((raw[offset + 2] as i32 - target[2] as i32).abs());
            if distance <= tolerance {
                stack.push(neighbour as u32);
            }
        }
    }

    let patch_width = (max_x - min_x + 1) as u32;
    let patch_height = (max_y - min_y + 1) as u32;
    let before = crop_clamped(image, min_x, min_y, patch_width, patch_height);
    let mut patch = before.clone();
    let fill = parse_color(color, 255);
    let stride = patch_width as usize * 3;
    let patch_raw = patch.as_mut();
    for index in mask {
        let px = index as usize % width;
        let py = index as usize / width;
        let lx = px as i32 - min_x;
        let ly = py as i32 - min_y;
        let offset = ly as usize * stride + lx as usize * 3;
        crate::util::blend_rgb_bytes(&mut patch_raw[offset..offset + 3], fill);
    }
    image::imageops::replace(image, &patch, min_x as i64, min_y as i64);
    let after = crop_clamped(image, min_x, min_y, patch_width, patch_height);
    Some(Patch {
        x: min_x as u32,
        y: min_y as u32,
        before,
        after,
    })
}

#[cfg(test)]
mod extra_tests {
    use super::*;
    use image::Rgb;

    #[test]
    fn restore_stroke_brings_back_original_pixels() {
        let original = RgbImage::from_pixel(40, 40, Rgb([200, 10, 20]));
        let mut clean = RgbImage::from_pixel(40, 40, Rgb([240, 240, 240]));
        // Paint a white brush stroke first.
        brush_stroke(&mut clean, &[[20.0, 20.0]], 12.0, 0.9, "#ffffff", 1.0).unwrap();
        assert_ne!(clean.get_pixel(20, 20), original.get_pixel(20, 20));
        let patch = restore_stroke(&mut clean, &original, &[[20.0, 20.0]], 12.0, 0.9);
        assert!(patch.is_some());
        let pixel = clean.get_pixel(20, 20);
        assert!(
            pixel[0] < 220,
            "restored pixel should come from the original"
        );
        assert_eq!(pixel[1], 10);
        assert_eq!(pixel[2], 20);
    }

    #[test]
    fn flood_fill_paints_only_similar_pixels() {
        let mut image = RgbImage::from_pixel(20, 20, Rgb([255, 255, 255]));
        for y in 0..20 {
            image.put_pixel(10, y, Rgb([0, 0, 0]));
        }
        let patch = fill_flood(&mut image, 0, 0, "#ff0000", 10).unwrap();
        assert_eq!(image.get_pixel(0, 0), &Rgb([255, 0, 0]));
        assert_eq!(image.get_pixel(9, 9), &Rgb([255, 0, 0]));
        assert_eq!(image.get_pixel(10, 9), &Rgb([0, 0, 0]));
        assert_eq!(image.get_pixel(11, 9), &Rgb([255, 255, 255]));
        assert!(patch.after.width() > 0);
    }

    #[test]
    fn flood_fill_respects_tolerance() {
        let mut image = RgbImage::from_pixel(10, 10, Rgb([100, 100, 100]));
        image.put_pixel(5, 5, Rgb([110, 110, 110]));
        fill_flood(&mut image, 0, 0, "#0000ff", 5).unwrap();
        assert_eq!(image.get_pixel(5, 5), &Rgb([110, 110, 110]));

        let mut tolerant = RgbImage::from_pixel(10, 10, Rgb([100, 100, 100]));
        tolerant.put_pixel(5, 5, Rgb([110, 110, 110]));
        fill_flood(&mut tolerant, 0, 0, "#00ff00", 20).unwrap();
        assert_eq!(tolerant.get_pixel(5, 5), &Rgb([0, 255, 0]));
    }

    #[test]
    fn magic_wand_selects_exact_colour() {
        let mut image = RgbImage::from_pixel(4, 4, Rgb([0, 0, 200]));
        for y in 0..2 {
            for x in 0..2 {
                image.put_pixel(x, y, Rgb([200, 0, 0]));
            }
        }
        let mask = magic_wand(
            &image,
            &MagicWand {
                seed: (0, 0),
                tolerance: 0,
                contiguous: true,
            },
        )
        .unwrap();
        assert_eq!(mask.get(0, 0), 255);
        assert_eq!(mask.get(1, 1), 255);
        assert_eq!(mask.get(2, 2), 0);
    }

    #[test]
    fn magic_wand_respects_tolerance_on_a_gradient() {
        let mut image = RgbImage::new(3, 1);
        image.put_pixel(0, 0, Rgb([100, 100, 100]));
        image.put_pixel(1, 0, Rgb([110, 110, 110]));
        image.put_pixel(2, 0, Rgb([130, 130, 130]));
        let strict = magic_wand(
            &image,
            &MagicWand {
                seed: (0, 0),
                tolerance: 15,
                contiguous: true,
            },
        )
        .unwrap();
        assert_eq!(strict.as_slice(), &[255, 255, 0]);
        let loose = magic_wand(
            &image,
            &MagicWand {
                seed: (0, 0),
                tolerance: 40,
                contiguous: true,
            },
        )
        .unwrap();
        assert_eq!(loose.as_slice(), &[255, 255, 255]);
    }

    #[test]
    fn magic_wand_contiguous_versus_global() {
        let mut image = RgbImage::from_pixel(5, 1, Rgb([0, 0, 0]));
        image.put_pixel(0, 0, Rgb([255, 255, 255]));
        image.put_pixel(4, 0, Rgb([255, 255, 255]));
        let local = magic_wand(
            &image,
            &MagicWand {
                seed: (0, 0),
                tolerance: 0,
                contiguous: true,
            },
        )
        .unwrap();
        assert_eq!(local.as_slice(), &[255, 0, 0, 0, 0]);
        let global = magic_wand(
            &image,
            &MagicWand {
                seed: (0, 0),
                tolerance: 0,
                contiguous: false,
            },
        )
        .unwrap();
        assert_eq!(global.as_slice(), &[255, 0, 0, 0, 255]);
    }

    #[test]
    fn magic_wand_accepts_a_corner_seed_and_rejects_outside() {
        let image = RgbImage::from_pixel(2, 2, Rgb([1, 2, 3]));
        let mask = magic_wand(
            &image,
            &MagicWand {
                seed: (1, 1),
                tolerance: 0,
                contiguous: true,
            },
        )
        .unwrap();
        assert!(mask.as_slice().iter().all(|value| *value == 255));
        assert!(magic_wand(
            &image,
            &MagicWand {
                seed: (2, 0),
                tolerance: 0,
                contiguous: true,
            }
        )
        .is_err());
    }

    #[test]
    fn magic_wand_scanline_matches_naive_bfs() {
        let width = 17usize;
        let height = 13usize;
        let mut image = RgbImage::new(width as u32, height as u32);
        for y in 0..height {
            for x in 0..width {
                let value = if (x * 7 + y * 11) % 5 == 0 { 90 } else { 110 };
                image.put_pixel(x as u32, y as u32, Rgb([value, value, value]));
            }
        }
        let tolerance = 25u8;
        let seed = (3u32, 4u32);
        let actual = magic_wand(
            &image,
            &MagicWand {
                seed,
                tolerance,
                contiguous: true,
            },
        )
        .unwrap();

        // Naive 4-connected BFS, the reference implementation.
        let target = *image.get_pixel(seed.0, seed.1);
        let mut expected = vec![0u8; width * height];
        let mut visited = vec![0u8; width * height];
        let mut stack = vec![(seed.0 as i32, seed.1 as i32)];
        while let Some((x, y)) = stack.pop() {
            if x < 0 || y < 0 || x as usize >= width || y as usize >= height {
                continue;
            }
            let index = y as usize * width + x as usize;
            if visited[index] != 0 {
                continue;
            }
            let pixel = image.get_pixel(x as u32, y as u32);
            let distance = (pixel[0] as i32 - target[0] as i32)
                .abs()
                .max((pixel[1] as i32 - target[1] as i32).abs())
                .max((pixel[2] as i32 - target[2] as i32).abs());
            if distance > tolerance as i32 {
                continue;
            }
            visited[index] = 1;
            expected[index] = 255;
            stack.push((x + 1, y));
            stack.push((x - 1, y));
            stack.push((x, y + 1));
            stack.push((x, y - 1));
        }
        assert_eq!(actual.as_slice(), expected.as_slice());
    }

    #[test]
    fn magic_wand_matches_fill_flood_on_a_uniform_area() {
        let image = RgbImage::from_pixel(3, 3, Rgb([255, 255, 255]));
        let mask = magic_wand(
            &image,
            &MagicWand {
                seed: (0, 0),
                tolerance: 0,
                contiguous: true,
            },
        )
        .unwrap();
        assert!(mask.as_slice().iter().all(|value| *value == 255));
        let mut filled = image.clone();
        fill_flood(&mut filled, 0, 0, "#ff0000", 0).unwrap();
        assert!(filled.pixels().all(|pixel| *pixel == Rgb([255, 0, 0])));
    }

    #[test]
    fn text_mask_matches_naive_dilation() {
        let width = 24usize;
        let height = 20usize;
        let mut image = RgbImage::from_pixel(width as u32, height as u32, Rgb([240, 240, 240]));
        for y in 4..16 {
            for x in 5..19 {
                if (x + y) % 3 != 0 {
                    image.put_pixel(x as u32, y as u32, Rgb([20, 20, 20]));
                }
            }
        }
        let sensitivity = 22.0f32;
        let grow = 2usize;
        let actual = text_mask(&image, sensitivity, grow as u32);

        let blurred = image::imageops::blur(&image, 6.0);
        let mut mask = vec![0u8; width * height];
        for (index, mask_value) in mask.iter_mut().enumerate() {
            let offset = index * 3;
            let original = 0.299 * image.as_raw()[offset] as f32
                + 0.587 * image.as_raw()[offset + 1] as f32
                + 0.114 * image.as_raw()[offset + 2] as f32;
            let background = 0.299 * blurred.as_raw()[offset] as f32
                + 0.587 * blurred.as_raw()[offset + 1] as f32
                + 0.114 * blurred.as_raw()[offset + 2] as f32;
            if (original - background).abs() > sensitivity {
                *mask_value = 255;
            }
        }
        let mut expected = vec![0u8; width * height];
        for y in 0..height as i32 {
            for x in 0..width as i32 {
                if mask[y as usize * width + x as usize] == 0 {
                    continue;
                }
                for dy in -(grow as i32)..=grow as i32 {
                    for dx in -(grow as i32)..=grow as i32 {
                        let nx = x + dx;
                        let ny = y + dy;
                        if nx >= 0 && ny >= 0 && (nx as usize) < width && (ny as usize) < height {
                            expected[ny as usize * width + nx as usize] = 255;
                        }
                    }
                }
            }
        }
        assert_eq!(
            actual, expected,
            "two-pass dilation must match the naive one"
        );
    }

    #[test]
    fn inpaint_uses_known_pixels_at_the_mask_boundary() {
        let mut image = RgbImage::from_pixel(8, 8, Rgb([255, 255, 255]));
        for y in 0..8 {
            for x in 0..4 {
                image.put_pixel(x, y, Rgb([200, 0, 0]));
            }
        }
        let mut mask = vec![0u8; 64];
        for y in 0..8 {
            for x in 4..8 {
                mask[y * 8 + x] = 255;
            }
        }
        let filled = inpaint_patch(&image, &mask, "telea");
        // Known pixels must not be modified.
        assert_eq!(filled.get_pixel(0, 0), &Rgb([200, 0, 0]));
        // The first unknown column is seeded from the known red half, not left
        // white: this fails if the diffusion skips known neighbours.
        let boundary = filled.get_pixel(4, 4);
        assert!(
            boundary[0] > boundary[2] + 20,
            "known red must influence the unknown boundary, got {boundary:?}"
        );
    }

    #[test]
    fn stamp_stroke_copies_from_the_offset_source() {
        let mut image = RgbImage::new(40, 40);
        for y in 0..40 {
            for x in 0..40 {
                image.put_pixel(
                    x,
                    y,
                    if x < 20 {
                        Rgb([200, 0, 0])
                    } else {
                        Rgb([0, 0, 200])
                    },
                );
            }
        }
        let patch = stamp_stroke(&mut image, &[[10.0, 10.0]], [30.0, 10.0], 8.0).unwrap();
        // bbox around (10,10) with radius 4 + 2 → x0/y0 = 4, so the centre is
        // at (6,6) inside the patch.
        let centre = patch.after.get_pixel(6, 6);
        assert!(centre[2] > 150, "centre should come from the blue source");
        assert!(centre[0] < 80);
        assert_eq!(image.get_pixel(10, 10)[2], centre[2]);
    }
    #[test]
    fn protect_border_ink_restores_the_outline_and_cleans_glyphs() {
        let (w, h) = (120u32, 80u32);
        let mut original = RgbImage::from_pixel(w, h, Rgb([245, 245, 245]));
        // U-shaped outline touching the top border: (20,0) -> (60,40) -> (100,0).
        for step in 0..=40u32 {
            let (x, y) = (20 + step, step);
            for d in 0..3 {
                if y + d < h {
                    original.put_pixel(x, y + d, Rgb([0, 0, 0]));
                }
            }
            let (x, y) = (60 + step, 40 - step);
            for d in 0..3 {
                if y + d < h {
                    original.put_pixel(x, y + d, Rgb([0, 0, 0]));
                }
            }
        }
        // Interior glyph block, away from the border.
        for y in 55..65 {
            for x in 50..60 {
                original.put_pixel(x, y, Rgb([0, 0, 0]));
            }
        }
        let mut clean = original.clone();
        assert!(erase_text_region(&mut clean, 0, 0, w, h, "telea").is_some());
        // Make the erasure deterministic: the outline and the glyph are white.
        for y in 0..45 {
            for x in 20..103 {
                clean.put_pixel(x, y, Rgb([245, 245, 245]));
            }
        }
        for y in 55..65 {
            for x in 50..60 {
                clean.put_pixel(x, y, Rgb([245, 245, 245]));
            }
        }
        let restored = protect_border_ink(&mut clean, &original, (0, 0, w, h));
        assert!(restored > 0, "outline must be restored");
        assert!(clean.get_pixel(60, 40)[0] < 110, "outline pixel restored");
        assert!(clean.get_pixel(55, 60)[0] > 200, "glyph stays cleaned");
    }

    #[test]
    fn protect_border_ink_does_not_restore_a_small_glyph_on_the_border() {
        let (w, h) = (60u32, 60u32);
        let mut original = RgbImage::from_pixel(w, h, Rgb([245, 245, 245]));
        for y in 20..28 {
            for x in 0..8 {
                original.put_pixel(x, y, Rgb([0, 0, 0]));
            }
        }
        let mut clean = original.clone();
        for y in 20..28 {
            for x in 0..8 {
                clean.put_pixel(x, y, Rgb([245, 245, 245]));
            }
        }
        let restored = protect_border_ink(&mut clean, &original, (0, 0, w, h));
        assert_eq!(restored, 0);
        assert!(clean.get_pixel(2, 22)[0] > 200, "small glyph is cleaned");
    }

    #[test]
    fn protect_border_ink_restores_a_large_artwork_patch() {
        let (w, h) = (60u32, 60u32);
        let mut original = RgbImage::from_pixel(w, h, Rgb([245, 245, 245]));
        for y in 0..30 {
            for x in 0..30 {
                original.put_pixel(x, y, Rgb([10, 10, 10]));
            }
        }
        let mut clean = original.clone();
        for y in 0..30 {
            for x in 0..30 {
                clean.put_pixel(x, y, Rgb([245, 245, 245]));
            }
        }
        let restored = protect_border_ink(&mut clean, &original, (0, 0, w, h));
        assert!(restored >= 900);
        assert!(clean.get_pixel(15, 15)[0] < 110);
    }
}
