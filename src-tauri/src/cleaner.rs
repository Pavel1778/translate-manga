use crate::util::{blend_pixel, crop_clamped, luma, parse_color};
use image::{Rgb, RgbImage};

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

    for stamp in stamps(points, (diameter * 0.12).max(1.0)) {
        let center_x = stamp[0].round() as i32;
        let center_y = stamp[1].round() as i32;
        for mask_y in 0..mask_size as i32 {
            for mask_x in 0..mask_size as i32 {
                let alpha = mask[(mask_y as u32 * mask_size + mask_x as u32) as usize] * opacity;
                if alpha <= 0.002 {
                    continue;
                }
                let px = center_x - mask_half + mask_x - x0 as i32;
                let py = center_y - mask_half + mask_y - y0 as i32;
                if px < 0 || py < 0 || px >= width as i32 || py >= height as i32 {
                    continue;
                }
                blend_pixel(
                    patch.get_pixel_mut(px as u32, py as u32),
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

    for stamp in stamps(points, (diameter * 0.25).max(1.0)) {
        let dest_center_x = stamp[0].round() as i32;
        let dest_center_y = stamp[1].round() as i32;
        for mask_y in 0..mask_size as i32 {
            for mask_x in 0..mask_size as i32 {
                let alpha = mask[(mask_y as u32 * mask_size + mask_x as u32) as usize];
                if alpha <= 0.002 {
                    continue;
                }
                let px = dest_center_x - mask_half + mask_x;
                let py = dest_center_y - mask_half + mask_y;
                let lx = px - x0 as i32;
                let ly = py - y0 as i32;
                if lx < 0 || ly < 0 || lx >= width as i32 || ly >= height as i32 {
                    continue;
                }
                let src_x = px + offset[0].round() as i32 - sx0 as i32;
                let src_y = py + offset[1].round() as i32 - sy0 as i32;
                if src_x < 0
                    || src_y < 0
                    || src_x >= snapshot.width() as i32
                    || src_y >= snapshot.height() as i32
                {
                    continue;
                }
                let sample = *snapshot.get_pixel(src_x as u32, src_y as u32);
                blend_pixel(
                    patch.get_pixel_mut(lx as u32, ly as u32),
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
    let (width, height) = (image.width(), image.height());
    let blurred = image::imageops::blur(image, 6.0);
    let mut mask = vec![0u8; (width * height) as usize];
    let mut count = 0usize;
    for y in 0..height {
        for x in 0..width {
            let original = image.get_pixel(x, y);
            let background = blurred.get_pixel(x, y);
            if (luma(original) - luma(background)).abs() > sensitivity {
                mask[(y * width + x) as usize] = 255;
                count += 1;
            }
        }
    }
    let total = (width * height) as f32;
    if total > 0.0 && count as f32 / total > 0.9 {
        return vec![255; (width * height) as usize];
    }
    let mut dilated = mask.clone();
    let grow = dilate.clamp(1, 6) as i32;
    for y in 0..height as i32 {
        for x in 0..width as i32 {
            if mask[(y as u32 * width + x as u32) as usize] == 0 {
                continue;
            }
            for dy in -grow..=grow {
                for dx in -grow..=grow {
                    let nx = x + dx;
                    let ny = y + dy;
                    if nx >= 0 && ny >= 0 && nx < width as i32 && ny < height as i32 {
                        dilated[(ny as u32 * width + nx as u32) as usize] = 255;
                    }
                }
            }
        }
    }
    dilated
}

/// Flat bubble interiors look worse after diffusion inpainting (a grey haze
/// remains). When the unmasked border is bright and uniform the masked pixels
/// are painted with that colour instead, which is what a white bubble needs.
fn flatten_uniform_background(patch: &mut RgbImage, mask: &[u8]) {
    let (width, height) = (patch.width() as usize, patch.height() as usize);
    let mut sum = [0f64; 3];
    let mut count = 0f64;
    for y in 0..height {
        for x in 0..width {
            if mask.get(y * width + x).copied().unwrap_or(0) != 0 {
                continue;
            }
            let pixel = patch.get_pixel(x as u32, y as u32);
            for channel in 0..3 {
                sum[channel] += pixel[channel] as f64;
            }
            count += 1.0;
        }
    }
    if count < 10.0 {
        return;
    }
    let mean = [
        (sum[0] / count) as u8,
        (sum[1] / count) as u8,
        (sum[2] / count) as u8,
    ];
    let mean_luma = 0.299 * mean[0] as f64 + 0.587 * mean[1] as f64 + 0.114 * mean[2] as f64;
    if mean_luma < 205.0 {
        return;
    }
    for y in 0..height {
        for x in 0..width {
            if mask.get(y * width + x).copied().unwrap_or(0) == 0 {
                continue;
            }
            patch.put_pixel(x as u32, y as u32, Rgb(mean));
        }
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
    let mut known_count = 0usize;
    for y in 0..height {
        for x in 0..width {
            let index = y * width + x;
            let pixel = image.get_pixel(x as u32, y as u32);
            buffer[index * 3] = pixel[0] as f32;
            buffer[index * 3 + 1] = pixel[1] as f32;
            buffer[index * 3 + 2] = pixel[2] as f32;
            known[index] = mask.get(index).copied().unwrap_or(0) == 0;
            if known[index] {
                known_count += 1;
            }
        }
    }

    if known_count == 0 {
        let mut output = RgbImage::new(width as u32, height as u32);
        for pixel in output.pixels_mut() {
            *pixel = Rgb([238, 238, 238]);
        }
        return output;
    }

    fill_pyramid(&mut buffer, &mut known, width, height, 0);

    let iterations = if method == "ns" { 90 } else { 45 };
    for _ in 0..iterations {
        for y in 0..height {
            for x in 0..width {
                let index = y * width + x;
                if known[index] {
                    continue;
                }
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
    }

    let mut output = RgbImage::new(width as u32, height as u32);
    for y in 0..height {
        for x in 0..width {
            let index = y * width + x;
            output.put_pixel(
                x as u32,
                y as u32,
                Rgb([
                    buffer[index * 3].round().clamp(0.0, 255.0) as u8,
                    buffer[index * 3 + 1].round().clamp(0.0, 255.0) as u8,
                    buffer[index * 3 + 2].round().clamp(0.0, 255.0) as u8,
                ]),
            );
        }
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
    let width = image.width();
    let height = image.height();
    let target = *image.get_pixel(x as u32, y as u32);
    let tolerance = tolerance as i32;
    let mut visited = vec![false; (width * height) as usize];
    let mut stack = vec![(x, y)];
    let mut min_x = x;
    let mut min_y = y;
    let mut max_x = x;
    let mut max_y = y;
    let mut mask = Vec::new();
    while let Some((px, py)) = stack.pop() {
        if px < 0 || py < 0 || px as u32 >= width || py as u32 >= height {
            continue;
        }
        let index = py as usize * width as usize + px as usize;
        if visited[index] {
            continue;
        }
        let pixel = image.get_pixel(px as u32, py as u32);
        let distance = (pixel[0] as i32 - target[0] as i32)
            .abs()
            .max((pixel[1] as i32 - target[1] as i32).abs())
            .max((pixel[2] as i32 - target[2] as i32).abs());
        if distance > tolerance {
            continue;
        }
        visited[index] = true;
        mask.push((px as u32, py as u32));
        min_x = min_x.min(px);
        min_y = min_y.min(py);
        max_x = max_x.max(px);
        max_y = max_y.max(py);
        stack.push((px + 1, py));
        stack.push((px - 1, py));
        stack.push((px, py + 1));
        stack.push((px, py - 1));
    }
    if mask.is_empty() {
        return None;
    }
    let patch_width = (max_x - min_x + 1) as u32;
    let patch_height = (max_y - min_y + 1) as u32;
    let before = crop_clamped(image, min_x, min_y, patch_width, patch_height);
    let mut patch = before.clone();
    let fill = parse_color(color, 255);
    for (px, py) in mask {
        blend_pixel(
            patch.get_pixel_mut(px - min_x as u32, py - min_y as u32),
            fill,
        );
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
}
