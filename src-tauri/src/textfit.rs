//! Polygon-aware text fitting.
//!
//! The fitter works on the real bubble outline (a closed polygon), finds the
//! largest axis-aligned rectangle inside it, and then shrinks the font / line
//! spacing until every line fits. It never truncates text: when even the
//! minimum size does not fit it returns `fits = false` with a reason, so the
//! caller can flag the region instead of drawing an overflowing block.

use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Rect {
    pub x: f32,
    pub y: f32,
    pub w: f32,
    pub h: f32,
}

impl Rect {
    pub fn right(&self) -> f32 {
        self.x + self.w
    }
    pub fn bottom(&self) -> f32 {
        self.y + self.h
    }
    pub fn center(&self) -> (f32, f32) {
        (self.x + self.w / 2.0, self.y + self.h / 2.0)
    }
}

#[derive(Clone, Debug)]
pub struct Polygon {
    points: Vec<(f32, f32)>,
}

impl Polygon {
    pub fn new(points: Vec<(f32, f32)>) -> Self {
        Self { points }
    }

    pub fn from_rect(rect: Rect) -> Self {
        Self::new(vec![
            (rect.x, rect.y),
            (rect.right(), rect.y),
            (rect.right(), rect.bottom()),
            (rect.x, rect.bottom()),
        ])
    }

    pub fn ellipse(cx: f32, cy: f32, rx: f32, ry: f32, segments: usize) -> Self {
        let segments = segments.max(8);
        let points = (0..segments)
            .map(|index| {
                let angle = std::f32::consts::TAU * index as f32 / segments as f32;
                (cx + rx * angle.cos(), cy + ry * angle.sin())
            })
            .collect();
        Self::new(points)
    }

    pub fn points(&self) -> &[(f32, f32)] {
        &self.points
    }

    pub fn bounds(&self) -> Rect {
        let mut min_x = f32::MAX;
        let mut min_y = f32::MAX;
        let mut max_x = f32::MIN;
        let mut max_y = f32::MIN;
        for (x, y) in &self.points {
            min_x = min_x.min(*x);
            min_y = min_y.min(*y);
            max_x = max_x.max(*x);
            max_y = max_y.max(*y);
        }
        Rect {
            x: min_x,
            y: min_y,
            w: (max_x - min_x).max(0.0),
            h: (max_y - min_y).max(0.0),
        }
    }

    /// Ray casting point-in-polygon.
    pub fn contains(&self, x: f32, y: f32) -> bool {
        if self.points.len() < 3 {
            return false;
        }
        let mut inside = false;
        let count = self.points.len();
        let mut j = count - 1;
        for i in 0..count {
            let (xi, yi) = self.points[i];
            let (xj, yj) = self.points[j];
            if (yi > y) != (yj > y) {
                let intersection = (xj - xi) * (y - yi) / (yj - yi) + xi;
                if x < intersection {
                    inside = !inside;
                }
            }
            j = i;
        }
        inside
    }

    /// Horizontal span [min, max] of the polygon at scanline `y`, if any.
    pub fn span_at(&self, y: f32) -> Option<(f32, f32)> {
        if self.points.len() < 3 {
            return None;
        }
        let mut xs = Vec::new();
        let count = self.points.len();
        let mut j = count - 1;
        for i in 0..count {
            let (xi, yi) = self.points[i];
            let (xj, yj) = self.points[j];
            if (yi > y) != (yj > y) {
                let intersection = (xj - xi) * (y - yi) / (yj - yi) + xi;
                xs.push(intersection);
            }
            j = i;
        }
        if xs.len() < 2 {
            return None;
        }
        xs.sort_by(|a, b| a.partial_cmp(b).unwrap_or(std::cmp::Ordering::Equal));
        Some((xs[0], xs[xs.len() - 1]))
    }

    pub fn min_width_in_band(&self, y0: f32, y1: f32, samples: usize) -> f32 {
        let samples = samples.max(3);
        let mut min_width = f32::MAX;
        for index in 0..samples {
            let y = y0 + (y1 - y0) * index as f32 / (samples - 1) as f32;
            if let Some((left, right)) = self.span_at(y) {
                min_width = min_width.min(right - left);
            } else {
                return 0.0;
            }
        }
        if min_width == f32::MAX {
            0.0
        } else {
            min_width
        }
    }

    /// Intersection of horizontal spans across a row band: a rectangle with
    /// this x-range is guaranteed inside the polygon for every sampled row.
    pub fn band_intersection(&self, y0: f32, y1: f32, samples: usize) -> Option<(f32, f32)> {
        let samples = samples.max(3);
        let mut left = f32::MIN;
        let mut right = f32::MAX;
        for index in 0..samples {
            let y = y0 + (y1 - y0) * index as f32 / (samples - 1) as f32;
            let (span_left, span_right) = self.span_at(y)?;
            left = left.max(span_left);
            right = right.min(span_right);
        }
        if right > left {
            Some((left, right))
        } else {
            None
        }
    }

    /// Largest axis-aligned rectangle inside the polygon (grid search over row
    /// bands). Used as the safe text area. Every candidate is checked with the
    /// exact containment test, so a sampled band can never return a rectangle
    /// that crosses a concave outline.
    pub fn inscribed_rect(&self, samples: usize) -> Rect {
        let bounds = self.bounds();
        let samples = samples.max(8);
        let ys: Vec<f32> = (0..=samples)
            .map(|index| bounds.y + bounds.h * index as f32 / samples as f32)
            .collect();
        let mut best = Rect {
            x: bounds.x,
            y: bounds.y,
            w: 0.0,
            h: 0.0,
        };
        for start in 0..ys.len() {
            for end in (start + 1)..ys.len() {
                let y0 = ys[start];
                let y1 = ys[end];
                let Some((left, right)) = self.band_intersection(y0, y1, 9) else {
                    continue;
                };
                let width = right - left - 1.0;
                let height = y1 - y0 - 1.0;
                if width <= 0.0 || height <= 0.0 || width * height <= best.w * best.h {
                    continue;
                }
                let candidate = Rect {
                    x: left + 0.5,
                    y: y0 + 0.5,
                    w: width,
                    h: height,
                };
                if rect_inside_polygon(self, candidate) {
                    best = candidate;
                }
            }
        }
        best
    }

    /// Structural sanity for a bubble outline. Self-intersecting or degenerate
    /// outlines make point-in-polygon meaningless, so callers must reject them
    /// (and fall back to a rectangle/ellipse) instead of trusting the fit.
    pub fn validate(&self) -> Result<(), String> {
        if self.points.len() < 3 {
            return Err("polygon needs at least three points".into());
        }
        if self
            .points
            .iter()
            .any(|(x, y)| !x.is_finite() || !y.is_finite())
        {
            return Err("polygon has non-finite coordinates".into());
        }
        let count = self.points.len();
        for i in 0..count {
            let a = self.points[i];
            let b = self.points[(i + 1) % count];
            if (a.0 - b.0).abs() < 1e-6 && (a.1 - b.1).abs() < 1e-6 {
                return Err("polygon has a zero-length edge".into());
            }
            for j in (i + 1)..count {
                if j == i || (j + 1) % count == i || (i + 1) % count == j {
                    continue;
                }
                let c = self.points[j];
                let d = self.points[(j + 1) % count];
                if segments_intersect(a, b, c, d) {
                    return Err("polygon is self-intersecting".into());
                }
            }
        }
        Ok(())
    }
}

fn orientation(a: (f32, f32), b: (f32, f32), c: (f32, f32)) -> f32 {
    (b.0 - a.0) * (c.1 - a.1) - (b.1 - a.1) * (c.0 - a.0)
}

/// Proper segment intersection (touching/collinear ends do not count).
fn segments_intersect(a: (f32, f32), b: (f32, f32), c: (f32, f32), d: (f32, f32)) -> bool {
    let epsilon = 1e-6;
    let o1 = orientation(a, b, c);
    let o2 = orientation(a, b, d);
    let o3 = orientation(c, d, a);
    let o4 = orientation(c, d, b);
    ((o1 > epsilon && o2 < -epsilon) || (o1 < -epsilon && o2 > epsilon))
        && ((o3 > epsilon && o4 < -epsilon) || (o3 < -epsilon && o4 > epsilon))
}

/// Liang–Barsky clipping step for the open rectangle interior.
fn clip_axis(p: f32, q: f32, t0: &mut f32, t1: &mut f32) -> bool {
    if p.abs() < 1e-9 {
        return q >= 0.0;
    }
    let r = q / p;
    if p < 0.0 {
        if r > *t1 {
            return false;
        }
        if r > *t0 {
            *t0 = r;
        }
    } else {
        if r < *t0 {
            return false;
        }
        if r < *t1 {
            *t1 = r;
        }
    }
    true
}

/// True when the segment passes through the open interior of `rect` (touching
/// an edge or a corner does not count).
fn segment_enters_open_rect(a: (f32, f32), b: (f32, f32), rect: Rect) -> bool {
    let inset = 1e-3;
    let (x0, y0) = (rect.x + inset, rect.y + inset);
    let (x1, y1) = (rect.right() - inset, rect.bottom() - inset);
    if x1 <= x0 || y1 <= y0 {
        return false;
    }
    let dx = b.0 - a.0;
    let dy = b.1 - a.1;
    let mut t0 = 0.0f32;
    let mut t1 = 1.0f32;
    if !clip_axis(-dx, a.0 - x0, &mut t0, &mut t1)
        || !clip_axis(dx, x1 - a.0, &mut t0, &mut t1)
        || !clip_axis(-dy, a.1 - y0, &mut t0, &mut t1)
        || !clip_axis(dy, y1 - a.1, &mut t0, &mut t1)
    {
        return false;
    }
    t1 - t0 > 1e-6
}

/// True when the whole rectangle lies inside the polygon.
///
/// For a simple polygon a rectangle is contained iff all four corners are
/// inside and no polygon edge enters the rectangle's interior. Checking edge
/// crossings alone is not enough: an edge whose both endpoints sit inside the
/// rectangle (a narrow notch) never "crosses" a rectangle edge.
pub fn rect_inside_polygon(polygon: &Polygon, rect: Rect) -> bool {
    if rect.w <= 0.0 || rect.h <= 0.0 {
        return false;
    }
    let corners = [
        (rect.x, rect.y),
        (rect.right(), rect.y),
        (rect.right(), rect.bottom()),
        (rect.x, rect.bottom()),
    ];
    if !corners.iter().all(|(x, y)| polygon.contains(*x, *y)) {
        return false;
    }
    let points = polygon.points();
    let bounds = rect;
    for index in 0..points.len() {
        let a = points[index];
        let b = points[(index + 1) % points.len()];
        let (min_x, max_x) = (a.0.min(b.0), a.0.max(b.0));
        let (min_y, max_y) = (a.1.min(b.1), a.1.max(b.1));
        if max_x <= bounds.x
            || min_x >= bounds.right()
            || max_y <= bounds.y
            || min_y >= bounds.bottom()
        {
            continue;
        }
        if segment_enters_open_rect(a, b, rect) {
            return false;
        }
    }
    true
}

fn is_cjk(ch: char) -> bool {
    matches!(ch as u32, 0x4E00..=0x9FFF | 0x3400..=0x4DBF | 0x3040..=0x30FF | 0xAC00..=0xD7AF)
}

/// Tokenizer: Latin words stay whole, CJK runs break per character.
fn tokens(text: &str) -> Vec<String> {
    let mut out = Vec::new();
    for word in text.split_whitespace() {
        let mut buffer = String::new();
        for ch in word.chars() {
            if is_cjk(ch) {
                if !buffer.is_empty() {
                    out.push(std::mem::take(&mut buffer));
                }
                out.push(ch.to_string());
            } else {
                buffer.push(ch);
            }
        }
        if !buffer.is_empty() {
            out.push(buffer);
        }
    }
    out
}

#[derive(Clone, Debug)]
pub struct FitStyle {
    pub padding: f32,
    pub min_size: f32,
    pub max_size: f32,
    pub line_spacing: f32,
}

impl Default for FitStyle {
    fn default() -> Self {
        Self {
            padding: 6.0,
            min_size: 11.0,
            max_size: 64.0,
            line_spacing: 1.15,
        }
    }
}

#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct FitResult {
    pub size: f32,
    pub line_height: f32,
    pub lines: Vec<String>,
    pub rect: Rect,
    pub fits: bool,
    pub reason: &'static str,
}

/// Fit `text` inside `polygon`. `measure` returns the rendered width of a
/// string at a font size (the renderer supplies real font metrics).
pub fn fit_text<F: Fn(&str, f32) -> f32>(
    text: &str,
    polygon: &Polygon,
    style: &FitStyle,
    measure: F,
) -> FitResult {
    let spacing = style.line_spacing;
    fit_text_with(text, polygon, style, measure, move |size| size * spacing)
}

/// Break `tokens` into lines no wider than `max_width`. Returns the lines and
/// whether a single token could not fit at all.
fn break_lines<F: Fn(&str, f32) -> f32>(
    tokens: &[String],
    size: f32,
    max_width: f32,
    measure: &F,
) -> (Vec<String>, bool) {
    let mut lines: Vec<String> = Vec::new();
    let mut current = String::new();
    let mut current_w = 0.0f32;
    for token in tokens {
        let token_w = measure(token, size);
        if token_w > max_width {
            return (lines, true);
        }
        if current.is_empty() {
            current.push_str(token);
            current_w = token_w;
            continue;
        }
        let previous = current.chars().last().unwrap_or(' ');
        let next = token.chars().next().unwrap_or(' ');
        let space = if is_cjk(previous) || is_cjk(next) {
            0.0
        } else {
            measure(" ", size)
        };
        if current_w + space + token_w > max_width {
            lines.push(std::mem::take(&mut current));
            current.push_str(token);
            current_w = token_w;
        } else {
            if space > 0.0 {
                current.push(' ');
            }
            current.push_str(token);
            current_w += space + token_w;
        }
    }
    if !current.is_empty() {
        lines.push(current);
    }
    (lines, false)
}

/// Same as [`fit_text`], but the line height comes from the caller. The
/// renderer passes its own font metrics so the verified layout and the drawn
/// layout share one geometry instead of two approximations.
pub fn fit_text_with<F, H>(
    text: &str,
    polygon: &Polygon,
    style: &FitStyle,
    measure: F,
    line_height: H,
) -> FitResult
where
    F: Fn(&str, f32) -> f32,
    H: Fn(f32) -> f32,
{
    let safe = polygon.inscribed_rect(48);
    let tokens = tokens(text);
    if tokens.is_empty() {
        return FitResult {
            size: style.min_size,
            line_height: line_height(style.min_size),
            lines: vec![],
            rect: safe,
            fits: false,
            reason: "empty text",
        };
    }
    let safe_w = (safe.w - style.padding * 2.0).max(1.0);
    let safe_h = (safe.h - style.padding * 2.0).max(1.0);

    let mut min_reason = "min_size";
    let mut size = style.max_size;
    let mut last_lines: Vec<String> = Vec::new();
    while size >= style.min_size {
        let lh = line_height(size);
        let (lines, word_too_wide) = break_lines(&tokens, size, safe_w, &measure);
        last_lines = lines.clone();
        if word_too_wide {
            min_reason = "word_too_wide";
            size -= 1.0;
            continue;
        }
        let total_h = lines.len() as f32 * lh;
        if total_h <= safe_h {
            let block_w = lines
                .iter()
                .map(|line| measure(line, size))
                .fold(0.0f32, f32::max);
            let rect = Rect {
                x: safe.x + (safe.w - block_w) / 2.0,
                y: safe.y + (safe.h - total_h) / 2.0,
                w: block_w,
                h: total_h,
            };
            if rect_inside_polygon(polygon, rect) {
                return FitResult {
                    size,
                    line_height: lh,
                    lines,
                    rect,
                    fits: true,
                    reason: "ok",
                };
            }
            min_reason = "block_outside_polygon";
        } else {
            min_reason = "too_tall";
        }
        size -= 1.0;
    }

    FitResult {
        size: style.min_size,
        line_height: line_height(style.min_size),
        lines: last_lines,
        rect: safe,
        fits: false,
        reason: min_reason,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn measure(text: &str, size: f32) -> f32 {
        text.chars().count() as f32 * size * 0.56
    }

    #[test]
    fn text_fits_inside_rect_and_nothing_is_lost() {
        let poly = Polygon::from_rect(Rect {
            x: 0.0,
            y: 0.0,
            w: 300.0,
            h: 150.0,
        });
        let result = fit_text(
            "Это довольно длинная реплика персонажа",
            &poly,
            &FitStyle::default(),
            measure,
        );
        assert!(result.fits, "{:?}", result);
        let joined = result.lines.join(" ");
        assert_eq!(joined, "Это довольно длинная реплика персонажа");
        assert!(rect_inside_polygon(&poly, result.rect));
        for line in &result.lines {
            assert!(measure(line, result.size) <= result.rect.w + 0.01);
        }
    }

    #[test]
    fn ellipse_fit_stays_inside_outline() {
        let poly = Polygon::ellipse(150.0, 100.0, 140.0, 90.0, 48);
        let result = fit_text("Короткая реплика", &poly, &FitStyle::default(), measure);
        assert!(result.fits, "{:?}", result);
        assert!(rect_inside_polygon(&poly, result.rect));
    }

    #[test]
    fn narrow_polygon_reduces_or_rejects() {
        let poly = Polygon::from_rect(Rect {
            x: 0.0,
            y: 0.0,
            w: 60.0,
            h: 300.0,
        });
        let result = fit_text(
            "Очень длинная реплика для узкого облачка",
            &poly,
            &FitStyle::default(),
            measure,
        );
        if result.fits {
            assert!(rect_inside_polygon(&poly, result.rect));
        } else {
            assert!(!result.lines.is_empty());
        }
    }

    #[test]
    fn long_word_does_not_break_mid_word() {
        let poly = Polygon::from_rect(Rect {
            x: 0.0,
            y: 0.0,
            w: 80.0,
            h: 60.0,
        });
        let result = fit_text(
            "КОНСТАНТИНОПОЛЬ",
            &poly,
            &FitStyle {
                min_size: 20.0,
                max_size: 20.0,
                ..FitStyle::default()
            },
            measure,
        );
        assert!(!result.fits);
        assert_eq!(result.reason, "word_too_wide");
    }

    #[test]
    fn cjk_breaks_per_character() {
        let poly = Polygon::from_rect(Rect {
            x: 0.0,
            y: 0.0,
            w: 120.0,
            h: 200.0,
        });
        let result = fit_text("这是一个测试句子", &poly, &FitStyle::default(), measure);
        assert!(result.fits || !result.lines.is_empty());
        assert!(!result.lines.is_empty());
    }

    #[test]
    fn concave_polygon_rejects_rect_crossing_the_notch() {
        // U-shape: two arms joined at the top.
        let poly = Polygon::new(vec![
            (0.0, 0.0),
            (100.0, 0.0),
            (100.0, 100.0),
            (70.0, 100.0),
            (70.0, 30.0),
            (30.0, 30.0),
            (30.0, 100.0),
            (0.0, 100.0),
        ]);
        let top = Rect {
            x: 1.0,
            y: 1.0,
            w: 98.0,
            h: 28.0,
        };
        assert!(rect_inside_polygon(&poly, top));
        // This rectangle spans the empty notch between the arms.
        let crossing = Rect {
            x: 20.0,
            y: 20.0,
            w: 60.0,
            h: 70.0,
        };
        assert!(!rect_inside_polygon(&poly, crossing));
        // A rectangle inside one arm is accepted.
        let arm = Rect {
            x: 2.0,
            y: 40.0,
            w: 20.0,
            h: 50.0,
        };
        assert!(rect_inside_polygon(&poly, arm));
    }

    #[test]
    fn inscribed_rect_is_inside() {
        let poly = Polygon::ellipse(100.0, 100.0, 90.0, 60.0, 48);
        let rect = poly.inscribed_rect(32);
        assert!(rect.w > 0.0 && rect.h > 0.0);
        assert!(rect_inside_polygon(&poly, rect));
    }
    #[test]
    fn thin_spike_does_not_leak_into_the_inscribed_rect() {
        // A 2 px slit of outside area cuts the page from the top down to y=60.
        let poly = Polygon::new(vec![
            (0.0, 0.0),
            (49.0, 0.0),
            (49.0, 60.0),
            (51.0, 60.0),
            (51.0, 0.0),
            (100.0, 0.0),
            (100.0, 100.0),
            (0.0, 100.0),
        ]);
        assert!(poly.validate().is_ok());
        let rect = poly.inscribed_rect(48);
        assert!(rect.w > 0.0 && rect.h > 0.0);
        assert!(rect_inside_polygon(&poly, rect));
        let misses_slit = rect.right() <= 49.0 || rect.x >= 51.0 || rect.y >= 60.0;
        assert!(misses_slit, "{rect:?}");
    }

    #[test]
    fn polygon_validation_rejects_self_intersection_and_degeneracy() {
        let bowtie = Polygon::new(vec![(0.0, 0.0), (100.0, 100.0), (100.0, 0.0), (0.0, 100.0)]);
        assert!(bowtie.validate().is_err());

        let two_points = Polygon::new(vec![(0.0, 0.0), (1.0, 1.0)]);
        assert!(two_points.validate().is_err());

        let repeated = Polygon::new(vec![(0.0, 0.0), (10.0, 0.0), (10.0, 0.0), (10.0, 10.0)]);
        assert!(repeated.validate().is_err());

        let nan = Polygon::new(vec![(0.0, 0.0), (f32::NAN, 0.0), (10.0, 10.0)]);
        assert!(nan.validate().is_err());
    }

    #[test]
    fn fit_text_with_uses_the_renderer_line_height() {
        let poly = Polygon::from_rect(Rect {
            x: 0.0,
            y: 0.0,
            w: 300.0,
            h: 200.0,
        });
        let style = FitStyle::default();
        let result = fit_text_with(
            "короткая реплика",
            &poly,
            &style,
            measure,
            |size| size * 2.0,
        );
        assert!(result.fits, "{result:?}");
        assert!((result.line_height - result.size * 2.0).abs() < 1e-3);
        assert!((result.rect.h - result.lines.len() as f32 * result.line_height).abs() < 1e-3);
    }
}
