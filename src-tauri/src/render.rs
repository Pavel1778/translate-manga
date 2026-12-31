use crate::util::{blend_rgba_bytes, parse_color, value_bool, value_f32, value_str, value_u32};
use ab_glyph::{Font, FontArc, FontVec, PxScale, ScaleFont};
use image::RgbaImage;
use serde_json::Value;

#[derive(Clone, Debug)]
struct Gradient {
    stops: Vec<(f32, [u8; 4])>,
    angle: f32,
}

fn parse_gradient(item: &Value) -> Option<Gradient> {
    let gradient = item.get("gradient")?;
    let stops = gradient.get("stops")?.as_array()?;
    let mut parsed = Vec::new();
    for stop in stops {
        let offset = stop.get("offset")?.as_f64()? as f32;
        let color = stop.get("color")?.as_str()?;
        parsed.push((offset.clamp(0.0, 1.0), parse_color(color, 255)));
    }
    if parsed.is_empty() {
        return None;
    }
    parsed.sort_by(|a, b| a.0.total_cmp(&b.0));
    let angle = gradient
        .get("angle")
        .and_then(|value| value.as_f64())
        .unwrap_or(90.0) as f32;
    Some(Gradient {
        stops: parsed,
        angle,
    })
}

fn lerp_u8(a: u8, b: u8, t: f32) -> u8 {
    (a as f32 + (b as f32 - a as f32) * t)
        .round()
        .clamp(0.0, 255.0) as u8
}

fn gradient_color(
    gradient: &Gradient,
    x: f32,
    y: f32,
    width: f32,
    height: f32,
    opacity: f32,
) -> [u8; 4] {
    let radians = gradient.angle.to_radians();
    let dx = radians.cos();
    let dy = radians.sin();
    let half = (dx.abs() * width + dy.abs() * height) / 2.0;
    let start_x = width / 2.0 - dx * half;
    let start_y = height / 2.0 - dy * half;
    let end_x = width / 2.0 + dx * half;
    let end_y = height / 2.0 + dy * half;
    let vx = end_x - start_x;
    let vy = end_y - start_y;
    let length_squared = vx * vx + vy * vy;
    let t = if length_squared <= 0.000001 {
        0.0
    } else {
        (((x - start_x) * vx + (y - start_y) * vy) / length_squared).clamp(0.0, 1.0)
    };

    let first = gradient.stops[0];
    let last = gradient.stops[gradient.stops.len() - 1];
    let mut color = if t <= first.0 {
        first.1
    } else if t >= last.0 {
        last.1
    } else {
        let mut left = first;
        let mut right = last;
        for index in 1..gradient.stops.len() {
            if gradient.stops[index].0 >= t {
                left = gradient.stops[index - 1];
                right = gradient.stops[index];
                break;
            }
        }
        let span = right.0 - left.0;
        let local = if span <= 0.000001 {
            0.0
        } else {
            (t - left.0) / span
        };
        [
            lerp_u8(left.1[0], right.1[0], local),
            lerp_u8(left.1[1], right.1[1], local),
            lerp_u8(left.1[2], right.1[2], local),
            lerp_u8(left.1[3], right.1[3], local),
        ]
    };
    color[3] = (color[3] as f32 * opacity).round().clamp(0.0, 255.0) as u8;
    color
}

use std::collections::HashMap;
use std::sync::{Arc, OnceLock};

/// Comic-style font bundled with the app. Comic Neue has no Cyrillic glyphs at
/// all, so every Russian character used to render as a `.notdef` box; Balsamiq
/// Sans keeps the hand-drawn look and covers Latin, Cyrillic and punctuation.
pub const BUNDLED_FONT_FAMILY: &str = "Balsamiq Sans";
pub const FALLBACK_FONT_FAMILY: &str = "DejaVu Sans";

const BUNDLED_REGULAR: &[u8] = include_bytes!("../assets/fonts/BalsamiqSans-Regular.ttf");
const BUNDLED_BOLD: &[u8] = include_bytes!("../assets/fonts/BalsamiqSans-Bold.ttf");

pub struct FontCache {
    db: Arc<fontdb::Database>,
    cache: HashMap<String, FontArc>,
}

impl FontCache {
    pub fn new() -> Self {
        // System font discovery is expensive and identical for every worker.
        // Share one read-only database; each cache only owns its resolved fonts.
        static SYSTEM_FONTS: OnceLock<Arc<fontdb::Database>> = OnceLock::new();
        let db = SYSTEM_FONTS
            .get_or_init(|| {
                let mut db = fontdb::Database::new();
                db.load_system_fonts();
                // Load the bundled faces explicitly: a fresh sandbox may have no
                // Comic-like family installed, and a name-only query would then
                // silently fall back to a font without Cyrillic coverage.
                db.load_font_data(BUNDLED_REGULAR.to_vec());
                db.load_font_data(BUNDLED_BOLD.to_vec());
                Arc::new(db)
            })
            .clone();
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
        names.sort_by_key(|left| left.to_lowercase());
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

    /// Resolves a font that actually contains every glyph in `text`. A missing
    /// family or a subset font (Comic Neue ships without Cyrillic) must never
    /// reach the rasterizer, where each absent glyph becomes a `.notdef` box.
    pub fn get_for_text(
        &mut self,
        family: &str,
        bold: bool,
        italic: bool,
        text: &str,
    ) -> Option<FontArc> {
        let mut best: Option<(FontArc, usize)> = None;
        for candidate in [family, BUNDLED_FONT_FAMILY, FALLBACK_FONT_FAMILY] {
            let Some(font) = self.get(candidate, bold, italic) else {
                continue;
            };
            let missing = missing_glyphs(&font, text);
            if missing == 0 {
                return Some(font);
            }
            if best
                .as_ref()
                .map(|(_, fewest)| missing < *fewest)
                .unwrap_or(true)
            {
                best = Some((font, missing));
            }
        }
        best.map(|(font, _)| font)
    }

    /// Number of non-whitespace characters the resolved font cannot draw.
    pub fn missing_glyphs(&mut self, family: &str, bold: bool, italic: bool, text: &str) -> usize {
        self.get(family, bold, italic)
            .map(|font| missing_glyphs(&font, text))
            .unwrap_or_else(|| text.chars().filter(|ch| !ch.is_whitespace()).count())
    }
}

fn missing_glyphs(font: &FontArc, text: &str) -> usize {
    text.chars()
        .filter(|character| !character.is_whitespace() && !character.is_control())
        .filter(|character| font.glyph_id(*character).0 == 0)
        .count()
}

impl Default for FontCache {
    fn default() -> Self {
        Self::new()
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
    let width = layer.width() as usize;
    let offset = (y as usize * width + x as usize) * 4;
    let raw = layer.as_mut();
    blend_rgba_bytes(
        &mut raw[offset..offset + 4],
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
    let width = layer.width() as usize;
    let offset = (y as usize * width + x as usize) * 4;
    let raw = layer.as_mut();
    let alpha = (raw[offset + 3] as f32 * (1.0 - coverage.clamp(0.0, 1.0))).round();
    raw[offset + 3] = alpha.clamp(0.0, 255.0) as u8;
}

fn draw_shape(layer: &mut RgbaImage, item: &Value, ox: f32, oy: f32, width: f32, height: f32) {
    let kind = value_str(item, "kind", "rect");
    let fill = parse_color(&value_str(item, "fill", "#00000000"), 255);
    let stroke = parse_color(&value_str(item, "stroke", "#111111"), 255);
    let stroke_width = value_f32(item, "strokeWidth", 3.0).max(0.0);
    let radius = value_f32(item, "radius", 16.0);
    let opacity = value_f32(item, "opacity", 1.0).clamp(0.0, 1.0);
    let gradient = parse_gradient(item);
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

    if kind == "line" {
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
            let fill_px = match &gradient {
                Some(gradient) => gradient_color(gradient, px, py, w, h, opacity),
                None => fill,
            };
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
                if fill_px[3] > 0 {
                    blend_at(layer, ox_i + x as i32, oy_i + y as i32, fill_px, inner);
                } else {
                    clear_at(layer, ox_i + x as i32, oy_i + y as i32, inner);
                }
            } else if fill_px[3] > 0 {
                blend_at(layer, ox_i + x as i32, oy_i + y as i32, fill_px, coverage);
            }
        }
    }
}

fn measure_spaced(font: &FontArc, scale: PxScale, text: &str, spacing: f32) -> f32 {
    let scaled = font.as_scaled(scale);
    let count = text.chars().count() as f32;
    text.chars()
        .map(|character| scaled.h_advance(font.glyph_id(character)))
        .sum::<f32>()
        + spacing * (count - 1.0).max(0.0)
}

fn wrap_text(
    font: &FontArc,
    scale: PxScale,
    text: &str,
    max_width: f32,
    spacing: f32,
) -> Vec<String> {
    wrap_with_measure(text, max_width, |candidate| {
        measure_spaced(font, scale, candidate, spacing)
    })
}

/// Han, kana and fullwidth forms break between characters; Korean keeps spaces.
fn is_cjk(character: char) -> bool {
    matches!(
        character as u32,
        0x2E80..=0x2FDF
            | 0x3000..=0x30FF
            | 0x31C0..=0x33FF
            | 0x3400..=0x4DBF
            | 0x4E00..=0x9FFF
            | 0xF900..=0xFAFF
            | 0xFE30..=0xFE4F
            | 0xFF00..=0xFF9F
            | 0x20000..=0x3FFFF
    )
}

/// Characters that must not open a line (closing punctuation, small kana marks).
fn is_no_line_start(character: char) -> bool {
    matches!(
        character,
        ')' | ']'
            | '}'
            | '）'
            | '］'
            | '｝'
            | '」'
            | '』'
            | '】'
            | '〉'
            | '》'
            | '〕'
            | '〗'
            | '”'
            | '’'
            | '、'
            | '。'
            | '，'
            | '．'
            | '！'
            | '？'
            | '：'
            | '；'
            | '…'
            | '・'
            | ','
            | '.'
            | '!'
            | '?'
            | ':'
            | ';'
            | '々'
            | '〻'
            | 'ゝ'
            | 'ゞ'
            | 'ヽ'
            | 'ヾ'
            | '〃'
            | '｡'
            | '､'
            | '･'
            | '％'
    )
}

/// Characters that must not close a line (opening punctuation and quotes).
fn is_no_line_end(character: char) -> bool {
    matches!(
        character,
        '(' | '['
            | '{'
            | '（'
            | '［'
            | '｛'
            | '「'
            | '『'
            | '【'
            | '〈'
            | '《'
            | '〔'
            | '〖'
            | '“'
            | '‘'
            | '＂'
    )
}

/// Whether a line may end after `chars[index]`, mirroring Konva's `wrap="word"`
/// so the editor and the exported render break lines identically.
fn is_break_after(chars: &[char], index: usize) -> bool {
    let current = chars[index];
    let next = chars.get(index + 1).copied();
    if current == ' ' || next == Some(' ') {
        return true;
    }
    if current == '-' && next != Some('-') {
        return true;
    }
    match next {
        Some(next) => {
            (is_cjk(current) || is_cjk(next)) && !is_no_line_start(next) && !is_no_line_end(current)
        }
        None => false,
    }
}

/// Greedy wrap with Konva-compatible break opportunities: spaces, dashes and
/// CJK character boundaries (with kinsoku rules). A token wider than the box is
/// split between characters instead of overflowing it.
pub(crate) fn wrap_with_measure(
    text: &str,
    max_width: f32,
    measure: impl Fn(&str) -> f32,
) -> Vec<String> {
    let mut lines = Vec::new();
    for raw in text.split('\n') {
        if raw.is_empty() {
            lines.push(String::new());
            continue;
        }
        let chars: Vec<char> = raw.chars().collect();
        let total = measure(raw);
        if total <= max_width {
            lines.push(raw.to_string());
            continue;
        }
        let per_line = ((chars.len() as f32 * max_width / total.max(0.001)).ceil() as usize).max(1);
        let mut start = 0;
        while start < chars.len() {
            let slice = |end: usize| -> String { chars[start..end].iter().collect() };
            let fits = |end: usize| measure(&slice(end)) <= max_width;
            let mut low = start;
            let mut high = (start + per_line).min(chars.len());
            while fits(high) {
                low = high;
                if high == chars.len() {
                    break;
                }
                high = (high + (high - start)).min(chars.len());
            }
            while high - low > 1 {
                let middle = (low + high) / 2;
                if fits(middle) {
                    low = middle;
                } else {
                    high = middle;
                }
            }
            if low == start {
                // Not even one character fits; keep it rather than drop text.
                low = start + 1;
            }
            if low == chars.len() {
                lines.push(slice(low).trim_end().to_string());
                break;
            }
            let mut end = low;
            let mut index = low - 1;
            loop {
                if is_break_after(&chars, index) {
                    end = index + 1;
                    break;
                }
                if index == start {
                    break;
                }
                index -= 1;
            }
            lines.push(slice(end).trim_end().to_string());
            start = end;
            while start < chars.len() && chars[start].is_whitespace() {
                start += 1;
            }
        }
    }
    if lines.is_empty() {
        lines.push(String::new());
    }
    lines
}

/// A text block laid out with the renderer's own wrap rules and metrics.
#[derive(Clone, Debug, serde::Serialize, serde::Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct TextLayout {
    pub size: f32,
    pub line_height: f32,
    pub lines: Vec<String>,
    pub block_width: f32,
    pub block_height: f32,
    pub fits: bool,
}

/// Lay `text` out in a `max_width` x `max_height` box, shrinking from
/// `max_size` to `min_size` until the block fits. This is the single layout
/// used both to verify a placement and to draw it: `draw_text_item` accepts the
/// returned `lines` verbatim, so a verified block cannot be re-wrapped
/// differently at render time.
// The layout entry point takes the full set of text-placement parameters
// (font, box, alignment, line height, padding, limits); splitting them into a
// struct would only add indirection at every call site.
#[allow(clippy::too_many_arguments)]
pub fn layout_text(
    font: &FontArc,
    text: &str,
    max_width: f32,
    max_height: f32,
    line_spacing: f32,
    letter_spacing: f32,
    min_size: f32,
    max_size: f32,
) -> TextLayout {
    let min_size = min_size.max(4.0);
    let line_spacing = line_spacing.max(0.6);
    let max_width = max_width.max(1.0);
    let mut size = max_size.max(min_size);
    while size > min_size {
        let scale = PxScale::from(size);
        let scaled = font.as_scaled(scale);
        let line_height = (scaled.ascent() - scaled.descent() + scaled.line_gap()) * line_spacing;
        let lines = wrap_text(font, scale, text, max_width, letter_spacing);
        let block_width = lines
            .iter()
            .map(|line| measure_spaced(font, scale, line, letter_spacing))
            .fold(0.0f32, f32::max);
        let block_height = line_height * lines.len() as f32;
        if block_height <= max_height + 0.5 && block_width <= max_width + 0.5 {
            return TextLayout {
                size,
                line_height,
                lines,
                block_width,
                block_height,
                fits: true,
            };
        }
        size -= 0.5;
    }
    let scale = PxScale::from(min_size);
    let scaled = font.as_scaled(scale);
    let line_height = (scaled.ascent() - scaled.descent() + scaled.line_gap()) * line_spacing;
    let lines = wrap_text(font, scale, text, max_width, letter_spacing);
    let block_width = lines
        .iter()
        .map(|line| measure_spaced(font, scale, line, letter_spacing))
        .fold(0.0f32, f32::max);
    let block_height = line_height * lines.len() as f32;
    TextLayout {
        size: min_size,
        line_height,
        lines,
        block_width,
        block_height,
        fits: block_height <= max_height + 0.5 && block_width <= max_width + 0.5,
    }
}

/// Largest font size (in 0.5 px steps) whose real glyph metrics fit `text`
/// inside the given box. `autoFit` in the renderer uses an estimated glyph
/// ratio; this helper measures the actual face so the pipeline can pick a size
/// that fills the bubble without overflowing or splitting words.
pub fn fit_font_size(
    font: &FontArc,
    text: &str,
    max_width: f32,
    max_height: f32,
    line_spacing: f32,
    min_size: f32,
    max_size: f32,
) -> f32 {
    layout_text(
        font,
        text,
        max_width,
        max_height,
        line_spacing,
        0.0,
        min_size,
        max_size,
    )
    .size
}

#[allow(clippy::too_many_arguments)]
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

#[allow(clippy::too_many_arguments)]
fn draw_text_run_gradient(
    layer: &mut RgbaImage,
    x: f32,
    baseline: f32,
    font: &FontArc,
    scale: PxScale,
    text: &str,
    spacing: f32,
    gradient: &Gradient,
    ox: f32,
    oy: f32,
    width: f32,
    height: f32,
    opacity: f32,
) {
    let scaled = font.as_scaled(scale);
    let mut pen_x = x;
    for character in text.chars() {
        let glyph_id = font.glyph_id(character);
        let advance = scaled.h_advance(glyph_id);
        let color = gradient_color(
            gradient,
            pen_x + advance / 2.0 - ox,
            baseline - (scaled.ascent() + scaled.descent()) / 2.0 - oy,
            width,
            height,
            opacity,
        );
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
        pen_x += advance + spacing;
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

fn estimate_line_count(text: &str, width: f32, font_size: f32, glyph_ratio: f32) -> usize {
    let char_width = (font_size * glyph_ratio).max(1.0);
    wrap_with_measure(text, width, |candidate| {
        candidate.chars().count() as f32 * char_width
    })
    .len()
}

fn estimate_vertical_columns(
    text: &str,
    height: f32,
    font_size: f32,
    line_spacing: f32,
    letter_spacing: f32,
) -> usize {
    let cell = font_size.max(4.0);
    let char_advance = (cell * 0.6).max(cell * line_spacing + letter_spacing);
    let max_rows = ((height / char_advance).floor() as i32).max(1) as usize;
    text.split('\n')
        .map(|paragraph| {
            let length = paragraph.chars().count();
            if length == 0 {
                1
            } else {
                length.div_ceil(max_rows)
            }
        })
        .sum::<usize>()
        .max(1)
}

/// Mirrors `effectiveFontSize` in `src/lib/textMetrics.ts` so the canvas and
/// exported images shrink text identically. A missing `autoFit` means enabled.
fn effective_font_size(item: &Value, width: f32, height: f32) -> f32 {
    let size = value_f32(item, "fontSize", 24.0).max(4.0);
    if item.get("autoFit").and_then(|value| value.as_bool()) == Some(false) {
        return size;
    }
    let padding = value_f32(item, "padding", 10.0).max(0.0);
    let available_width = (width - padding * 2.0).max(1.0);
    let available_height = (height - padding * 2.0).max(1.0);
    let line_spacing = value_f32(item, "lineSpacing", 1.15).max(0.6);
    let letter_spacing = value_f32(item, "letterSpacing", 0.0);
    let text = value_str(item, "text", "");
    let vertical = value_str(item, "direction", "horizontal") == "vertical";
    let glyph_ratio = if value_bool(item, "bold", false) {
        0.64
    } else {
        0.56
    };
    let mut size = size;
    while size > 6.0 {
        let fits = if vertical {
            let cell = size.max(4.0);
            let char_advance = (cell * 0.6).max(cell * line_spacing + letter_spacing);
            let column_advance = cell.max(cell * line_spacing + letter_spacing);
            let columns = estimate_vertical_columns(
                &text,
                available_height,
                size,
                line_spacing,
                letter_spacing,
            );
            columns as f32 * column_advance <= available_width && char_advance <= available_height
        } else {
            estimate_line_count(&text, available_width, size, glyph_ratio) as f32
                * size
                * line_spacing
                <= available_height
        };
        if fits {
            break;
        }
        size -= 1.0;
    }
    size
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
    let size = effective_font_size(item, width, height);
    let bold = value_bool(item, "bold", false);
    let italic = value_bool(item, "italic", false);
    let opacity = value_f32(item, "opacity", 1.0).clamp(0.0, 1.0);
    let mut color = parse_color(&value_str(item, "color", "#111111"), 255);
    let mut stroke_color = parse_color(&value_str(item, "strokeColor", "#ffffff"), 255);
    color[3] = (color[3] as f32 * opacity).round() as u8;
    stroke_color[3] = (stroke_color[3] as f32 * opacity).round() as u8;
    let gradient = parse_gradient(item);
    let stroke_width = value_f32(item, "strokeWidth", 0.0).max(0.0);
    let shadow = value_bool(item, "shadow", false);
    let shadow_color = [0, 0, 0, (150.0 * opacity).round() as u8];
    let align = value_str(item, "align", "center");
    let line_spacing = value_f32(item, "lineSpacing", 1.15).max(0.6);
    let letter_spacing = value_f32(item, "letterSpacing", 0.0);
    let padding = value_f32(item, "padding", 10.0).max(0.0);
    let inner_width = (width - padding * 2.0).max(1.0);
    let inner_height = (height - padding * 2.0).max(1.0);
    let (glyphs, cell) = vertical_glyphs(
        &text,
        inner_width,
        inner_height,
        size,
        line_spacing,
        letter_spacing,
        &align,
    );

    let Some(font) = fonts.get_for_text(&family, bold, italic, &text) else {
        return;
    };
    let scale = PxScale::from(size);
    let scaled = font.as_scaled(scale);
    let ascent = scaled.ascent();
    let descent = scaled.descent();

    for (character, gx, gy, rotate) in glyphs {
        let cell_size = cell.round().max(4.0) as u32;
        let mut glyph_layer = RgbaImage::new(cell_size, cell_size);
        let advance = measure_spaced(&font, scale, &character, 0.0);
        let baseline = (cell + ascent - descent) / 2.0;
        let start_x = ((cell - advance) / 2.0).max(0.0);
        if shadow {
            draw_text_run(
                &mut glyph_layer,
                start_x + 2.0,
                baseline + 2.0,
                &font,
                scale,
                shadow_color,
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
        let fill_color = match &gradient {
            Some(gradient) => gradient_color(
                gradient,
                padding + gx + cell / 2.0,
                padding + gy + cell / 2.0,
                width,
                height,
                opacity,
            ),
            None => color,
        };
        draw_text_run(
            &mut glyph_layer,
            start_x,
            baseline,
            &font,
            scale,
            fill_color,
            &character,
            0.0,
        );
        if rotate {
            glyph_layer = rotate_rgba(&glyph_layer, 90.0);
        }
        blend_layer(
            layer,
            &glyph_layer,
            (ox + padding + gx).round() as i32,
            (oy + padding + gy).round() as i32,
        );
    }
}

/// Lines already verified by `layout_text`/`textfit`. When present the renderer
/// draws exactly these lines instead of re-wrapping, so verification and output
/// cannot disagree.
fn precomputed_lines(item: &Value) -> Option<Vec<String>> {
    let lines: Vec<String> = item
        .get("lines")?
        .as_array()?
        .iter()
        .filter_map(|line| line.as_str().map(str::to_string))
        .collect();
    if lines.is_empty() {
        None
    } else {
        Some(lines)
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
    let size = effective_font_size(item, width, height);
    let bold = value_bool(item, "bold", false);
    let italic = value_bool(item, "italic", false);
    let opacity = value_f32(item, "opacity", 1.0).clamp(0.0, 1.0);
    let mut color = parse_color(&value_str(item, "color", "#111111"), 255);
    let mut stroke_color = parse_color(&value_str(item, "strokeColor", "#ffffff"), 255);
    color[3] = (color[3] as f32 * opacity).round() as u8;
    stroke_color[3] = (stroke_color[3] as f32 * opacity).round() as u8;
    let gradient = parse_gradient(item);
    let stroke_width = value_f32(item, "strokeWidth", 0.0).max(0.0);
    let shadow = value_bool(item, "shadow", false);
    let shadow_color = [0, 0, 0, (150.0 * opacity).round() as u8];
    let align = value_str(item, "align", "center");
    let line_spacing = value_f32(item, "lineSpacing", 1.15).max(0.6);
    let padding = value_f32(item, "padding", 10.0).max(0.0);
    let letter_spacing = value_f32(item, "letterSpacing", 0.0);
    let underline = value_bool(item, "underline", false);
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

    let highlight = parse_color(&value_str(item, "highlightColor", "#ffe066"), 255);
    let highlight_alpha =
        (value_u32(item, "highlightAlpha", 0).min(255) as f32 * opacity).round() as u8;
    if highlight_alpha > 0 {
        let radius = 8.0f32;
        let hx = ox + padding;
        let hy = oy + padding;
        let hw = (width - padding * 2.0).max(1.0);
        let hh = (height - padding * 2.0).max(1.0);
        let wu = hw.round().max(1.0) as u32;
        let hu = hh.round().max(1.0) as u32;
        for y in 0..hu {
            for x in 0..wu {
                let coverage = rounded_point(x as f32 + 0.5, y as f32 + 0.5, hw, hh, radius);
                blend_at(
                    layer,
                    hx.round() as i32 + x as i32,
                    hy.round() as i32 + y as i32,
                    [highlight[0], highlight[1], highlight[2], highlight_alpha],
                    coverage,
                );
            }
        }
    }

    if value_str(item, "direction", "horizontal") == "vertical" {
        draw_vertical_text(layer, item, ox, oy, width, height, fonts);
        return;
    }

    let Some(font) = fonts.get_for_text(&family, bold, italic, &text) else {
        return;
    };
    let scale = PxScale::from(size);
    let scaled_font = font.as_scaled(scale);
    let ascent = scaled_font.ascent();
    let descent = scaled_font.descent();
    let line_gap = scaled_font.line_gap();
    let line_height = (ascent - descent + line_gap) * line_spacing;
    let lines = precomputed_lines(item).unwrap_or_else(|| {
        wrap_text(
            &font,
            scale,
            &text,
            (width - padding * 2.0).max(10.0),
            letter_spacing,
        )
    });
    let total_height = line_height * lines.len() as f32;
    let available_height = (height - padding * 2.0).max(1.0);
    let vertical_align = value_str(item, "verticalAlign", "middle");
    let block_top = match vertical_align.as_str() {
        "top" => oy + padding,
        "bottom" => oy + height - padding - total_height,
        _ => oy + padding + (available_height - total_height) / 2.0,
    };
    let mut baseline = block_top + ascent;

    for line in &lines {
        let line_width = measure_spaced(&font, scale, line, letter_spacing);
        let x = match align.as_str() {
            "left" => ox + padding,
            "right" => ox + width - padding - line_width,
            _ => ox + (width - line_width) / 2.0,
        };
        if shadow {
            draw_text_run(
                layer,
                x + 3.0,
                baseline + 3.0,
                &font,
                scale,
                shadow_color,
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
        match &gradient {
            Some(gradient) => draw_text_run_gradient(
                layer,
                x,
                baseline,
                &font,
                scale,
                line,
                letter_spacing,
                gradient,
                ox,
                oy,
                width,
                height,
                opacity,
            ),
            None => draw_text_run(
                layer,
                x,
                baseline,
                &font,
                scale,
                color,
                line,
                letter_spacing,
            ),
        }
        if underline {
            let thickness = (size * 0.07).max(1.0);
            let start_x = x.round() as i32;
            let start_y = (baseline + size * 0.12).round() as i32;
            for dy in 0..thickness.max(1.0) as i32 {
                for dx in 0..line_width.round().max(1.0) as i32 {
                    let underline_color = match &gradient {
                        Some(gradient) => gradient_color(
                            gradient,
                            (start_x + dx) as f32 - ox,
                            (start_y + dy) as f32 - oy,
                            width,
                            height,
                            opacity,
                        ),
                        None => color,
                    };
                    blend_at(layer, start_x + dx, start_y + dy, underline_color, 1.0);
                }
            }
        }
        baseline += line_height;
    }
}

fn rotate_rgba(source: &RgbaImage, angle_degrees: f32) -> RgbaImage {
    let angle = angle_degrees.to_radians();
    let (sin, cos) = angle.sin_cos();
    let width = source.width() as f32;
    let height = source.height() as f32;
    // cos(90°) is a tiny non-zero float, so a raw ceil() can add a phantom
    // row/column at right angles. Snap the size down by a sub-pixel epsilon.
    const SIZE_EPSILON: f32 = 1e-4;
    let new_width = (width * cos.abs() + height * sin.abs() - SIZE_EPSILON)
        .ceil()
        .max(1.0) as u32;
    let new_height = (width * sin.abs() + height * cos.abs() - SIZE_EPSILON)
        .ceil()
        .max(1.0) as u32;
    let mut output = RgbaImage::new(new_width, new_height);
    let cx = width / 2.0;
    let cy = height / 2.0;
    let ncx = new_width as f32 / 2.0;
    let ncy = new_height as f32 / 2.0;

    let source_raw = source.as_raw();
    let source_stride = source.width() as usize * 4;
    let output_stride = new_width as usize * 4;
    let max_x = source.width().saturating_sub(1);
    let max_y = source.height().saturating_sub(1);
    let output_raw = output.as_mut();
    for y in 0..new_height {
        let dy = y as f32 + 0.5 - ncy;
        let row = y as usize * output_stride;
        for x in 0..new_width {
            let dx = x as f32 + 0.5 - ncx;
            let sx = cos * dx + sin * dy + cx - 0.5;
            let sy = -sin * dx + cos * dy + cy - 0.5;
            // Sample edges by clamping half a pixel outside the source. The
            // old strict check dropped the entire right/bottom edge (visible on
            // 90°/180° turns); a raw `sx > width - 1.0` also loses the last
            // column to float error.
            if sx < -0.5 || sy < -0.5 || sx > width - 0.5 || sy > height - 0.5 {
                continue;
            }
            let x0 = sx.floor().clamp(0.0, max_x as f32) as u32;
            let y0 = sy.floor().clamp(0.0, max_y as f32) as u32;
            let fx = (sx - x0 as f32).clamp(0.0, 1.0);
            let fy = (sy - y0 as f32).clamp(0.0, 1.0);
            let x1 = (x0 + 1).min(max_x);
            let y1 = (y0 + 1).min(max_y);
            let p00 = y0 as usize * source_stride + x0 as usize * 4;
            let p10 = y0 as usize * source_stride + x1 as usize * 4;
            let p01 = y1 as usize * source_stride + x0 as usize * 4;
            let p11 = y1 as usize * source_stride + x1 as usize * 4;
            let target = row + x as usize * 4;
            for channel in 0..4 {
                let top = source_raw[p00 + channel] as f32 * (1.0 - fx)
                    + source_raw[p10 + channel] as f32 * fx;
                let bottom = source_raw[p01 + channel] as f32 * (1.0 - fx)
                    + source_raw[p11 + channel] as f32 * fx;
                output_raw[target + channel] = (top * (1.0 - fy) + bottom * fy).round() as u8;
            }
        }
    }
    output
}

fn blend_layer(target: &mut RgbaImage, layer: &RgbaImage, dx: i32, dy: i32) {
    let sx0 = (-dx).max(0).min(layer.width() as i32) as u32;
    let sx1 = (target.width() as i32 - dx).clamp(0, layer.width() as i32) as u32;
    let sy0 = (-dy).max(0).min(layer.height() as i32) as u32;
    let sy1 = (target.height() as i32 - dy).clamp(0, layer.height() as i32) as u32;
    if sx0 >= sx1 || sy0 >= sy1 {
        return;
    }
    let copy_width = (sx1 - sx0) as usize;
    let layer_stride = layer.width() as usize * 4;
    let target_stride = target.width() as usize * 4;
    let source = layer.as_raw();
    let destination = target.as_mut();
    for sy in sy0..sy1 {
        let ty = (dy + sy as i32) as usize;
        let tx = (dx + sx0 as i32) as usize;
        let from = sy as usize * layer_stride + sx0 as usize * 4;
        let to = ty * target_stride + tx * 4;
        let source_row = &source[from..from + copy_width * 4];
        let target_row = &mut destination[to..to + copy_width * 4];
        for (pixel, target_pixel) in source_row
            .as_chunks::<4>()
            .0
            .iter()
            .zip(target_row.as_chunks_mut::<4>().0)
        {
            if pixel[3] == 0 {
                continue;
            }
            blend_rgba_bytes(target_pixel, *pixel);
        }
    }
}

pub struct ItemLayer {
    pub image: RgbaImage,
    pub dx: i32,
    pub dy: i32,
}

/// Renders one item into its own transparent layer positioned in page coordinates.
/// Returns `None` for hidden or unknown items. The offset matches `render_items`.
pub fn render_item_layer(item: &Value, offset_y: i32, fonts: &mut FontCache) -> Option<ItemLayer> {
    let kind = value_str(item, "kind", "");
    if kind.is_empty() || !value_bool(item, "visible", true) {
        return None;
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

    let (image, dx, dy) = if rotation.abs() > 0.01 {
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

    Some(ItemLayer { image, dx, dy })
}

pub fn render_items(target: &mut RgbaImage, items: &[Value], offset_y: i32, fonts: &mut FontCache) {
    for item in items {
        if let Some(layer) = render_item_layer(item, offset_y, fonts) {
            blend_layer(target, &layer.image, layer.dx, layer.dy);
        }
    }
}

#[cfg(test)]
mod auto_fit_tests {
    use super::*;
    use image::Rgba;
    use serde_json::json;

    #[test]
    fn shrinks_text_like_the_canvas() {
        let item = json!({
            "kind": "text",
            "text": "Слово ".repeat(60),
            "fontSize": 24,
            "lineSpacing": 1.2,
            "padding": 10,
            "autoFit": true
        });
        assert!(effective_font_size(&item, 200.0, 100.0) < 24.0);
    }

    #[test]
    fn line_estimate_matches_the_greedy_wrap() {
        let lines = |text: &str, width: f32| estimate_line_count(text, width, 10.0, 1.0);
        assert_eq!(lines("abcdefghij", 40.0), 3);
        assert_eq!(lines("aaa bbb ccc", 70.0), 2);
        assert_eq!(lines("这是一段很长的中文文本", 50.0), 3);
        assert_eq!(lines("一二三四五。六七", 50.0), 2);
        assert_eq!(lines("一二三四「五六", 50.0), 2);
        assert_eq!(lines("ab-cd-ef", 50.0), 2);
        assert_eq!(lines("a\n\nb", 100.0), 3);
    }

    #[test]
    fn keeps_fixed_size_when_auto_fit_is_disabled() {
        let item = json!({
            "kind": "text",
            "text": "Слово ".repeat(60),
            "fontSize": 24,
            "lineSpacing": 1.2,
            "padding": 10,
            "autoFit": false
        });
        assert_eq!(effective_font_size(&item, 200.0, 100.0), 24.0);
    }

    #[test]
    fn shrinks_bold_text_more_than_regular() {
        let base = json!({
            "kind": "text",
            "text": "Саске ушёл",
            "fontSize": 38,
            "lineSpacing": 1.05,
            "padding": 10,
            "autoFit": true
        });
        let regular = effective_font_size(&base, 220.0, 90.0);
        let mut bold_item = base.clone();
        bold_item["bold"] = json!(true);
        let bold = effective_font_size(&bold_item, 220.0, 90.0);
        assert!(bold <= regular);
        assert!(bold < 38.0);
    }

    fn opaque_count(image: &image::RgbaImage) -> usize {
        image.pixels().filter(|pixel| pixel[3] > 0).count()
    }

    fn max_opaque_x(image: &image::RgbaImage) -> u32 {
        let mut max_x = 0;
        for (x, _, pixel) in image.enumerate_pixels() {
            if pixel[3] > 0 && x > max_x {
                max_x = x;
            }
        }
        max_x
    }

    #[test]
    fn renders_underline_and_letter_spacing() {
        let base = json!({
            "kind": "text",
            "text": "TEST",
            "fontFamily": "DejaVu Sans",
            "fontSize": 20,
            "lineSpacing": 1.2,
            "padding": 4,
            "autoFit": false,
            "color": "#ff0000",
            "visible": true
        });
        let mut fonts = FontCache::new();
        let plain = render_item_layer(&base, 0, &mut fonts).expect("plain");
        let mut underlined_item = base.clone();
        underlined_item["underline"] = json!(true);
        let underlined = render_item_layer(&underlined_item, 0, &mut fonts).expect("underlined");
        assert!(opaque_count(&underlined.image) > opaque_count(&plain.image));

        let mut spaced_item = base.clone();
        spaced_item["letterSpacing"] = json!(10);
        let spaced = render_item_layer(&spaced_item, 0, &mut fonts).expect("spaced");
        assert!(max_opaque_x(&spaced.image) > max_opaque_x(&plain.image));
    }

    #[test]
    fn fits_vertical_text_by_column_width() {
        let item = json!({
            "kind": "text",
            "text": "あ".repeat(80),
            "direction": "vertical",
            "fontSize": 30,
            "lineSpacing": 1.15,
            "padding": 10,
            "autoFit": true
        });
        assert!(effective_font_size(&item, 120.0, 200.0) < 30.0);
    }

    #[test]
    fn treats_missing_auto_fit_as_enabled() {
        let item = json!({
            "kind": "text",
            "text": "Слово ".repeat(60),
            "fontSize": 24,
            "lineSpacing": 1.2,
            "padding": 10
        });
        assert!(effective_font_size(&item, 200.0, 100.0) < 24.0);
    }

    #[test]
    fn rotate_rgba_90_degrees_preserves_colours() {
        let mut source = RgbaImage::new(2, 1);
        source.put_pixel(0, 0, Rgba([255, 0, 0, 255]));
        source.put_pixel(1, 0, Rgba([0, 0, 255, 255]));
        let rotated = rotate_rgba(&source, 90.0);
        assert_eq!(rotated.dimensions(), (1, 2));
        let pixels: Vec<[u8; 4]> = rotated.pixels().map(|pixel| pixel.0).collect();
        assert!(pixels.iter().any(|pixel| pixel[0] > 200 && pixel[2] < 50));
        assert!(pixels.iter().any(|pixel| pixel[2] > 200 && pixel[0] < 50));
    }

    #[test]
    fn rotate_rgba_180_degrees_swaps_corners() {
        let mut source = RgbaImage::new(2, 2);
        source.put_pixel(0, 0, Rgba([255, 0, 0, 255]));
        source.put_pixel(1, 0, Rgba([0, 255, 0, 255]));
        source.put_pixel(0, 1, Rgba([0, 0, 255, 255]));
        source.put_pixel(1, 1, Rgba([255, 255, 0, 255]));
        let rotated = rotate_rgba(&source, 180.0);
        assert_eq!(rotated.dimensions(), (2, 2));
        assert!(rotated.get_pixel(0, 0)[0] > 200 && rotated.get_pixel(0, 0)[1] > 200);
        assert!(rotated.get_pixel(1, 1)[0] > 200 && rotated.get_pixel(1, 1)[2] < 50);
    }

    #[test]
    fn rotate_rgba_handles_arbitrary_angles_and_edges() {
        let mut source = RgbaImage::new(3, 3);
        source.put_pixel(1, 1, Rgba([10, 20, 30, 255]));
        let rotated = rotate_rgba(&source, 45.0);
        assert_eq!(rotated.dimensions(), (5, 5));
        assert!(rotated.get_pixel(2, 2)[3] > 0);
        // The sampler must not read outside the source at the canvas edge.
        let _ = rotated.get_pixel(0, 0);
        let _ = rotated.get_pixel(4, 4);
    }
    fn ink_height(image: &image::RgbaImage) -> u32 {
        let mut min_y = u32::MAX;
        let mut max_y = 0;
        for (_, y, pixel) in image.enumerate_pixels() {
            if pixel[3] > 8 {
                min_y = min_y.min(y);
                max_y = max_y.max(y);
            }
        }
        if min_y == u32::MAX {
            0
        } else {
            max_y - min_y + 1
        }
    }

    #[test]
    fn precomputed_lines_are_drawn_verbatim() {
        let mut fonts = FontCache::new();
        let font = fonts
            .get(FALLBACK_FONT_FAMILY, false, false)
            .expect("fallback font");
        let layout = layout_text(&font, "aaa bbb ccc", 400.0, 200.0, 1.15, 0.0, 8.0, 24.0);
        assert!(layout.fits);
        assert_eq!(layout.lines.len(), 1);

        let base = json!({
            "kind": "text",
            "text": "aaa bbb ccc",
            "fontFamily": FALLBACK_FONT_FAMILY,
            "fontSize": layout.size,
            "lineSpacing": 1.15,
            "padding": 0,
            "autoFit": false,
            "verticalAlign": "top",
            "align": "left",
            "visible": true
        });
        let mut one_line = base.clone();
        one_line["lines"] = json!(layout.lines);
        let mut three_lines = base;
        three_lines["lines"] = json!(["aaa", "bbb", "ccc"]);

        let one = render_item_layer(&one_line, 0, &mut fonts).expect("one line");
        let three = render_item_layer(&three_lines, 0, &mut fonts).expect("three lines");
        // The renderer must not re-wrap: three supplied lines need ~3x the height.
        assert!(
            ink_height(&three.image) as f32 > ink_height(&one.image) as f32 * 2.2,
            "one={} three={}",
            ink_height(&one.image),
            ink_height(&three.image)
        );
    }

    #[test]
    fn layout_text_matches_the_drawn_block() {
        let mut fonts = FontCache::new();
        let font = fonts
            .get(FALLBACK_FONT_FAMILY, false, false)
            .expect("fallback font");
        let layout = layout_text(
            &font,
            "Это довольно длинная реплика персонажа",
            140.0,
            90.0,
            1.15,
            0.0,
            10.0,
            32.0,
        );
        assert!(layout.fits, "{layout:?}");
        let item = json!({
            "kind": "text",
            "text": "Это довольно длинная реплика персонажа",
            "fontFamily": FALLBACK_FONT_FAMILY,
            "fontSize": layout.size,
            "lineSpacing": 1.15,
            "padding": 0,
            "autoFit": false,
            "verticalAlign": "top",
            "align": "left",
            "lines": layout.lines,
            "visible": true
        });
        let layer = render_item_layer(&item, 0, &mut fonts).expect("layer");
        let drawn = ink_height(&layer.image) as f32;
        assert!(drawn > 0.0);
        // Ink may start/end inside the em box, but it must not exceed the block.
        assert!(drawn <= layout.block_height + 2.0, "drawn={drawn}");
    }
}
