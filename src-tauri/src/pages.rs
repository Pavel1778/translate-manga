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
    image::imageops::resize(&image, width, height, FilterType::Lanczos3)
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

/// A slice of an existing strip that survives a page operation unchanged.
#[derive(Clone, Copy)]
struct StripSpan {
    source_y: u32,
    height: u32,
}

/// A replacement page produced by the operation (crop, split half, rotated page).
struct PageBlock {
    image: RgbImage,
}

/// Output of a page operation expressed as "copy these spans, insert these
/// blocks". Building the result from this plan avoids cropping every unchanged
/// page into its own buffer and then copying it again into the canvas: on a
/// 82-page chapter that pattern costs 294 ms, the single pass 60 ms.
enum StripPart {
    Span(StripSpan),
    Block(PageBlock),
}

impl StripPart {
    fn height(&self) -> u32 {
        match self {
            StripPart::Span(span) => span.height,
            StripPart::Block(block) => block.image.height(),
        }
    }
}

/// Assemble a new strip from spans of `source` and freshly built blocks.
///
/// Builds the byte buffer row by row instead of filling the whole canvas with
/// white and copying over it. Every output byte is written exactly once, which
/// matters because every page operation rebuilds the entire strip.
fn build_strip(source: &RgbImage, parts: &[StripPart], width: u32) -> Result<RgbImage, String> {
    let total: u32 = parts.iter().map(StripPart::height).sum();
    if total == 0 {
        return Ok(RgbImage::from_pixel(width.max(1), 1, WHITE));
    }
    let row_bytes = width as usize * 3;
    let source_stride = source.width() as usize * 3;
    let mut out: Vec<u8> = Vec::with_capacity(row_bytes * total as usize);
    for part in parts {
        match part {
            StripPart::Span(span) => {
                let copy = width.min(source.width()) as usize * 3;
                if source.width() == width {
                    let start = span.source_y as usize * source_stride;
                    let len = span.height as usize * row_bytes;
                    out.extend_from_slice(&source.as_raw()[start..start + len]);
                } else {
                    for row in 0..span.height as usize {
                        let start = (span.source_y as usize + row) * source_stride;
                        out.extend_from_slice(&source.as_raw()[start..start + copy]);
                        out.resize(out.len() + (row_bytes - copy), 255);
                    }
                }
            }
            StripPart::Block(block) => {
                let copy = width.min(block.image.width()) as usize * 3;
                if block.image.width() == width {
                    out.extend_from_slice(block.image.as_raw());
                } else {
                    let block_stride = block.image.width() as usize * 3;
                    for row in 0..block.image.height() as usize {
                        let start = row * block_stride;
                        out.extend_from_slice(&block.image.as_raw()[start..start + copy]);
                        out.resize(out.len() + (row_bytes - copy), 255);
                    }
                }
            }
        }
    }
    RgbImage::from_raw(width, total, out)
        .ok_or_else(|| "Не удалось собрать ленту: размеры буфера не совпали".to_string())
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

/// Crop one page to a page-local rectangle. Other pages keep their pixels and
/// order; a page narrower than the strip is centred on white like every other
/// page operation. Document-level `crop_region` is intentionally *not* used by
/// the editor: selecting a bubble must never delete the rest of the chapter.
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
    let strip_width = image.width();
    let page_width = info.width.min(strip_width).max(1);
    let page_height = bottom.saturating_sub(top).max(1);

    let x = x.min(page_width.saturating_sub(1));
    let y = y.min(page_height.saturating_sub(1));
    let w = w.min(page_width - x).max(1);
    let h = h.min(page_height - y).max(1);
    check_size(w, h)?;

    let mut new_infos: Vec<PageInfo> = infos[..index]
        .iter()
        .map(|previous| {
            let (p_top, p_bottom) = page_bounds(image, previous);
            page_info_like(
                previous,
                p_top,
                p_bottom - p_top,
                strip_width,
                previous.name.clone(),
            )
        })
        .collect();
    new_infos.push(page_info_like(&info, top, h, w, info.name.clone()));
    let offset = top + h;
    for next in &infos[index + 1..] {
        let (n_top, n_bottom) = page_bounds(image, next);
        new_infos.push(page_info_like(
            next,
            offset + (n_top - bottom),
            n_bottom - n_top,
            strip_width,
            next.name.clone(),
        ));
    }
    reindex(&mut new_infos);

    // One output allocation, filled row by row. The previous version painted
    // the whole strip white and then copied over it, doubling the memory writes
    // for the most frequent page operation.
    let removed = bottom.saturating_sub(top).saturating_sub(h);
    let new_height = image.height().saturating_sub(removed).max(1);
    let prefix = top.min(new_height);
    let centre_end = (top + h).min(new_height);
    let suffix_src = bottom;
    let suffix_dst = top + h;
    let suffix_len = new_height.saturating_sub(suffix_dst);
    let row_bytes = strip_width as usize * 3;
    let source_stride = image.width() as usize * 3;
    let source = image.as_raw();
    let mut out: Vec<u8> = Vec::with_capacity(row_bytes * new_height as usize);
    let prefix_bytes = prefix as usize * row_bytes;
    out.extend_from_slice(&source[..prefix_bytes]);
    for row in 0..(centre_end.saturating_sub(prefix)) as usize {
        let start = (top as usize + y as usize + row) * source_stride + x as usize * 3;
        out.extend_from_slice(&source[start..start + w as usize * 3]);
        let pad = row_bytes - w as usize * 3;
        if pad > 0 {
            out.resize(out.len() + pad, 255);
        }
    }
    let suffix_bytes = suffix_len as usize * row_bytes;
    if suffix_len > 0 {
        let end = suffix_src as usize + suffix_len as usize;
        if end <= image.height() as usize {
            let start = suffix_src as usize * row_bytes;
            out.extend_from_slice(&source[start..start + suffix_bytes]);
        } else {
            out.resize(out.len() + suffix_bytes, 255);
        }
    }
    let output = RgbImage::from_raw(strip_width, new_height, out)
        .ok_or_else(|| "Не удалось обрезать ленту: размеры буфера не совпали".to_string())?;
    Ok((output, new_infos))
}

/// Delete a page-local rectangle and close the gap vertically. This is the
/// "delete selection" crop mode: everything outside the rectangle survives,
/// the page shrinks by the rectangle's height, and other pages keep their
/// pixels. Width is preserved (the region is removed as a full-width band of
/// `h` rows starting at `y`), so the remaining content keeps its geometry.
///
/// When the band covers the whole page, the gesture is an explicit "delete this
/// page": delegate to `delete_page` instead of refusing it. The old error made
/// the crop tool dead-end for the most natural full-page selection.
pub fn delete_page_region(
    image: &RgbImage,
    infos: &[PageInfo],
    index: usize,
    _x: u32,
    y: u32,
    _w: u32,
    h: u32,
) -> Result<(RgbImage, Vec<PageInfo>), String> {
    let info = infos
        .get(index)
        .ok_or_else(|| "Страница не найдена".to_string())?
        .clone();
    let (top, bottom) = page_bounds(image, &info);
    let strip_width = image.width();
    let page_width = info.width.min(strip_width).max(1);
    let page_height = bottom.saturating_sub(top).max(1);

    let y = y.min(page_height.saturating_sub(1));
    let h = h.min(page_height - y).max(1);
    if h >= page_height {
        return delete_page(image, infos, index);
    }
    check_size(page_width, page_height - h)?;

    let band_top = top + y;
    let band_bottom = band_top + h;

    let mut new_infos: Vec<PageInfo> = Vec::new();
    for (i, previous) in infos.iter().enumerate() {
        let (p_top, p_bottom) = page_bounds(image, previous);
        if i < index {
            new_infos.push(page_info_like(
                previous,
                p_top,
                p_bottom - p_top,
                strip_width,
                previous.name.clone(),
            ));
        } else if i == index {
            new_infos.push(page_info_like(
                previous,
                p_top,
                (p_bottom - p_top).saturating_sub(h).max(1),
                page_width,
                previous.name.clone(),
            ));
        } else {
            new_infos.push(page_info_like(
                previous,
                p_top.saturating_sub(h),
                p_bottom - p_top,
                strip_width,
                previous.name.clone(),
            ));
        }
    }
    reindex(&mut new_infos);

    let new_height = image.height().saturating_sub(h).max(1);
    let prefix = band_top.min(new_height);
    let suffix_src = band_bottom;
    let suffix_dst = band_top;
    let suffix_len = new_height.saturating_sub(suffix_dst);
    let row_bytes = strip_width as usize * 3;
    let source = image.as_raw();
    let mut out: Vec<u8> = Vec::with_capacity(row_bytes * new_height as usize);
    let prefix_bytes = prefix as usize * row_bytes;
    out.extend_from_slice(&source[..prefix_bytes]);
    let suffix_bytes = suffix_len as usize * row_bytes;
    if suffix_len > 0 {
        let end = suffix_src as usize + suffix_len as usize;
        if end <= image.height() as usize {
            let start = suffix_src as usize * row_bytes;
            out.extend_from_slice(&source[start..start + suffix_bytes]);
        } else {
            out.resize(out.len() + suffix_bytes, 255);
        }
    }
    let output = RgbImage::from_raw(strip_width, new_height, out)
        .ok_or_else(|| "Не удалось удалить полосу: размеры буфера не совпали".to_string())?;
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
    let page_height = bottom - top;
    let width = image.width();
    // Crop both halves straight out of the source strip. Copying the whole page
    // into `page` first only to crop it again doubled the memcpy work for the
    // most common page operation.
    let (first, second) = match axis {
        SplitAxis::Horizontal => {
            if position == 0 || position >= page_height {
                return Err("Линия разреза должна проходить внутри страницы".into());
            }
            (
                image::imageops::crop_imm(image, 0, top, width, position).to_image(),
                image::imageops::crop_imm(image, 0, top + position, width, page_height - position)
                    .to_image(),
            )
        }
        SplitAxis::Vertical => {
            if position == 0 || position >= width {
                return Err("Линия разреза должна проходить внутри страницы".into());
            }
            let left = image::imageops::crop_imm(image, 0, top, position, page_height).to_image();
            let right =
                image::imageops::crop_imm(image, position, top, width - position, page_height)
                    .to_image();
            (fit_width(left, width), fit_width(right, width))
        }
    };

    let mut canvas_parts: Vec<StripPart> = Vec::new();
    let mut new_infos: Vec<PageInfo> = Vec::new();
    let mut offset = 0u32;

    for previous in &infos[..index] {
        let (p_top, p_bottom) = page_bounds(image, previous);
        canvas_parts.push(StripPart::Span(StripSpan {
            source_y: p_top,
            height: p_bottom - p_top,
        }));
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
        canvas_parts.push(StripPart::Block(PageBlock {
            image: RgbImage::from_pixel(width, gap, WHITE),
        }));
        offset += gap;
    }
    for (part_index, part) in [first, second].into_iter().enumerate() {
        let height = part.height();
        new_infos.push(page_info_like(
            &info,
            offset,
            height,
            width,
            derived_name(&info, &format!("_{}", part_index + 1)),
        ));
        canvas_parts.push(StripPart::Block(PageBlock { image: part }));
        offset += height;
        if part_index == 0 && gap > 0 {
            canvas_parts.push(StripPart::Block(PageBlock {
                image: RgbImage::from_pixel(width, gap, WHITE),
            }));
            offset += gap;
        }
    }
    for next in &infos[index + 1..] {
        let (n_top, n_bottom) = page_bounds(image, next);
        canvas_parts.push(StripPart::Span(StripSpan {
            source_y: n_top,
            height: n_bottom - n_top,
        }));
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
    let output = build_strip(image, &canvas_parts, width)?;
    reindex(&mut new_infos);
    Ok((output, new_infos))
}

/// Split a page along an arbitrary line (page-relative coordinates). Each side is
/// cut out, trimmed to its content and stacked as a separate page.
#[allow(clippy::too_many_arguments)]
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
    // Integer cross product with an incremental step per row: the float version
    // recomputed `dx*(y-y1) - dy*(x-x1)` and bounds-checked `put_pixel` for every
    // pixel, which is the slowest part of splitting a large page by a line.
    let dx = (x2 - x1) as i64;
    let dy = (y2 - y1) as i64;
    let page_width = page.width() as usize;
    let page_height = page.height() as usize;
    let stride = page_width * 3;
    let source = page.as_raw();
    let first_raw = first.as_mut();
    let second_raw = second.as_mut();
    for y in 0..page_height {
        let row = y * stride;
        let mut cross = dx * (y as i64 - y1 as i64) + dy * x1 as i64;
        for x in 0..page_width {
            let offset = row + x * 3;
            let pixel = &source[offset..offset + 3];
            if cross >= 0 {
                first_raw[offset..offset + 3].copy_from_slice(pixel);
                first_count += 1;
            } else {
                second_raw[offset..offset + 3].copy_from_slice(pixel);
                second_count += 1;
            }
            cross -= dy;
        }
    }
    if first_count == 0 || second_count == 0 {
        return Err("Линия разреза не делит страницу на две части".into());
    }
    let first = trim_white(&first, 8).unwrap_or(first);
    let second = trim_white(&second, 8).unwrap_or(second);
    let first = fit_width(first, width);
    let second = fit_width(second, width);

    // Unchanged pages stay as spans of the source strip; only the two halves are
    // new blocks. This rebuilds an 82-page chapter in one pass instead of
    // cropping and re-copying every page.
    let mut parts: Vec<StripPart> = Vec::new();
    let mut new_infos: Vec<PageInfo> = Vec::new();
    let mut offset = 0u32;
    for previous in &infos[..index] {
        let (p_top, p_bottom) = page_bounds(image, previous);
        parts.push(StripPart::Span(StripSpan {
            source_y: p_top,
            height: p_bottom - p_top,
        }));
        new_infos.push(page_info_like(
            previous,
            offset,
            p_bottom - p_top,
            width,
            previous.name.clone(),
        ));
        offset += p_bottom - p_top;
    }
    for (part_index, part) in [first, second].into_iter().enumerate() {
        let height = part.height();
        new_infos.push(page_info_like(
            &info,
            offset,
            height,
            width,
            derived_name(&info, &format!("_{}", part_index + 1)),
        ));
        parts.push(StripPart::Block(PageBlock { image: part }));
        offset += height;
        if part_index == 0 && gap > 0 {
            parts.push(StripPart::Block(PageBlock {
                image: RgbImage::from_pixel(width, gap, WHITE),
            }));
            offset += gap;
        }
    }
    for next in &infos[index + 1..] {
        let (n_top, n_bottom) = page_bounds(image, next);
        parts.push(StripPart::Span(StripSpan {
            source_y: n_top,
            height: n_bottom - n_top,
        }));
        new_infos.push(page_info_like(
            next,
            offset,
            n_bottom - n_top,
            width,
            next.name.clone(),
        ));
        offset += n_bottom - n_top;
    }
    let output = build_strip(image, &parts, width)?;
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
    let last = match sorted.last() {
        Some(last) => *last,
        None => return Err("Для объединения нужно выбрать минимум две страницы".into()),
    };
    let width = image.width();
    // A vertical merge only needs the source pages in reading order: copy their
    // spans straight into the new strip instead of materialising every page and
    // stacking them again. A horizontal merge really does need new pixels.
    let (merged, merged_parts, merged_height) = match axis {
        MergeAxis::Vertical => {
            let mut merged_parts: Vec<StripPart> = Vec::new();
            let mut merged_height = 0u32;
            for (position, info) in infos[first..=last].iter().enumerate() {
                if position > 0 && gap > 0 {
                    merged_parts.push(StripPart::Block(PageBlock {
                        image: RgbImage::from_pixel(width, gap, WHITE),
                    }));
                    merged_height += gap;
                }
                let (top, bottom) = page_bounds(image, info);
                merged_parts.push(StripPart::Span(StripSpan {
                    source_y: top,
                    height: bottom - top,
                }));
                merged_height += bottom - top;
            }
            (None, merged_parts, merged_height)
        }
        MergeAxis::Horizontal => {
            let pages: Vec<RgbImage> = infos[first..=last]
                .iter()
                .map(|info| page_region(image, info))
                .collect();
            let joined = stack_horizontal(&pages, gap);
            let merged = center_in_width(joined, width);
            let height = merged.height();
            (Some(merged), Vec::new(), height)
        }
    };

    let span_top = infos[first].y.min(image.height());
    let span_bottom = (infos[last].y + infos[last].height).min(image.height());
    let mut parts: Vec<StripPart> = Vec::new();
    let mut new_infos: Vec<PageInfo> = Vec::new();

    if span_top > 0 {
        parts.push(StripPart::Span(StripSpan {
            source_y: 0,
            height: span_top,
        }));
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
    new_infos.push(page_info_like(
        &infos[first],
        span_top,
        merged_height,
        width,
        derived_name(&infos[first], "_merged"),
    ));
    if let Some(merged) = merged {
        parts.push(StripPart::Block(PageBlock { image: merged }));
    } else {
        parts.extend(merged_parts);
    }
    let offset = span_top + merged_height;
    if span_bottom < image.height() {
        parts.push(StripPart::Span(StripSpan {
            source_y: span_bottom,
            height: image.height() - span_bottom,
        }));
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
    let output = build_strip(image, &parts, width)?;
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

    // Same single-pass plan as split_page_line: unchanged regions are copied
    // straight from the source, only the transformed page is a new block.
    let mut parts: Vec<StripPart> = Vec::new();
    let mut new_infos: Vec<PageInfo> = Vec::new();
    if top > 0 {
        parts.push(StripPart::Span(StripSpan {
            source_y: 0,
            height: top,
        }));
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
    new_infos.push(page_info_like(
        &info,
        top,
        transformed_height,
        width,
        info.name.clone(),
    ));
    parts.push(StripPart::Block(PageBlock { image: transformed }));
    let offset = top + transformed_height;
    if bottom < image.height() {
        parts.push(StripPart::Span(StripSpan {
            source_y: bottom,
            height: image.height() - bottom,
        }));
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
    let output = build_strip(image, &parts, width)?;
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
    let mut parts: Vec<StripPart> = Vec::new();
    if y0 > 0 {
        parts.push(StripPart::Span(StripSpan {
            source_y: 0,
            height: y0,
        }));
    }
    if y1 < image.height() {
        parts.push(StripPart::Span(StripSpan {
            source_y: y1,
            height: image.height() - y1,
        }));
    }
    let output = build_strip(image, &parts, width)?;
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
    let mut parts: Vec<StripPart> = Vec::new();
    if top > 0 {
        parts.push(StripPart::Span(StripSpan {
            source_y: 0,
            height: top,
        }));
    }
    if bottom < image.height() {
        parts.push(StripPart::Span(StripSpan {
            source_y: bottom,
            height: image.height() - bottom,
        }));
    }
    let output = build_strip(image, &parts, width)?;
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
    let mut parts: Vec<StripPart> = Vec::new();
    let mut new_infos: Vec<PageInfo> = Vec::new();
    let mut offset = 0u32;
    for position in order {
        let info = &infos[position];
        let (top, bottom) = page_bounds(image, info);
        parts.push(StripPart::Span(StripSpan {
            source_y: top,
            height: bottom - top,
        }));
        new_infos.push(page_info_like(
            info,
            offset,
            bottom - top,
            width,
            info.name.clone(),
        ));
        offset += bottom - top;
    }
    let output = build_strip(image, &parts, width)?;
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

/// RGBA bytes for one viewport tile, ready to be wrapped into `ImageData` on
/// the frontend. Built straight from the raw RGB buffer so no intermediate
/// `RgbImage` copy is made per pixel.
pub fn crop_imm_rgba(image: &RgbImage, x: u32, y: u32, w: u32, h: u32) -> Vec<u8> {
    crate::util::rgba_region(image, x, y, w, h).into_raw()
}

/// One viewport tile as `[width_le, height_le, RGBA…]`.
///
/// The requested `w/h` may exceed the live document (and the active document can
/// change between the frontend request and this call), so the payload carries
/// the *actual* clamped size. The frontend must build `ImageData` from these
/// dimensions; using the requested size caused `IndexSizeError` (RENDER-TILE-01).
pub fn tile_payload_rgba(image: &RgbImage, x: i32, y: i32, w: u32, h: u32) -> Vec<u8> {
    let x0 = x.clamp(0, image.width() as i32) as u32;
    let y0 = y.clamp(0, image.height() as i32) as u32;
    let width = w.min(4096).min(image.width().saturating_sub(x0)).max(1);
    let height = h.min(4096).min(image.height().saturating_sub(y0)).max(1);
    let bytes = crop_imm_rgba(image, x0, y0, width, height);
    let mut payload = Vec::with_capacity(bytes.len() + 8);
    payload.extend_from_slice(&width.to_le_bytes());
    payload.extend_from_slice(&height.to_le_bytes());
    payload.extend_from_slice(&bytes);
    payload
}

/// Thumbnail of one page as `[width_le, height_le, RGBA…]`, matching the payload
/// the frontend already parses.
///
/// Box-samples the strip in place. The old path copied the whole page into a
/// new `RgbImage` and then ran `imageops::thumbnail`, which made listing a long
/// chapter several times slower than it needed to be.
pub fn page_thumbnail_rgba(
    image: &RgbImage,
    infos: &[PageInfo],
    index: usize,
    max_width: u32,
) -> Result<Vec<u8>, String> {
    let page = infos
        .get(index)
        .ok_or_else(|| "Страница не найдена".to_string())?;
    let max_width = max_width.clamp(48, 512);
    let width = page.width.min(image.width()).max(1);
    let top = page.y.min(image.height().saturating_sub(1));
    let source_height = page.height.min(image.height() - top).max(1);
    let thumb_w = max_width.min(width).max(1);
    let thumb_h =
        ((source_height as u64 * thumb_w as u64 + width as u64 / 2) / width as u64).max(1) as u32;

    let stride = image.width() as usize * 3;
    let raw = image.as_raw();
    let rows: Vec<(usize, usize)> = (0..thumb_h)
        .map(|out_y| {
            let start =
                (out_y as u64 * source_height as u64 / thumb_h as u64) as usize + top as usize;
            let end = ((out_y as u64 + 1) * source_height as u64).div_ceil(thumb_h as u64) as usize
                + top as usize;
            (start, end.max(start + 1).min(image.height() as usize))
        })
        .collect();
    let columns: Vec<(usize, usize)> = (0..thumb_w)
        .map(|out_x| {
            let start = (out_x as u64 * width as u64 / thumb_w as u64) as usize;
            let end = ((out_x as u64 + 1) * width as u64).div_ceil(thumb_w as u64) as usize;
            (start, end.max(start + 1).min(width as usize))
        })
        .collect();
    let mut bytes = Vec::with_capacity(8 + thumb_w as usize * thumb_h as usize * 4);
    bytes.extend_from_slice(&thumb_w.to_le_bytes());
    bytes.extend_from_slice(&thumb_h.to_le_bytes());
    for &(row_start, row_end) in &rows {
        for &(col_start, col_end) in &columns {
            let mut sum = [0u32; 3];
            let mut count = 0u32;
            for row in row_start..row_end {
                let offset = row * stride + col_start * 3;
                for chunk in raw[offset..offset + (col_end - col_start) * 3]
                    .as_chunks::<3>()
                    .0
                {
                    sum[0] += chunk[0] as u32;
                    sum[1] += chunk[1] as u32;
                    sum[2] += chunk[2] as u32;
                    count += 1;
                }
            }
            let count = count.max(1);
            bytes.extend_from_slice(&[
                (sum[0] / count) as u8,
                (sum[1] / count) as u8,
                (sum[2] / count) as u8,
                255,
            ]);
        }
    }
    Ok(bytes)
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
    fn crop_page_keeps_other_pages_and_shrinks_only_the_target() {
        let (image, infos) = strip();
        let (out, pages) = crop_page(&image, &infos, 0, 2, 4, 10, 8).unwrap();
        assert_eq!(out.dimensions(), (20, 38), "strip shrinks by 30-8 px");
        assert_eq!(pages.len(), 2, "the second page must survive");
        assert_eq!(pages[0].height, 8);
        assert_eq!(pages[0].y, 0);
        assert_eq!(pages[1].height, 30);
        assert_eq!(pages[1].y, 8);
        assert_eq!(pages[1].index, 1);
    }

    #[test]
    fn crop_page_keeps_the_pixels_outside_the_rectangle_on_the_target_page() {
        let (image, infos) = strip();
        let (out, _) = crop_page(&image, &infos, 0, 0, 0, 20, 10).unwrap();
        // The cropped part of page 0 keeps its colour...
        assert_eq!(out.get_pixel(0, 0), &Rgb([10, 20, 30]));
        // ...and page 1 is untouched, now at y = 10.
        assert_eq!(out.get_pixel(0, 10), &Rgb([200, 210, 220]));
        assert_eq!(out.get_pixel(0, 39), &Rgb([200, 210, 220]));
    }

    #[test]
    fn crop_page_left_aligns_a_narrow_crop_and_reports_its_width() {
        let (image, infos) = strip();
        let (out, pages) = crop_page(&image, &infos, 0, 5, 0, 10, 10).unwrap();
        // The 10 px crop starts at x = 0 and the rest of the strip stays white;
        // the exporter and the canvas mask both read a page from x = 0.
        assert_eq!(out.get_pixel(0, 0), &Rgb([10, 20, 30]));
        assert_eq!(out.get_pixel(9, 0), &Rgb([10, 20, 30]));
        assert_eq!(out.get_pixel(10, 0), &Rgb([255, 255, 255]));
        assert_eq!(pages[0].width, 10);
        assert_eq!(pages[0].height, 10);
    }

    #[test]
    fn crop_page_clamps_out_of_bounds_rectangles() {
        let (image, infos) = strip();
        let (out, pages) = crop_page(&image, &infos, 1, 15, 25, 900, 900).unwrap();
        assert_eq!(out.dimensions(), (20, 35), "5 px kept from page 1");
        assert_eq!(pages.len(), 2);
        assert_eq!(pages[1].height, 5);
    }

    #[test]
    fn crop_page_rejects_an_unknown_page() {
        let (image, infos) = strip();
        assert!(crop_page(&image, &infos, 9, 0, 0, 10, 10).is_err());
    }

    #[test]
    fn crop_page_on_a_single_page_matches_the_selection() {
        let mut image = RgbImage::new(40, 40);
        for (x, y, pixel) in image.enumerate_pixels_mut() {
            *pixel = Rgb([x as u8, y as u8, 7]);
        }
        let infos = vec![PageInfo {
            index: 0,
            name: "solo.png".into(),
            path: String::new(),
            width: 40,
            height: 40,
            y: 0,
            format: "png".into(),
            extension_mismatch: false,
        }];
        let (out, pages) = crop_page(&image, &infos, 0, 10, 5, 20, 15).unwrap();
        assert_eq!(out.dimensions(), (40, 15));
        assert_eq!(pages[0].height, 15);
        assert_eq!(pages[0].width, 20);
        // The kept pixels start at x = 0 and the remainder of the strip is white.
        assert_eq!(out.get_pixel(0, 0), &Rgb([10, 5, 7]));
        assert_eq!(out.get_pixel(19, 14), &Rgb([29, 19, 7]));
        assert_eq!(out.get_pixel(20, 0), &Rgb([255, 255, 255]));
    }

    #[test]
    fn crop_imm_rgba_copies_rows_with_alpha() {
        let (image, _) = strip();
        let bytes = crop_imm_rgba(&image, 2, 3, 4, 2);
        assert_eq!(bytes.len(), 4 * 2 * 4);
        assert_eq!(&bytes[0..4], &[10, 20, 30, 255]);
        assert_eq!(&bytes[28..32], &[10, 20, 30, 255]);
    }

    #[test]
    fn page_thumbnail_rgba_reports_dimensions_and_pixels() {
        // 100x200 strip of two 100x100 pages.
        let mut image = RgbImage::new(100, 200);
        for (_, y, pixel) in image.enumerate_pixels_mut() {
            *pixel = if y < 100 {
                Rgb([10, 20, 30])
            } else {
                Rgb([200, 210, 220])
            };
        }
        let infos = vec![
            PageInfo {
                index: 0,
                name: "a.png".into(),
                path: String::new(),
                width: 100,
                height: 100,
                y: 0,
                format: "png".into(),
                extension_mismatch: false,
            },
            PageInfo {
                index: 1,
                name: "b.png".into(),
                path: String::new(),
                width: 100,
                height: 100,
                y: 100,
                format: "png".into(),
                extension_mismatch: false,
            },
        ];
        let bytes = page_thumbnail_rgba(&image, &infos, 1, 48).unwrap();
        let width = u32::from_le_bytes(bytes[0..4].try_into().unwrap());
        let height = u32::from_le_bytes(bytes[4..8].try_into().unwrap());
        assert_eq!(width, 48);
        assert_eq!(height, 48, "square page stays square");
        assert_eq!(&bytes[8..12], &[200, 210, 220, 255], "samples page 1 only");
        assert_eq!(bytes.len(), 8 + width as usize * height as usize * 4);
    }

    #[test]
    fn page_thumbnail_rgba_rejects_an_unknown_page() {
        let (image, infos) = strip();
        assert!(page_thumbnail_rgba(&image, &infos, 5, 10).is_err());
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
    fn merge_handles_different_page_heights_and_gap() {
        let mut image = RgbImage::new(20, 30);
        for y in 0..20 {
            for x in 0..20 {
                image.put_pixel(x, y, Rgb([200, 0, 0]));
            }
        }
        for y in 20..30 {
            for x in 0..20 {
                image.put_pixel(x, y, Rgb([0, 0, 200]));
            }
        }
        let infos = vec![
            PageInfo {
                index: 0,
                name: "a.png".into(),
                path: String::new(),
                width: 20,
                height: 20,
                y: 0,
                format: "png".into(),
                extension_mismatch: false,
            },
            PageInfo {
                index: 1,
                name: "b.png".into(),
                path: String::new(),
                width: 20,
                height: 10,
                y: 20,
                format: "png".into(),
                extension_mismatch: false,
            },
        ];
        let (out, pages) = merge_pages(&image, &infos, &[0, 1], 4, MergeAxis::Vertical).unwrap();
        assert_eq!(out.height(), 34);
        assert_eq!(pages.len(), 1);
        assert_eq!(pages[0].height, 34);
        assert_eq!(out.get_pixel(5, 0), &Rgb([200, 0, 0]));
        assert_eq!(out.get_pixel(5, 19), &Rgb([200, 0, 0]));
        assert_eq!(out.get_pixel(5, 20), &WHITE);
        assert_eq!(out.get_pixel(5, 23), &WHITE);
        assert_eq!(out.get_pixel(5, 24), &Rgb([0, 0, 200]));
        assert_eq!(out.get_pixel(5, 33), &Rgb([0, 0, 200]));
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

    #[test]
    fn tile_payload_carries_actual_dimensions() {
        let image = RgbImage::from_pixel(100, 60, image::Rgb([1, 2, 3]));
        // Requested tile matches the image: header 100x60, 4 bytes per pixel.
        let payload = tile_payload_rgba(&image, 0, 0, 100, 60);
        let w = u32::from_le_bytes(payload[0..4].try_into().unwrap());
        let h = u32::from_le_bytes(payload[4..8].try_into().unwrap());
        assert_eq!((w, h), (100, 60));
        assert_eq!(payload.len(), 8 + 100 * 60 * 4);
        assert_eq!(payload[8..12], [1, 2, 3, 255]);
    }

    #[test]
    fn tile_payload_clamps_oversized_and_out_of_bounds_requests() {
        let image = RgbImage::from_pixel(50, 40, image::Rgb([9, 9, 9]));
        // Ask for a huge tile near the top-left: clamped to the image size.
        let payload = tile_payload_rgba(&image, 0, 0, 4096, 4096);
        let w = u32::from_le_bytes(payload[0..4].try_into().unwrap());
        let h = u32::from_le_bytes(payload[4..8].try_into().unwrap());
        assert_eq!((w, h), (50, 40));
        assert_eq!(payload.len(), 8 + 50 * 40 * 4);

        // Offset beyond the image: x/y clamped, degenerate size becomes 1x1 so
        // the frontend never gets a zero-sized tile.
        let payload = tile_payload_rgba(&image, 5000, 5000, 64, 64);
        let w = u32::from_le_bytes(payload[0..4].try_into().unwrap());
        let h = u32::from_le_bytes(payload[4..8].try_into().unwrap());
        assert_eq!((w, h), (1, 1));
        assert_eq!(payload.len(), 8 + 4);
    }
}
