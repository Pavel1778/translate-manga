use crate::util::{blend_rgba, parse_color, value_bool, value_f32, value_str, value_u32};
use ab_glyph::{Font, FontArc, FontVec, PxScale, ScaleFont};
use image::{Rgba, RgbaImage};
use serde_json::Value;
use std::collections::HashMap;

pub struct FontCache {
    db: fontdb::Database,
    cache: HashMap<String, FontArc>,
}

impl FontCache {
    pub fn new() -> Self {
        let mut db = fontdb::Database::new();
        db.load_system_fonts();
        Self {
            db,
            cache: HashMap::new(),
        }
    }

    pub fn families(&self) -> Vec<String> {
        let mut names: Vec<String> = self
            .db
            .faces()
            .filter_map(|face| face.families.first().map(|(name, _)| name.clone()))
            .collect();
        names.sort_by(|left, right| left.to_lowercase().cmp(&right.to_lowercase()));
        names.dedup();
        names
    }

    pub fn get(&mut self, family: &str, bold: bool, italic: bool) -> Option<FontArc> {
        let key = format!("{family}|{bold}|{italic}");
        if let Some(font) = self.cache.get(&key) {
            return Some(font.clone());
        }

        let weight = if bold {
            fontdb::Weight::BOLD
        } else {
            fontdb::Weight::NORMAL
        };
        let style = if italic {
            fontdb::Style::Italic
        } else {
            fontdb::Style::Normal
        };

        let mut id = self.db.query(&fontdb::Query {
            families: &[fontdb::Family::Name(family)],
            weight,
            stretch: fontdb::Stretch::Normal,
            style,
        });
        if id.is_none() {
            id = self.db.query(&fontdb::Query {
                families: &[fontdb::Family::SansSerif],
                weight,
                stretch: fontdb::Stretch::Normal,
                style,
            });
        }
        if id.is_none() {
            id = self.db.faces().next().map(|face| face.id);
        }
        let id = id?;

        let data = self.db.with_face_data(id, |data, face_index| {
            FontVec::try_from_vec_and_index(data.to_vec(), face_index)
                .ok()
                .map(FontArc::new)
        })?;
        if let Some(font) = data {
            self.cache.insert(key, font.clone());
            Some(font)
        } else {
            None
        }
    }
}

fn rounded_point(px: f32, py: f32, width: f32, height: f32, radius: f32) -> f32 {
    let half_w = width / 2.0;
    let half_h = height / 2.0;
    let radius = radius.max(0.0).min(half_w).min(half_h);
    let qx = (px - half_w).abs() - (half_w - radius);
    let qy = (py - half_h).abs() - (half_h - radius);
    let outside = (qx.max(0.0).powi(2) + qy.max(0.0).powi(2)).sqrt();
    let inside = qx.max(qy).min(0.0);
    let distance = outside + inside - radius;
    (0.5 - distance).clamp(0.0, 1.0)
}

fn ellipse_point(px: f32, py: f32, width: f32, height: f32) -> f32 {
    let radius_x = (width / 2.0).max(0.001);
    let radius_y = (height / 2.0).max(0.001);
    let nx = (px - radius_x) / radius_x;
    let ny = (py - radius_y) / radius_y;
    let distance = (nx * nx + ny * ny).sqrt();
    let pixels = (distance - 1.0) * radius_x.min(radius_y);
    (0.5 - pixels).clamp(0.0, 1.0)
}

fn shape_point(px: f32, py: f32, width: f32, height: f32, kind: &str, radius: f32) -> f32 {
    if width <= 0.0 || height <= 0.0 {
        return 0.0;
    }
    if kind == "ellipse" {
        ellipse_point(px, py, width, height)
    } else {
        rounded_point(
            px,
            py,
            width,
            height,
            if kind == "round" { radius } else { 0.0 },
        )
    }
}

fn distance_to_segment(px: f32, py: f32, x1: f32, y1: f32, x2: f32, y2: f32) -> f32 {
    let dx = x2 - x1;
    let dy = y2 - y1;
    let length_squared = dx * dx + dy * dy;
    if length_squared <= 0.0001 {
        return ((px - x1).powi(2) + (py - y1).powi(2)).sqrt();
    }
    let t = (((px - x1) * dx + (py - y1) * dy) / length_squared).clamp(0.0, 1.0);
    let cx = x1 + t * dx;
    let cy = y1 + t * dy;
    ((px - cx).powi(2) + (py - cy).powi(2)).sqrt()
}

fn blend_at(layer: &mut RgbaImage, x: i32, y: i32, color: [u8; 4], coverage: f32) {
    if coverage <= 0.0 {
        return;
    }
    if x < 0 || y < 0 || x >= layer.width() as i32 || y >= layer.height() as i32 {
        return;
    }
    let alpha = (color[3] as f32 / 255.0 * coverage).clamp(0.0, 1.0);
    if alpha <= 0.0 {
        return;
    }
    let pixel = layer.get_pixel_mut(x as u32, y as u32);
    blend_rgba(
        pixel,
        [color[0], color[1], color[2], (alpha * 255.0).round() as u8],
    );
}

fn clear_at(layer: &mut RgbaImage, x: i32, y: i32, coverage: f32) {
    if coverage <= 0.0 {
        return;
    }
    if x < 0 || y < 0 || x >= layer.width() as i32 || y >= layer.height() as i32 {
        return;
    }
    let pixel = layer.get_pixel_mut(x as u32, y as u32);
    let alpha = (pixel[3] as f32 * (1.0 - coverage.clamp(0.0, 1.0))).round();
    pixel[3] = alpha.clamp(0.0, 255.0) as u8;
}

fn point_in_polygon(x: f32, y: f32, points: &[[f32; 2]]) -> bool {
    let mut inside = false;
    let count = points.len();
    if count < 3 {
        return false;
    }
    let mut j = count - 1;
    for i in 0..count {
        let (xi, yi) = (points[i][0], points[i][1]);
        let (xj, yj) = (points[j][0], points[j][1]);
        if (yi > y) != (yj > y) && x < (xj - xi) * (y - yi) / (yj - yi) + xi {
            inside = !inside;
        }
        j = i;
    }
    inside
}

fn draw_polygon(
    layer: &mut RgbaImage,
    points: &[[f32; 2]],
    fill: [u8; 4],
    stroke: [u8; 4],
    stroke_width: f32,
) {
    if points.len() < 2 {
        return;
    }
    let min_x = points.iter().map(|p| p[0]).fold(f32::MAX, f32::min).floor() as i32 - 2;
    let max_x = points.iter().map(|p| p[0]).fold(f32::MIN, f32::max).ceil() as i32 + 2;
    let min_y = points.iter().map(|p| p[1]).fold(f32::MAX, f32::min).floor() as i32 - 2;
    let max_y = points.iter().map(|p| p[1]).fold(f32::MIN, f32::max).ceil() as i32 + 2;
    if fill[3] > 0 && points.len() >= 3 {
        for y in min_y..=max_y {
            for x in min_x..=max_x {
                if point_in_polygon(x as f32 + 0.5, y as f32 + 0.5, points) {
                    blend_at(layer, x, y, fill, 1.0);
                }
            }
        }
    }
    if stroke[3] == 0 || stroke_width <= 0.0 {
        return;
    }
    let radius = (stroke_width / 2.0).max(0.5);
    let count = points.len();
    for index in 0..count {
        let start = points[index];
        let end = points[(index + 1) % count];
        let seg_min_x = (start[0].min(end[0]) - radius - 1.0).floor() as i32;
        let seg_max_x = (start[0].max(end[0]) + radius + 1.0).ceil() as i32;
        let seg_min_y = (start[1].min(end[1]) - radius - 1.0).floor() as i32;
        let seg_max_y = (start[1].max(end[1]) + radius + 1.0).ceil() as i32;
        for y in seg_min_y..=seg_max_y {
            for x in seg_min_x..=seg_max_x {
                let distance = distance_to_segment(
                    x as f32 + 0.5,
                    y as f32 + 0.5,
                    start[0],
                    start[1],
                    end[0],
                    end[1],
                );
                let coverage = (radius + 0.5 - distance).clamp(0.0, 1.0);
                if coverage > 0.0 {
                    blend_at(layer, x, y, stroke, coverage);
                }
            }
        }
    }
}

fn draw_arrow_head(
    layer: &mut RgbaImage,
    start: [f32; 2],
    tip: [f32; 2],
    color: [u8; 4],
    stroke_width: f32,
) {
    let dx = tip[0] - start[0];
    let dy = tip[1] - start[1];
    let length = (dx * dx + dy * dy).sqrt();
    if length < 1.0 {
        return;
    }
    let ux = dx / length;
    let uy = dy / length;
    let head = (stroke_width * 4.0).max(10.0).min(length);
    let half = head * 0.45;
    let base = [tip[0] - ux * head, tip[1] - uy * head];
    let left = [base[0] - uy * half, base[1] + ux * half];
    let right = [base[0] + uy * half, base[1] - ux * half];
    draw_polygon(layer, &[tip, left, right], color, color, 0.0);
}

fn draw_shape(layer: &mut RgbaImage, item: &Value, ox: f32, oy: f32, width: f32, height: f32) {
    let kind = value_str(item, "kind", "rect");
    let fill = parse_color(&value_str(item, "fill", "#00000000"), 255);
    let stroke = parse_color(&value_str(item, "stroke", "#111111"), 255);
    let stroke_width = value_f32(item, "strokeWidth", 3.0).max(0.0);
    let radius = value_f32(item, "radius", 16.0);
    let opacity = value_f32(item, "opacity", 1.0).clamp(0.0, 1.0);
    let fill = [
        fill[0],
        fill[1],
        fill[2],
        (fill[3] as f32 * opacity).round() as u8,
    ];
    let stroke = [
        stroke[0],
        stroke[1],
        stroke[2],
        (stroke[3] as f32 * opacity).round() as u8,
    ];

    let w = width.max(1.0);
    let h = height.max(1.0);
    let ox_i = ox.round() as i32;
    let oy_i = oy.round() as i32;

    if kind == "polygon" {
        let item_x = value_f32(item, "x", 0.0);
        let item_y = value_f32(item, "y", 0.0);
        let points: Vec<[f32; 2]> = item
            .get("points")
            .and_then(|value| value.as_array())
            .map(|list| {
                list.iter()
                    .filter_map(|point| {
                        let pair = point.as_array()?;
                        Some([
                            pair.first()?.as_f64()? as f32 - item_x + ox,
                            pair.get(1)?.as_f64()? as f32 - item_y + oy,
                        ])
                    })
                    .collect()
            })
            .unwrap_or_default();
        draw_polygon(layer, &points, fill, stroke, stroke_width);
        return;
    }

    if kind == "line" || kind == "arrow" {
        let radius_px = (stroke_width / 2.0).max(0.5);
        let x0 = ox_i;
        let y0 = oy_i;
        let x1 = ox_i + w.round() as i32;
        let y1 = oy_i + h.round() as i32;
        let min_x = (x0 - radius_px as i32 - 1).min(x1 - radius_px as i32 - 1);
        let max_x = (x0 + radius_px as i32 + 1).max(x1 + radius_px as i32 + 1);
        let min_y = (y0 - radius_px as i32 - 1).min(y1 - radius_px as i32 - 1);
        let max_y = (y0 + radius_px as i32 + 1).max(y1 + radius_px as i32 + 1);
        for y in min_y..=max_y {
            for x in min_x..=max_x {
                let distance = distance_to_segment(
                    x as f32 + 0.5,
                    y as f32 + 0.5,
                    x0 as f32,
                    y0 as f32,
                    x1 as f32,
                    y1 as f32,
                );
                let coverage = (radius_px + 0.5 - distance).clamp(0.0, 1.0);
                blend_at(layer, x, y, stroke, coverage);
            }
        }
        if kind == "arrow" {
            draw_arrow_head(
                layer,
                [x0 as f32, y0 as f32],
                [x1 as f32, y1 as f32],
                stroke,
                stroke_width,
            );
        }
        return;
    }

    let wu = w.round().max(1.0) as u32;
    let hu = h.round().max(1.0) as u32;
    for y in 0..hu {
        for x in 0..wu {
            let px = x as f32 + 0.5;
            let py = y as f32 + 0.5;
            let coverage = shape_point(px, py, w, h, &kind, radius);
            if coverage <= 0.0 {
                continue;
            }
            if stroke_width > 0.0 {
                blend_at(layer, ox_i + x as i32, oy_i + y as i32, stroke, coverage);
                let inner = shape_point(
                    px - stroke_width,
                    py - stroke_width,
                    w - stroke_width * 2.0,
                    h - stroke_width * 2.0,
                    &kind,
                    (radius - stroke_width).max(0.0),
                );
                if fill[3] > 0 {
                    blend_at(layer, ox_i + x as i32, oy_i + y as i32, fill, inner);
                } else {
                    clear_at(layer, ox_i + x as i32, oy_i + y as i32, inner);
                }
            } else if fill[3] > 0 {
                blend_at(layer, ox_i + x as i32, oy_i + y as i32, fill, coverage);
            }
        }
    }
}

fn measure(font: &FontArc, scale: PxScale, text: &str, spacing: f32) -> f32 {
    let scaled = font.as_scaled(scale);
    let chars = text.chars().count();
    let advances: f32 = text
        .chars()
        .map(|character| scaled.h_advance(font.glyph_id(character)))
        .sum();
    if chars > 1 {
        advances + spacing * (chars - 1) as f32
    } else {
        advances
    }
}

fn wrap_text(
    font: &FontArc,
    scale: PxScale,
    text: &str,
    max_width: f32,
    spacing: f32,
) -> Vec<String> {
    let mut lines = Vec::new();
    for raw in text.split('\n') {
        if raw.is_empty() {
            lines.push(String::new());
            continue;
        }
        let mut current = String::new();
        for word in raw.split(' ') {
            let candidate = if current.is_empty() {
                word.to_string()
            } else {
                format!("{current} {word}")
            };
            if measure(font, scale, &candidate, spacing) <= max_width || current.is_empty() {
                current = candidate;
            } else {
                lines.push(current);
                current = word.to_string();
            }
        }
        lines.push(current);
    }
    if lines.is_empty() {
        lines.push(String::new());
    }
    lines
}

fn draw_text_run(
    layer: &mut RgbaImage,
    x: f32,
    baseline: f32,
    font: &FontArc,
    scale: PxScale,
    color: [u8; 4],
    text: &str,
    spacing: f32,
) {
    let scaled = font.as_scaled(scale);
    let mut pen_x = x;
    for character in text.chars() {
        let glyph_id = font.glyph_id(character);
        if let Some(outline) = font.outline_glyph(glyph_id.with_scale(scale)) {
            let bounds = outline.px_bounds();
            let origin_x = pen_x + bounds.min.x;
            let origin_y = baseline + bounds.min.y;
            outline.draw(|gx, gy, coverage| {
                blend_at(
                    layer,
                    origin_x.round() as i32 + gx as i32,
                    origin_y.round() as i32 + gy as i32,
                    color,
                    coverage,
                );
            });
        }
        pen_x += scaled.h_advance(glyph_id) + spacing;
    }
}

/// Mirrors src/lib/verticalText.ts so preview and export agree glyph for glyph.
pub fn vertical_glyphs(
    text: &str,
    width: f32,
    height: f32,
    font_size: f32,
    line_spacing: f32,
    letter_spacing: f32,
    align: &str,
) -> (Vec<(String, f32, f32, bool)>, f32) {
    let cell = font_size.max(4.0);
    let char_advance = (cell * 0.6).max(cell * line_spacing + letter_spacing);
    let column_advance = cell.max(cell * line_spacing + letter_spacing);
    let max_rows = ((height / char_advance).floor() as i32).max(1) as usize;

    let mut columns: Vec<Vec<char>> = Vec::new();
    for paragraph in text.split('\n') {
        let chars: Vec<char> = paragraph.chars().collect();
        if chars.is_empty() {
            columns.push(Vec::new());
            continue;
        }
        let mut index = 0;
        while index < chars.len() {
            let end = (index + max_rows).min(chars.len());
            columns.push(chars[index..end].to_vec());
            index = end;
        }
    }
    if columns.is_empty() {
        columns.push(Vec::new());
    }

    let mut glyphs = Vec::new();
    for (column_index, column) in columns.iter().enumerate() {
        let x = width - cell - column_index as f32 * column_advance;
        let block = column.len() as f32 * char_advance;
        let offset = match align {
            "left" => 0.0,
            "right" => height - block,
            _ => (height - block) / 2.0,
        };
        for (row_index, character) in column.iter().enumerate() {
            glyphs.push((
                character.to_string(),
                x,
                offset + row_index as f32 * char_advance,
                character.is_ascii_alphanumeric(),
            ));
        }
    }
    (glyphs, cell)
}

fn draw_vertical_text(
    layer: &mut RgbaImage,
    item: &Value,
    ox: f32,
    oy: f32,
    width: f32,
    height: f32,
    fonts: &mut FontCache,
) {
    let text = value_str(item, "text", "");
    let family = value_str(item, "fontFamily", "DejaVu Sans");
    let size = value_f32(item, "fontSize", 24.0).max(4.0);
    let bold = value_bool(item, "bold", false);
    let italic = value_bool(item, "italic", false);
    let opacity = value_f32(item, "opacity", 1.0).clamp(0.0, 1.0);
    let mut color = parse_color(&value_str(item, "color", "#111111"), 255);
    let mut stroke_color = parse_color(&value_str(item, "strokeColor", "#ffffff"), 255);
    color[3] = (color[3] as f32 * opacity).round() as u8;
    stroke_color[3] = (stroke_color[3] as f32 * opacity).round() as u8;
    let stroke_width = value_f32(item, "strokeWidth", 0.0).max(0.0);
    let shadow = value_bool(item, "shadow", false);
    let align = value_str(item, "align", "center");
    let line_spacing = value_f32(item, "lineSpacing", 1.15).max(0.6);
    let letter_spacing = value_f32(item, "letterSpacing", 0.0);
    let (glyphs, cell) = vertical_glyphs(
        &text,
        width,
        height,
        size,
        line_spacing,
        letter_spacing,
        &align,
    );

    let Some(font) = fonts.get(&family, bold, italic) else {
        return;
    };
    let scale = PxScale::from(size);
    let scaled = font.as_scaled(scale);
    let ascent = scaled.ascent();
    let descent = scaled.descent();

    for (character, gx, gy, rotate) in glyphs {
        let cell_size = cell.round().max(4.0) as u32;
        let mut glyph_layer = RgbaImage::new(cell_size, cell_size);
        let advance = measure(&font, scale, &character, 0.0);
        let baseline = (cell + ascent - descent) / 2.0;
        let start_x = ((cell - advance) / 2.0).max(0.0);
        if shadow {
            draw_text_run(
                &mut glyph_layer,
                start_x + 2.0,
                baseline + 2.0,
                &font,
                scale,
                [0, 0, 0, 150],
                &character,
                0.0,
            );
        }
        if stroke_width > 0.2 {
            for (dx, dy) in [
                (-stroke_width, 0.0),
                (stroke_width, 0.0),
                (0.0, -stroke_width),
                (0.0, stroke_width),
            ] {
                draw_text_run(
                    &mut glyph_layer,
                    start_x + dx,
                    baseline + dy,
                    &font,
                    scale,
                    stroke_color,
                    &character,
                    0.0,
                );
            }
        }
        draw_text_run(
            &mut glyph_layer,
            start_x,
            baseline,
            &font,
            scale,
            color,
            &character,
            0.0,
        );
        if rotate {
            glyph_layer = rotate_rgba(&glyph_layer, 90.0);
        }
        blend_layer(
            layer,
            &glyph_layer,
            (ox + gx).round() as i32,
            (oy + gy).round() as i32,
        );
    }
}

fn draw_text_item(
    layer: &mut RgbaImage,
    item: &Value,
    ox: f32,
    oy: f32,
    width: f32,
    height: f32,
    fonts: &mut FontCache,
) {
    let text = value_str(item, "text", "");
    let family = value_str(item, "fontFamily", "DejaVu Sans");
    let size = value_f32(item, "fontSize", 24.0).max(4.0);
    let bold = value_bool(item, "bold", false);
    let italic = value_bool(item, "italic", false);
    let opacity = value_f32(item, "opacity", 1.0).clamp(0.0, 1.0);
    let mut color = parse_color(&value_str(item, "color", "#111111"), 255);
    let mut stroke_color = parse_color(&value_str(item, "strokeColor", "#ffffff"), 255);
    color[3] = (color[3] as f32 * opacity).round() as u8;
    stroke_color[3] = (stroke_color[3] as f32 * opacity).round() as u8;
    let stroke_width = value_f32(item, "strokeWidth", 0.0).max(0.0);
    let shadow = value_bool(item, "shadow", false);
    let align = value_str(item, "align", "center");
    let line_spacing = value_f32(item, "lineSpacing", 1.15).max(0.6);
    let letter_spacing = value_f32(item, "letterSpacing", 0.0);
    let background = parse_color(&value_str(item, "bgColor", "#ffffff"), 255);
    let background_alpha = (value_u32(item, "bgAlpha", 0).min(255) as f32 * opacity).round() as u8;

    if background_alpha > 0 {
        let radius = 12.0f32;
        let wu = width.round().max(1.0) as u32;
        let hu = height.round().max(1.0) as u32;
        for y in 0..hu {
            for x in 0..wu {
                let coverage = rounded_point(x as f32 + 0.5, y as f32 + 0.5, width, height, radius);
                blend_at(
                    layer,
                    ox.round() as i32 + x as i32,
                    oy.round() as i32 + y as i32,
                    [
                        background[0],
                        background[1],
                        background[2],
                        background_alpha,
                    ],
                    coverage,
                );
            }
        }
    }

    if value_str(item, "direction", "horizontal") == "vertical" {
        draw_vertical_text(layer, item, ox, oy, width, height, fonts);
        return;
    }

    let Some(font) = fonts.get(&family, bold, italic) else {
        return;
    };
    let scale = PxScale::from(size);
    let scaled_font = font.as_scaled(scale);
    let ascent = scaled_font.ascent();
    let descent = scaled_font.descent();
    let line_gap = scaled_font.line_gap();
    let line_height = (ascent - descent + line_gap) * line_spacing;
    let lines = wrap_text(
        &font,
        scale,
        &text,
        (width - 12.0).max(10.0),
        letter_spacing,
    );
    let total_height = line_height * lines.len() as f32;
    let mut baseline = oy + (height - total_height) / 2.0 + ascent;

    for line in &lines {
        let line_width = measure(&font, scale, line, letter_spacing);
        let x = match align.as_str() {
            "left" => ox + 6.0,
            "right" => ox + width - 6.0 - line_width,
            _ => ox + (width - line_width) / 2.0,
        };
        if shadow {
            draw_text_run(
                layer,
                x + 3.0,
                baseline + 3.0,
                &font,
                scale,
                [0, 0, 0, 150],
                line,
                letter_spacing,
            );
        }
        if stroke_width > 0.2 {
            let offsets = [
                (-stroke_width, 0.0),
                (stroke_width, 0.0),
                (0.0, -stroke_width),
                (0.0, stroke_width),
                (-stroke_width, -stroke_width),
                (stroke_width, -stroke_width),
                (-stroke_width, stroke_width),
                (stroke_width, stroke_width),
            ];
            for (dx, dy) in offsets {
                draw_text_run(
                    layer,
                    x + dx,
                    baseline + dy,
                    &font,
                    scale,
                    stroke_color,
                    line,
                    letter_spacing,
                );
            }
        }
        draw_text_run(
            layer,
            x,
            baseline,
            &font,
            scale,
            color,
            line,
            letter_spacing,
        );
        baseline += line_height;
    }
}

fn rotate_rgba(source: &RgbaImage, angle_degrees: f32) -> RgbaImage {
    let angle = angle_degrees.to_radians();
    let (sin, cos) = angle.sin_cos();
    let width = source.width() as f32;
    let height = source.height() as f32;
    let new_width = (width * cos.abs() + height * sin.abs()).ceil().max(1.0) as u32;
    let new_height = (width * sin.abs() + height * cos.abs()).ceil().max(1.0) as u32;
    let mut output = RgbaImage::new(new_width, new_height);
    let cx = width / 2.0;
    let cy = height / 2.0;
    let ncx = new_width as f32 / 2.0;
    let ncy = new_height as f32 / 2.0;

    for y in 0..new_height {
        for x in 0..new_width {
            let dx = x as f32 + 0.5 - ncx;
            let dy = y as f32 + 0.5 - ncy;
            let sx = cos * dx + sin * dy + cx - 0.5;
            let sy = -sin * dx + cos * dy + cy - 0.5;
            if sx < 0.0 || sy < 0.0 || sx >= width - 1.0 || sy >= height - 1.0 {
                continue;
            }
            let x0 = sx.floor() as u32;
            let y0 = sy.floor() as u32;
            let fx = sx - x0 as f32;
            let fy = sy - y0 as f32;
            let p00 = source.get_pixel(x0, y0);
            let p10 = source.get_pixel((x0 + 1).min(source.width() - 1), y0);
            let p01 = source.get_pixel(x0, (y0 + 1).min(source.height() - 1));
            let p11 = source.get_pixel(
                (x0 + 1).min(source.width() - 1),
                (y0 + 1).min(source.height() - 1),
            );
            let mut pixel = Rgba([0u8; 4]);
            for channel in 0..4 {
                let top = p00[channel] as f32 * (1.0 - fx) + p10[channel] as f32 * fx;
                let bottom = p01[channel] as f32 * (1.0 - fx) + p11[channel] as f32 * fx;
                pixel[channel] = (top * (1.0 - fy) + bottom * fy).round() as u8;
            }
            output.put_pixel(x, y, pixel);
        }
    }
    output
}

fn blend_layer(target: &mut RgbaImage, layer: &RgbaImage, dx: i32, dy: i32) {
    for y in 0..layer.height() as i32 {
        let ty = dy + y;
        if ty < 0 || ty >= target.height() as i32 {
            continue;
        }
        for x in 0..layer.width() as i32 {
            let tx = dx + x;
            if tx < 0 || tx >= target.width() as i32 {
                continue;
            }
            let source = *layer.get_pixel(x as u32, y as u32);
            if source[3] == 0 {
                continue;
            }
            let target_pixel = target.get_pixel_mut(tx as u32, ty as u32);
            blend_rgba(target_pixel, source.0);
        }
    }
}

pub fn render_items(target: &mut RgbaImage, items: &[Value], offset_y: i32, fonts: &mut FontCache) {
    for item in items {
        let kind = value_str(item, "kind", "");
        if kind.is_empty() || !value_bool(item, "visible", true) {
            continue;
        }
        let x = value_f32(item, "x", 0.0);
        let y = value_f32(item, "y", 0.0);
        let width = value_f32(item, "w", 100.0).max(1.0);
        let height = value_f32(item, "h", 100.0).max(1.0);
        let rotation = value_f32(item, "rotation", 0.0);
        let stroke_width = value_f32(item, "strokeWidth", 0.0).max(0.0);
        let pad = (16.0 + stroke_width * 2.0).ceil();

        let layer_width = (width + pad * 2.0).ceil().max(1.0) as u32;
        let layer_height = (height + pad * 2.0).ceil().max(1.0) as u32;
        let mut layer = RgbaImage::new(layer_width, layer_height);

        match kind.as_str() {
            "text" => draw_text_item(&mut layer, item, pad, pad, width, height, fonts),
            "line" => draw_shape(&mut layer, item, pad, pad, width, height),
            _ => draw_shape(&mut layer, item, pad, pad, width, height),
        }

        let (final_layer, dx, dy) = if rotation.abs() > 0.01 {
            let rotated = rotate_rgba(&layer, rotation);
            let center_x = x + width / 2.0;
            let center_y = y + height / 2.0;
            (
                rotated.clone(),
                (center_x - rotated.width() as f32 / 2.0).round() as i32,
                (center_y - offset_y as f32 - rotated.height() as f32 / 2.0).round() as i32,
            )
        } else {
            (
                layer.clone(),
                (x - pad).round() as i32,
                (y - offset_y as f32 - pad).round() as i32,
            )
        };

        blend_layer(target, &final_layer, dx, dy);
    }
}
