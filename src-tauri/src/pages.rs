//! Page-level image operations: crop, split, merge, rotate/flip, resize, trim.
//!
//! The document is one tall RGB strip; `PageInfo::y` marks where each source page
//! starts. Every function here keeps the strip and the page table consistent and
//! works on a single layer (the caller applies the same result to both layers).

use crate::stitcher::PageInfo;
use image::imageops::FilterType;
use image::{Rgb, RgbImage};

const WHITE: Rgb<u8> = Rgb([255, 255, 255]);
const MAX_PIXELS: u64 = 600_000_000;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SplitAxis {
    /// Cut across the page: top part above the line, bottom part below it.
    Horizontal,
    /// Cut down the page: left part before the line, right part after it.
    Vertical,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MergeAxis {
    Vertical,
    Horizontal,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PageTransform {
    Rotate90,
    Rotate180,
    Rotate270,
    FlipHorizontal,
    FlipVertical,
    Trim(u8),
    Resize(u32, u32),
}

fn check_size(width: u32, height: u32) -> Result<(), String> {
    if width == 0 || height == 0 {
        return Err("Размер изображения не может быть нулевым".into());
    }
    if width as u64 * height as u64 > MAX_PIXELS {
        return Err("Слишком большое изображение для этой операции".into());
    }
    Ok(())
}

fn clamp(value: u32, max: u32) -> u32 {
    value.min(max)
}

/// A page can be narrower than the strip (e.g. after a transform that fits it to
/// the document width). It is always stored left-aligned at x = 0.
fn page_region(image: &RgbImage, info: &PageInfo) -> RgbImage {
    let top = info.y.min(image.height());
    let height = info.height.min(image.height() - top).max(1);
    image::imageops::crop_imm(image, 0, top, image.width(), height).to_image()
}

fn page_bounds(image: &RgbImage, info: &PageInfo) -> (u32, u32) {
    let top = info.y.min(image.height());
    let bottom = (info.y + info.height).min(image.height()).max(top);
    (top, bottom)
}

/// Center an image on a white canvas of the strip width.
fn fit_width(image: RgbImage, width: u32) -> RgbImage {
    if image.width() == width {
        return image;
    }
    let height = ((image.height() as f64) * (width as f64) / (image.width().max(1) as f64))
        .round()
        .max(1.0) as u32;
    let resized = image::imageops::resize(&image, width, height, FilterType::Lanczos3);
    resized
}

/// Place an image inside a white canvas of `width`, centered horizontally.
fn center_in_width(image: RgbImage, width: u32) -> RgbImage {
    if image.width() == width {
        return image;
    }
    if image.width() > width {
        return fit_width(image, width);
    }
    let mut canvas = RgbImage::from_pixel(width, image.height(), WHITE);
    let x = ((width - image.width()) / 2) as i64;
    image::imageops::replace(&mut canvas, &image, x, 0);
    canvas
}

fn stack_vertical(parts: &[RgbImage], gap: u32, width: u32) -> RgbImage {
    let height = parts.iter().map(|part| part.height()).sum::<u32>()
        + gap * parts.len().saturating_sub(1) as u32;
    let mut canvas = RgbImage::from_pixel(width, height.max(1), WHITE);
    let mut offset = 0i64;
    for part in parts {
        image::imageops::replace(&mut canvas, part, 0, offset);
        offset += part.height() as i64 + gap as i64;
    }
    canvas
}

fn stack_horizontal(parts: &[RgbImage], gap: u32) -> RgbImage {
    let width = parts.iter().map(|part| part.width()).sum::<u32>()
        + gap * parts.len().saturating_sub(1) as u32;
    let height = parts.iter().map(|part| part.height()).max().unwrap_or(1);
    let mut canvas = RgbImage::from_pixel(width.max(1), height.max(1), WHITE);
    let mut offset = 0i64;
    for part in parts {
        image::imageops::replace(&mut canvas, part, offset, 0);
        offset += part.width() as i64 + gap as i64;
    }
    canvas
}

fn reindex(infos: &mut [PageInfo]) {
    for (index, info) in infos.iter_mut().enumerate() {
        info.index = index;
        info.width = info.width.max(1);
        info.height = info.height.max(1);
    }
}

fn derived_name(info: &PageInfo, suffix: &str) -> String {
    let stem = info
        .name
        .rsplit_once('.')
        .map(|(base, _)| base)
        .unwrap_or(&info.name);
    format!("{stem}{suffix}")
}

fn page_info_like(info: &PageInfo, y: u32, height: u32, width: u32, name: String) -> PageInfo {
    PageInfo {
        index: 0,
        name,
        path: info.path.clone(),
        width,
        height,
        y,
        format: info.format.clone(),
        extension_mismatch: info.extension_mismatch,
    }
}

fn fallback_page(image: &RgbImage) -> Vec<PageInfo> {
    vec![PageInfo {
        index: 0,
        name: "Страница 1".into(),
        path: String::new(),
        width: image.width(),
        height: image.height(),
        y: 0,
        format: "png".into(),
        extension_mismatch: false,
    }]
}

/// Crop an arbitrary rectangle of the strip. Pages that fall outside are dropped,
/// partially covered pages are trimmed.
pub fn crop_region(
    image: &RgbImage,
    infos: &[PageInfo],
    x: u32,
    y: u32,
    w: u32,
    h: u32,
) -> Result<(RgbImage, Vec<PageInfo>), String> {
    let x = clamp(x, image.width().saturating_sub(1));
    let y = clamp(y, image.height().saturating_sub(1));
    let w = clamp(w, image.width() - x);
    let h = clamp(h, image.height() - y);
    check_size(w, h)?;
    let cropped = image::imageops::crop_imm(image, x, y, w, h).to_image();
    let mut result: Vec<PageInfo> = infos
        .iter()
        .filter_map(|info| {
            let (top, bottom) = page_bounds(image, info);
            let inter_top = top.max(y);
            let inter_bottom = bottom.min(y + h);
            if inter_bottom <= inter_top {
                return None;
            }
            Some(page_info_like(
                info,
                inter_top - y,
                inter_bottom - inter_top,
                w,
                info.name.clone(),
            ))
        })
        .collect();
    if result.is_empty() {
        result = fallback_page(&cropped);
    }
    reindex(&mut result);
    Ok((cropped, result))
}

/// Crop a single page; other pages keep their pixels and reading order.
pub fn crop_page(
    image: &RgbImage,
    infos: &[PageInfo],
    index: usize,
    x: u32,
    y: u32,
    w: u32,
    h: u32,
) -> Result<(RgbImage, Vec<PageInfo>), String> {
    let info = infos
        .get(index)
        .ok_or_else(|| "Страница не найдена".to_string())?
        .clone();
    let (top, bottom) = page_bounds(image, &info);
    let page = page_region(image, &info);
    let x = x.min(page.width().saturating_sub(1));
    let y = y.min(page.height().saturating_sub(1));
    let w = w.min(page.width() - x).max(1);
    let h = h.min(page.height() - y).max(1);
    check_size(w, h)?;
    let cropped = image::imageops::crop_imm(&page, x, y, w, h).to_image();

    let mut parts: Vec<RgbImage> = Vec::new();
    if top > 0 {
        parts.push(image::imageops::crop_imm(image, 0, 0, image.width(), top).to_image());
    }
    parts.push(cropped.clone());
    if bottom < image.height() {
        parts.push(
            image::imageops::crop_imm(image, 0, bottom, image.width(), image.height() - bottom)
                .to_image(),
        );
    }
    let output = stack_vertical(&parts, 0, image.width());

    let mut new_infos: Vec<PageInfo> = infos[..index].to_vec();
    new_infos.push(page_info_like(&info, top, h, w, info.name.clone()));
    let offset = top + h;
    for next in &infos[index + 1..] {
        let (n_top, n_bottom) = page_bounds(image, next);
        new_infos.push(page_info_like(
            next,
            offset + (n_top - bottom),
            n_bottom - n_top,
            next.width,
            next.name.clone(),
        ));
    }
    reindex(&mut new_infos);
    Ok((output, new_infos))
}

/// Split one page into two. `position` is relative to the page top (horizontal
/// cut) or left edge (vertical cut).
pub fn split_page(
    image: &RgbImage,
    infos: &[PageInfo],
    index: usize,
    axis: SplitAxis,
    position: u32,
    gap: u32,
) -> Result<(RgbImage, Vec<PageInfo>), String> {
    let info = infos
        .get(index)
        .ok_or_else(|| "Страница не найдена".to_string())?
        .clone();
    let (top, bottom) = page_bounds(image, &info);
    let page = page_region(image, &info);
    let width = image.width();
    let (first, second) = match axis {
        SplitAxis::Horizontal => {
            if position == 0 || position >= page.height() {
                return Err("Линия разреза должна проходить внутри страницы".into());
            }
            (
                image::imageops::crop_imm(&page, 0, 0, page.width(), position).to_image(),
                image::imageops::crop_imm(
                    &page,
                    0,
                    position,
                    page.width(),
                    page.height() - position,
                )
                .to_image(),
            )
        }
        SplitAxis::Vertical => {
            if position == 0 || position >= page.width() {
                return Err("Линия разреза должна проходить внутри страницы".into());
            }
            let left = image::imageops::crop_imm(&page, 0, 0, position, page.height()).to_image();
            let right = image::imageops::crop_imm(
                &page,
                position,
                0,
                page.width() - position,
                page.height(),
            )
            .to_image();
            (fit_width(left, width), fit_width(right, width))
        }
    };

    let mut canvas_parts: Vec<RgbImage> = Vec::new();
    let mut new_infos: Vec<PageInfo> = Vec::new();
    let mut offset = 0u32;

    for previous in &infos[..index] {
        let (p_top, p_bottom) = page_bounds(image, previous);
        canvas_parts
            .push(image::imageops::crop_imm(image, 0, p_top, width, p_bottom - p_top).to_image());
        new_infos.push(page_info_like(
            previous,
            offset,
            p_bottom - p_top,
            width,
            previous.name.clone(),
        ));
        offset += p_bottom - p_top;
    }
    if gap > 0 && !canvas_parts.is_empty() {
        canvas_parts.push(RgbImage::from_pixel(width, gap, WHITE));
        offset += gap;
    }
    for (part_index, part) in [&first, &second].into_iter().enumerate() {
        canvas_parts.push(part.clone());
        new_infos.push(page_info_like(
            &info,
            offset,
            part.height(),
            width,
            derived_name(&info, &format!("_{}", part_index + 1)),
        ));
        offset += part.height();
        if part_index == 0 && gap > 0 {
            canvas_parts.push(RgbImage::from_pixel(width, gap, WHITE));
            offset += gap;
        }
    }
    for next in &infos[index + 1..] {
        let (n_top, n_bottom) = page_bounds(image, next);
        canvas_parts
            .push(image::imageops::crop_imm(image, 0, n_top, width, n_bottom - n_top).to_image());
        new_infos.push(page_info_like(
            next,
            offset,
            n_bottom - n_top,
            width,
            next.name.clone(),
        ));
        offset += n_bottom - n_top;
    }
    let _ = (top, bottom);
    let output = stack_vertical(&canvas_parts, 0, width);
    reindex(&mut new_infos);
    Ok((output, new_infos))
}

/// Split a page along an arbitrary line (page-relative coordinates). Each side is
/// cut out, trimmed to its content and stacked as a separate page.
pub fn split_page_line(
    image: &RgbImage,
    infos: &[PageInfo],
    index: usize,
    x1: i32,
    y1: i32,
    x2: i32,
    y2: i32,
    gap: u32,
) -> Result<(RgbImage, Vec<PageInfo>), String> {
    let info = infos
        .get(index)
        .ok_or_else(|| "Страница не найдена".to_string())?
        .clone();
    let page = page_region(image, &info);
    let width = image.width();
    let (dx, dy) = ((x2 - x1) as f64, (y2 - y1) as f64);
    if dx.abs() < 0.001 && dy.abs() < 0.001 {
        return Err("Задайте две разные точки линии разреза".into());
    }
    let mut first = RgbImage::from_pixel(page.width(), page.height(), WHITE);
    let mut second = RgbImage::from_pixel(page.width(), page.height(), WHITE);
    let mut first_count = 0u32;
    let mut second_count = 0u32;
    for (x, y, pixel) in page.enumerate_pixels() {
        let cross = dx * (y as f64 - y1 as f64) - dy * (x as f64 - x1 as f64);
        if cross >= 0.0 {
            first.put_pixel(x, y, *pixel);
            first_count += 1;
        } else {
            second.put_pixel(x, y, *pixel);
            second_count += 1;
        }
    }
    if first_count == 0 || second_count == 0 {
        return Err("Линия разреза не делит страницу на две части".into());
    }
    let first = trim_white(&first, 8).unwrap_or(first);
    let second = trim_white(&second, 8).unwrap_or(second);
    let first = fit_width(first, width);
    let second = fit_width(second, width);

    let mut parts: Vec<RgbImage> = Vec::new();
    let mut new_infos: Vec<PageInfo> = Vec::new();
    let mut offset = 0u32;
    for previous in &infos[..index] {
        let (p_top, p_bottom) = page_bounds(image, previous);
        parts.push(image::imageops::crop_imm(image, 0, p_top, width, p_bottom - p_top).to_image());
        new_infos.push(page_info_like(
            previous,
            offset,
            p_bottom - p_top,
            width,
            previous.name.clone(),
        ));
        offset += p_bottom - p_top;
    }
    for (part_index, part) in [&first, &second].into_iter().enumerate() {
        parts.push(part.clone());
        new_infos.push(page_info_like(
            &info,
            offset,
            part.height(),
            width,
            derived_name(&info, &format!("_{}", part_index + 1)),
        ));
        offset += part.height();
        if part_index == 0 && gap > 0 {
            parts.push(RgbImage::from_pixel(width, gap, WHITE));
            offset += gap;
        }
    }
    for next in &infos[index + 1..] {
        let (n_top, n_bottom) = page_bounds(image, next);
        parts.push(image::imageops::crop_imm(image, 0, n_top, width, n_bottom - n_top).to_image());
        new_infos.push(page_info_like(
            next,
            offset,
            n_bottom - n_top,
            width,
            next.name.clone(),
        ));
        offset += n_bottom - n_top;
    }
    let output = stack_vertical(&parts, 0, width);
    reindex(&mut new_infos);
    Ok((output, new_infos))
}

/// Merge a run of consecutive pages into one. Non-consecutive indices are rejected
/// instead of silently dropping the pages in between.
pub fn merge_pages(
    image: &RgbImage,
    infos: &[PageInfo],
    indices: &[usize],
    gap: u32,
    axis: MergeAxis,
) -> Result<(RgbImage, Vec<PageInfo>), String> {
    let mut sorted: Vec<usize> = indices.to_vec();
    sorted.sort_unstable();
    sorted.dedup();
    if sorted.len() < 2 {
        return Err("Для объединения нужно выбрать минимум две страницы".into());
    }
    if sorted.last().copied().unwrap_or(0) >= infos.len() {
        return Err("Страница не найдена".into());
    }
    for pair in sorted.windows(2) {
        if pair[1] != pair[0] + 1 {
            return Err(
                "Объединять можно только соседние страницы. Сначала переместите их рядом.".into(),
            );
        }
    }
    let first = sorted[0];
    let last = *sorted.last().unwrap();
    let width = image.width();
    let pages: Vec<RgbImage> = infos[first..=last]
        .iter()
        .map(|info| page_region(image, info))
        .collect();
    let merged = match axis {
        MergeAxis::Vertical => stack_vertical(&pages, gap, width),
        MergeAxis::Horizontal => {
            let joined = stack_horizontal(&pages, gap);
            center_in_width(joined, width)
        }
    };

    let span_top = infos[first].y.min(image.height());
    let span_bottom = (infos[last].y + infos[last].height).min(image.height());
    let mut parts: Vec<RgbImage> = Vec::new();
    let mut new_infos: Vec<PageInfo> = Vec::new();

    if span_top > 0 {
        parts.push(image::imageops::crop_imm(image, 0, 0, width, span_top).to_image());
    }
    for previous in &infos[..first] {
        let (p_top, p_bottom) = page_bounds(image, previous);
        new_infos.push(page_info_like(
            previous,
            p_top,
            p_bottom - p_top,
            width,
            previous.name.clone(),
        ));
    }
    parts.push(merged.clone());
    new_infos.push(page_info_like(
        &infos[first],
        span_top,
        merged.height(),
        width,
        derived_name(&infos[first], "_merged"),
    ));
    let offset = span_top + merged.height();
    if span_bottom < image.height() {
        parts.push(
            image::imageops::crop_imm(image, 0, span_bottom, width, image.height() - span_bottom)
                .to_image(),
        );
    }
    for next in &infos[last + 1..] {
        let (n_top, n_bottom) = page_bounds(image, next);
        new_infos.push(page_info_like(
            next,
            offset + (n_top - span_bottom),
            n_bottom - n_top,
            width,
            next.name.clone(),
        ));
    }
    let output = stack_vertical(&parts, 0, width);
    reindex(&mut new_infos);
    Ok((output, new_infos))
}

fn rotate_to_width(page: RgbImage, width: u32, degrees: u32) -> RgbImage {
    let rotated = match degrees {
        90 => image::imageops::rotate90(&page),
        180 => image::imageops::rotate180(&page),
        _ => image::imageops::rotate270(&page),
    };
    if degrees == 180 {
        center_in_width(rotated, width)
    } else {
        fit_width(rotated, width)
    }
}

/// Apply a geometric transform to one page. The strip width never changes; pages
/// narrower than the strip are centered on white.
pub fn transform_page(
    image: &RgbImage,
    infos: &[PageInfo],
    index: usize,
    op: PageTransform,
) -> Result<(RgbImage, Vec<PageInfo>), String> {
    let info = infos
        .get(index)
        .ok_or_else(|| "Страница не найдена".to_string())?
        .clone();
    let (top, bottom) = page_bounds(image, &info);
    let page = page_region(image, &info);
    let width = image.width();
    let transformed = match op {
        PageTransform::Rotate90 => rotate_to_width(page, width, 90),
        PageTransform::Rotate180 => rotate_to_width(page, width, 180),
        PageTransform::Rotate270 => rotate_to_width(page, width, 270),
        PageTransform::FlipHorizontal => {
            center_in_width(image::imageops::flip_horizontal(&page), width)
        }
        PageTransform::FlipVertical => {
            center_in_width(image::imageops::flip_vertical(&page), width)
        }
        PageTransform::Trim(threshold) => {
            let trimmed = trim_white(&page, threshold).unwrap_or(page);
            center_in_width(trimmed, width)
        }
        PageTransform::Resize(new_width, new_height) => {
            let (w, h) = (new_width.max(1), new_height.max(1));
            check_size(w, h)?;
            let resized = image::imageops::resize(&page, w, h, FilterType::Lanczos3);
            center_in_width(resized, width)
        }
    };

    let mut parts: Vec<RgbImage> = Vec::new();
    let mut new_infos: Vec<PageInfo> = Vec::new();
    if top > 0 {
        parts.push(image::imageops::crop_imm(image, 0, 0, width, top).to_image());
    }
    for previous in &infos[..index] {
        let (p_top, p_bottom) = page_bounds(image, previous);
        new_infos.push(page_info_like(
            previous,
            p_top,
            p_bottom - p_top,
            width,
            previous.name.clone(),
        ));
    }
    let transformed_height = transformed.height();
    parts.push(transformed);
    new_infos.push(page_info_like(
        &info,
        top,
        transformed_height,
        width,
        info.name.clone(),
    ));
    let offset = top + transformed_height;
    if bottom < image.height() {
        parts.push(
            image::imageops::crop_imm(image, 0, bottom, width, image.height() - bottom).to_image(),
        );
    }
    for next in &infos[index + 1..] {
        let (n_top, n_bottom) = page_bounds(image, next);
        new_infos.push(page_info_like(
            next,
            offset + (n_top - bottom),
            n_bottom - n_top,
            width,
            next.name.clone(),
        ));
    }
    let output = stack_vertical(&parts, 0, width);
    reindex(&mut new_infos);
    Ok((output, new_infos))
}

/// Delete a horizontal band and split pages that cross it.
pub fn remove_band(
    image: &RgbImage,
    infos: &[PageInfo],
    y0: u32,
    y1: u32,
) -> Result<(RgbImage, Vec<PageInfo>), String> {
    let y0 = y0.min(image.height());
    let y1 = y1.min(image.height());
    if y0 >= y1 {
        return Err("Полоса для удаления пустая".into());
    }
    if y1 - y0 >= image.height() {
        return Err("Нельзя удалить всю ленту целиком".into());
    }
    let width = image.width();
    let mut parts: Vec<RgbImage> = Vec::new();
    if y0 > 0 {
        parts.push(image::imageops::crop_imm(image, 0, 0, width, y0).to_image());
    }
    if y1 < image.height() {
        parts.push(image::imageops::crop_imm(image, 0, y1, width, image.height() - y1).to_image());
    }
    let output = stack_vertical(&parts, 0, width);
    let shift = y1 - y0;
    let mut new_infos: Vec<PageInfo> = Vec::new();
    for info in infos {
        let (top, bottom) = page_bounds(image, info);
        if bottom <= y0 {
            new_infos.push(page_info_like(
                info,
                top,
                bottom - top,
                width,
                info.name.clone(),
            ));
        } else if top >= y1 {
            new_infos.push(page_info_like(
                info,
                top - shift,
                bottom - top,
                width,
                info.name.clone(),
            ));
        } else {
            // The page crosses the removed band: keep both surviving fragments.
            if top < y0 {
                new_infos.push(page_info_like(
                    info,
                    top,
                    y0 - top,
                    width,
                    derived_name(info, "_1"),
                ));
            }
            if bottom > y1 {
                new_infos.push(page_info_like(
                    info,
                    y0,
                    bottom - y1,
                    width,
                    derived_name(info, "_2"),
                ));
            }
        }
    }
    if new_infos.is_empty() {
        new_infos = fallback_page(&output);
    }
    reindex(&mut new_infos);
    Ok((output, new_infos))
}

/// Delete a page and close the gap.
pub fn delete_page(
    image: &RgbImage,
    infos: &[PageInfo],
    index: usize,
) -> Result<(RgbImage, Vec<PageInfo>), String> {
    if index >= infos.len() {
        return Err("Страница не найдена".into());
    }
    if infos.len() == 1 {
        return Err("Нельзя удалить единственную страницу".into());
    }
    let (top, bottom) = page_bounds(image, &infos[index]);
    let width = image.width();
    let mut parts: Vec<RgbImage> = Vec::new();
    if top > 0 {
        parts.push(image::imageops::crop_imm(image, 0, 0, width, top).to_image());
    }
    if bottom < image.height() {
        parts.push(
            image::imageops::crop_imm(image, 0, bottom, width, image.height() - bottom).to_image(),
        );
    }
    let output = stack_vertical(&parts, 0, width);
    let mut new_infos: Vec<PageInfo> = infos
        .iter()
        .enumerate()
        .filter(|(position, _)| *position != index)
        .map(|(position, info)| {
            let mut next = info.clone();
            if position > index {
                next.y = next.y.saturating_sub(bottom - top);
            }
            next.width = width;
            next
        })
        .collect();
    reindex(&mut new_infos);
    Ok((output, new_infos))
}

/// Move a page to another position in the reading order.
pub fn move_page(
    image: &RgbImage,
    infos: &[PageInfo],
    from: usize,
    to: usize,
) -> Result<(RgbImage, Vec<PageInfo>), String> {
    if from >= infos.len() || to >= infos.len() {
        return Err("Страница не найдена".into());
    }
    if from == to {
        return Ok((image.clone(), infos.to_vec()));
    }
    let mut order: Vec<usize> = (0..infos.len()).collect();
    let moved = order.remove(from);
    order.insert(to, moved);
    let width = image.width();
    let mut parts: Vec<RgbImage> = Vec::new();
    let mut new_infos: Vec<PageInfo> = Vec::new();
    let mut offset = 0u32;
    for position in order {
        let info = &infos[position];
        let (top, bottom) = page_bounds(image, info);
        parts.push(image::imageops::crop_imm(image, 0, top, width, bottom - top).to_image());
        new_infos.push(page_info_like(
            info,
            offset,
            bottom - top,
            width,
            info.name.clone(),
        ));
        offset += bottom - top;
    }
    let output = stack_vertical(&parts, 0, width);
    reindex(&mut new_infos);
    Ok((output, new_infos))
}

/// Scale the whole strip (and the page table) to new pixel dimensions.
pub fn resize_document(
    image: &RgbImage,
    infos: &[PageInfo],
    width: u32,
    height: u32,
) -> Result<(RgbImage, Vec<PageInfo>), String> {
    check_size(width, height)?;
    let resized = image::imageops::resize(image, width, height, FilterType::Lanczos3);
    let factor_y = height as f64 / image.height().max(1) as f64;
    let mut new_infos: Vec<PageInfo> = infos
        .iter()
        .map(|info| {
            let y = (info.y as f64 * factor_y).round() as u32;
            let h = ((info.height as f64 * factor_y).round() as u32).max(1);
            page_info_like(
                info,
                y.min(height.saturating_sub(1)),
                h,
                width,
                info.name.clone(),
            )
        })
        .collect();
    if new_infos.is_empty() {
        new_infos = fallback_page(&resized);
    }
    reindex(&mut new_infos);
    Ok((resized, new_infos))
}

/// Bounding box of non-white content with a safety margin.
pub fn content_bounds(image: &RgbImage, threshold: u8) -> Option<(u32, u32, u32, u32)> {
    let mut min_x = image.width();
    let mut min_y = image.height();
    let mut max_x = 0u32;
    let mut max_y = 0u32;
    let mut found = false;
    for (x, y, pixel) in image.enumerate_pixels() {
        let distance = 255u8
            .saturating_sub(pixel[0])
            .max(255u8.saturating_sub(pixel[1]))
            .max(255u8.saturating_sub(pixel[2]));
        if distance > threshold {
            found = true;
            min_x = min_x.min(x);
            min_y = min_y.min(y);
            max_x = max_x.max(x);
            max_y = max_y.max(y);
        }
    }
    if !found {
        return None;
    }
    let margin = 2;
    let x = min_x.saturating_sub(margin);
    let y = min_y.saturating_sub(margin);
    let right = (max_x + margin + 1).min(image.width());
    let bottom = (max_y + margin + 1).min(image.height());
    Some((x, y, right - x, bottom - y))
}

fn trim_white(image: &RgbImage, threshold: u8) -> Option<RgbImage> {
    let (x, y, w, h) = content_bounds(image, threshold)?;
    Some(image::imageops::crop_imm(image, x, y, w, h).to_image())
}

#[cfg(test)]
mod tests {
    use super::*;
    use image::Rgb;

    fn strip() -> (RgbImage, Vec<PageInfo>) {
        // Two 20x30 pages stacked vertically, each with a distinct colour.
        let mut image = RgbImage::new(20, 60);
        for y in 0..60 {
            for x in 0..20 {
                let color = if y < 30 {
                    Rgb([10, 20, 30])
                } else {
                    Rgb([200, 210, 220])
                };
                image.put_pixel(x, y, color);
            }
        }
        let infos = vec![
            PageInfo {
                index: 0,
                name: "p1.png".into(),
                path: "p1.png".into(),
                width: 20,
                height: 30,
                y: 0,
                format: "png".into(),
                extension_mismatch: false,
            },
            PageInfo {
                index: 1,
                name: "p2.png".into(),
                path: "p2.png".into(),
                width: 20,
                height: 30,
                y: 30,
                format: "png".into(),
                extension_mismatch: false,
            },
        ];
        (image, infos)
    }

    #[test]
    fn crop_region_updates_page_offsets() {
        let (image, infos) = strip();
        let (out, pages) = crop_region(&image, &infos, 0, 10, 20, 40).unwrap();
        assert_eq!(out.dimensions(), (20, 40));
        assert_eq!(pages.len(), 2);
        assert_eq!(pages[0].y, 0);
        assert_eq!(pages[0].height, 20);
        assert_eq!(pages[1].y, 20);
        assert_eq!(pages[1].height, 20);
    }

    #[test]
    fn crop_drops_pages_outside() {
        let (image, infos) = strip();
        let (out, pages) = crop_region(&image, &infos, 0, 0, 20, 30).unwrap();
        assert_eq!(out.height(), 30);
        assert_eq!(pages.len(), 1);
        assert_eq!(pages[0].index, 0);
    }

    #[test]
    fn split_horizontal_makes_two_pages() {
        let (image, infos) = strip();
        let (out, pages) = split_page(&image, &infos, 0, SplitAxis::Horizontal, 15, 0).unwrap();
        assert_eq!(out.height(), 60);
        assert_eq!(pages.len(), 3);
        assert_eq!(pages[0].height, 15);
        assert_eq!(pages[1].height, 15);
        assert_eq!(pages[2].y, 30);
        assert_eq!(pages[2].index, 2);
    }

    #[test]
    fn split_horizontal_with_gap_shifts_later_pages() {
        let (image, infos) = strip();
        let (out, pages) = split_page(&image, &infos, 0, SplitAxis::Horizontal, 10, 4).unwrap();
        assert_eq!(out.height(), 64);
        assert_eq!(pages[2].y, 34);
    }

    #[test]
    fn split_vertical_stacks_halves() {
        let (image, infos) = strip();
        let (out, pages) = split_page(&image, &infos, 0, SplitAxis::Vertical, 10, 0).unwrap();
        assert_eq!(pages.len(), 3);
        assert_eq!(out.width(), 20);
        // Each half is scaled to the strip width, so it doubles in height.
        assert_eq!(pages[0].height, 60);
        assert_eq!(pages[1].height, 60);
        assert_eq!(pages[2].y, 120);
    }

    #[test]
    fn split_line_rejects_degenerate_line() {
        let (image, infos) = strip();
        assert!(split_page_line(&image, &infos, 0, 5, 5, 5, 5, 0).is_err());
    }

    #[test]
    fn merge_consecutive_pages() {
        let (image, infos) = strip();
        let (out, pages) = merge_pages(&image, &infos, &[0, 1], 6, MergeAxis::Vertical).unwrap();
        assert_eq!(out.height(), 66);
        assert_eq!(pages.len(), 1);
        assert_eq!(pages[0].height, 66);
        assert_eq!(pages[0].y, 0);
    }

    #[test]
    fn merge_rejects_non_consecutive() {
        let (image, infos) = strip();
        assert!(merge_pages(&image, &infos, &[0, 2], 0, MergeAxis::Vertical).is_err());
    }

    #[test]
    fn rotate_180_keeps_dimensions() {
        let (image, infos) = strip();
        let (out, pages) = transform_page(&image, &infos, 0, PageTransform::Rotate180).unwrap();
        assert_eq!(out.height(), 60);
        assert_eq!(pages[0].height, 30);
    }

    #[test]
    fn flip_horizontal_changes_pixels() {
        let mut image = RgbImage::new(4, 2);
        image.put_pixel(0, 0, Rgb([255, 0, 0]));
        image.put_pixel(3, 0, Rgb([0, 0, 255]));
        let infos = vec![PageInfo {
            index: 0,
            name: "a.png".into(),
            path: String::new(),
            width: 4,
            height: 2,
            y: 0,
            format: "png".into(),
            extension_mismatch: false,
        }];
        let (out, _) = transform_page(&image, &infos, 0, PageTransform::FlipHorizontal).unwrap();
        assert_eq!(out.get_pixel(0, 0), &Rgb([0, 0, 255]));
        assert_eq!(out.get_pixel(3, 0), &Rgb([255, 0, 0]));
    }

    #[test]
    fn trim_removes_white_margins() {
        let mut image = RgbImage::from_pixel(20, 20, WHITE);
        for y in 5..15 {
            for x in 5..15 {
                image.put_pixel(x, y, Rgb([0, 0, 0]));
            }
        }
        let infos = vec![PageInfo {
            index: 0,
            name: "a.png".into(),
            path: String::new(),
            width: 20,
            height: 20,
            y: 0,
            format: "png".into(),
            extension_mismatch: false,
        }];
        let (out, pages) = transform_page(&image, &infos, 0, PageTransform::Trim(10)).unwrap();
        assert!(out.height() < 20);
        assert!(pages[0].height < 20);
    }

    #[test]
    fn remove_band_splits_crossing_page() {
        let (image, infos) = strip();
        let (out, pages) = remove_band(&image, &infos, 10, 20).unwrap();
        assert_eq!(out.height(), 50);
        // Page 1 crosses the band: it becomes two fragments.
        assert_eq!(pages.len(), 3);
        assert_eq!(pages[0].height, 10);
        assert_eq!(pages[1].y, 10);
        assert_eq!(pages[1].height, 10);
        assert_eq!(pages[2].y, 20);
    }

    #[test]
    fn delete_page_closes_gap() {
        let (image, infos) = strip();
        let (out, pages) = delete_page(&image, &infos, 0).unwrap();
        assert_eq!(out.height(), 30);
        assert_eq!(pages.len(), 1);
        assert_eq!(pages[0].y, 0);
    }

    #[test]
    fn move_page_reorders() {
        let (image, infos) = strip();
        let (_, pages) = move_page(&image, &infos, 0, 1).unwrap();
        assert_eq!(pages[0].name, "p2.png");
        assert_eq!(pages[0].y, 0);
    }

    #[test]
    fn resize_document_scales_pages() {
        let (image, infos) = strip();
        let (out, pages) = resize_document(&image, &infos, 10, 30).unwrap();
        assert_eq!(out.dimensions(), (10, 30));
        assert_eq!(pages[0].height, 15);
        assert_eq!(pages[1].y, 15);
    }
}
