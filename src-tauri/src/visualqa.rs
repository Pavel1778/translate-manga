//! Visual QA: compare the rendered page with the original and with the text
//! boxes the pipeline claims to have changed.
//!
//! These checks are deliberately conservative. They do not try to judge
//! translation quality; they catch geometric/rendering failures: glyphs that
//! the font cannot draw, text outside the safe area, and pixel changes far from
//! any text box (a signal that cleaning touched the artwork).

use ab_glyph::Font;
use image::{RgbImage, RgbaImage};
use serde::{Deserialize, Serialize};

use crate::textfit::{rect_inside_polygon, Polygon, Rect};

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PageDiff {
    pub changed_fraction: f32,
    pub mean_abs_diff: f32,
    pub diff_bbox: Option<(u32, u32, u32, u32)>,
}

/// Pixel difference between the original page and the rendered page.
pub fn compare_pages(original: &RgbImage, final_image: &RgbImage) -> PageDiff {
    if original.width() != final_image.width() || original.height() != final_image.height() {
        return PageDiff {
            changed_fraction: 1.0,
            mean_abs_diff: 255.0,
            diff_bbox: None,
        };
    }
    let mut changed = 0u64;
    let mut total = 0u64;
    let mut sum = 0f64;
    let mut min_x = u32::MAX;
    let mut min_y = u32::MAX;
    let mut max_x = 0u32;
    let mut max_y = 0u32;
    for (x, y, pixel) in final_image.enumerate_pixels() {
        let other = original.get_pixel(x, y);
        let diff = (0..3)
            .map(|channel| (pixel[channel] as i32 - other[channel] as i32).abs())
            .sum::<i32>();
        total += 1;
        sum += diff as f64 / 3.0;
        if diff > 12 {
            changed += 1;
            min_x = min_x.min(x);
            min_y = min_y.min(y);
            max_x = max_x.max(x);
            max_y = max_y.max(y);
        }
    }
    PageDiff {
        changed_fraction: changed as f32 / total.max(1) as f32,
        mean_abs_diff: (sum / total.max(1) as f64) as f32,
        diff_bbox: if changed > 0 {
            Some((min_x, min_y, max_x - min_x + 1, max_y - min_y + 1))
        } else {
            None
        },
    }
}

/// Pixel changes on a page, split by "inside a text box" and "outside".
#[derive(Clone, Debug, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct DamageReport {
    pub page_pixels: u64,
    pub changed_pixels: u64,
    pub changed_outside: u64,
    /// changed_outside / changed_pixels (0 when nothing changed).
    pub outside_of_changed: f32,
    /// changed_outside / page_pixels.
    pub page_area_fraction: f32,
}

/// Measure changed pixels and how many of them lie outside every allowed text
/// box. The meaningful damage signal is `outside_of_changed`; `page_area_fraction`
/// is kept because a large absolute change matters even if most changes are
/// inside boxes.
pub fn cleaning_damage(
    original: &RgbImage,
    final_image: &RgbImage,
    allowed: &[(u32, u32, u32, u32)],
) -> DamageReport {
    if original.width() != final_image.width() || original.height() != final_image.height() {
        return DamageReport {
            page_pixels: 1,
            changed_pixels: 1,
            changed_outside: 1,
            outside_of_changed: 1.0,
            page_area_fraction: 1.0,
        };
    }
    let mut page_pixels = 0u64;
    let mut changed_pixels = 0u64;
    let mut changed_outside = 0u64;
    for (x, y, pixel) in final_image.enumerate_pixels() {
        let other = original.get_pixel(x, y);
        let diff = (0..3)
            .map(|channel| (pixel[channel] as i32 - other[channel] as i32).abs())
            .sum::<i32>();
        page_pixels += 1;
        if diff <= 12 {
            continue;
        }
        changed_pixels += 1;
        let inside = allowed.iter().any(|(bx, by, bw, bh)| {
            x >= *bx && y >= *by && x < bx.saturating_add(*bw) && y < by.saturating_add(*bh)
        });
        if !inside {
            changed_outside += 1;
        }
    }
    DamageReport {
        page_pixels,
        changed_pixels,
        changed_outside,
        outside_of_changed: if changed_pixels > 0 {
            changed_outside as f32 / changed_pixels as f32
        } else {
            0.0
        },
        page_area_fraction: changed_outside as f32 / page_pixels.max(1) as f32,
    }
}

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ContourReport {
    pub sampled: usize,
    pub preserved: usize,
    pub lost: usize,
    pub ratio: f32,
}

fn has_dark_near(image: &RgbImage, x: f32, y: f32, radius: i32, threshold: u8) -> bool {
    let cx = x.round() as i32;
    let cy = y.round() as i32;
    for dy in -radius..=radius {
        for dx in -radius..=radius {
            let px = cx + dx;
            let py = cy + dy;
            if px < 0 || py < 0 || px >= image.width() as i32 || py >= image.height() as i32 {
                continue;
            }
            let pixel = image.get_pixel(px as u32, py as u32);
            let luma = 0.299 * pixel[0] as f32 + 0.587 * pixel[1] as f32 + 0.114 * pixel[2] as f32;
            if luma < threshold as f32 {
                return true;
            }
        }
    }
    false
}

/// Nearest dark pixel around `(x, y)` that lies *outside* the polygon. The
/// polygon is the light interior of the bubble, so interior dark pixels are the
/// lettering that cleaning is supposed to remove; only the outline outside the
/// interior counts as contour.
fn outline_dark_point(
    image: &RgbImage,
    x: f32,
    y: f32,
    radius: i32,
    threshold: u8,
    polygon: &Polygon,
) -> Option<(f32, f32)> {
    let cx = x.round() as i32;
    let cy = y.round() as i32;
    let mut best: Option<(f32, f32)> = None;
    let mut best_distance = f32::MAX;
    for dy in -radius..=radius {
        for dx in -radius..=radius {
            let px = cx + dx;
            let py = cy + dy;
            if px < 0 || py < 0 || px >= image.width() as i32 || py >= image.height() as i32 {
                continue;
            }
            if polygon.contains(px as f32 + 0.5, py as f32 + 0.5) {
                continue;
            }
            let pixel = image.get_pixel(px as u32, py as u32);
            let luma = 0.299 * pixel[0] as f32 + 0.587 * pixel[1] as f32 + 0.114 * pixel[2] as f32;
            if luma >= threshold as f32 {
                continue;
            }
            let distance = (dx * dx + dy * dy) as f32;
            if distance < best_distance {
                best_distance = distance;
                best = Some((px as f32 + 0.5, py as f32 + 0.5));
            }
        }
    }
    best
}

/// Check that dark bubble-outline pixels near the polygon are preserved after
/// rendering/cleaning. Samples the polygon edges, keeps only points whose
/// outline ink lies outside the polygon, and checks the final image there.
pub fn contour_preservation(
    original: &RgbImage,
    final_image: &RgbImage,
    polygon: &Polygon,
) -> ContourReport {
    if original.width() != final_image.width() || original.height() != final_image.height() {
        return ContourReport {
            sampled: 1,
            preserved: 0,
            lost: 1,
            ratio: 0.0,
        };
    }
    let points = polygon.points();
    if points.len() < 3 {
        return ContourReport::default();
    }
    let mut sampled = 0usize;
    let mut preserved = 0usize;
    for index in 0..points.len() {
        let (x0, y0) = points[index];
        let (x1, y1) = points[(index + 1) % points.len()];
        let length = ((x1 - x0).powi(2) + (y1 - y0).powi(2)).sqrt();
        let steps = (length / 1.5).ceil().max(1.0) as usize;
        for step in 0..=steps {
            let t = step as f32 / steps as f32;
            let x = x0 + (x1 - x0) * t;
            let y = y0 + (y1 - y0) * t;
            let Some((ink_x, ink_y)) = outline_dark_point(original, x, y, 4, 110, polygon) else {
                continue;
            };
            sampled += 1;
            if has_dark_near(final_image, ink_x, ink_y, 1, 110) {
                preserved += 1;
            }
        }
    }
    let lost = sampled.saturating_sub(preserved);
    ContourReport {
        sampled,
        preserved,
        lost,
        ratio: if sampled > 0 {
            preserved as f32 / sampled as f32
        } else {
            1.0
        },
    }
}

/// Ink that cleaning erased outside the boxes it was allowed to touch.
#[derive(Clone, Debug, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct InkErosionReport {
    /// Originally dark pixels that became light outside every allowed box.
    pub erased_pixels: u64,
    /// Originally dark pixels that became light inside an allowed box (the
    /// original lettering: expected).
    pub erased_inside: u64,
    pub dark_original: u64,
}

/// Count dark strokes that disappeared outside the allowed text boxes. Unlike a
/// changed-pixel ratio this targets the page-62 failure directly: no ink outside
/// the lettering area should ever be erased.
pub fn erased_ink(
    original: &RgbImage,
    final_image: &RgbImage,
    allowed: &[(u32, u32, u32, u32)],
) -> InkErosionReport {
    if original.width() != final_image.width() || original.height() != final_image.height() {
        return InkErosionReport {
            erased_pixels: 1,
            erased_inside: 0,
            dark_original: 1,
        };
    }
    let luma = |pixel: &image::Rgb<u8>| {
        0.299 * pixel[0] as f32 + 0.587 * pixel[1] as f32 + 0.114 * pixel[2] as f32
    };
    let mut report = InkErosionReport::default();
    for (x, y, after) in final_image.enumerate_pixels() {
        let before = original.get_pixel(x, y);
        if luma(before) >= 110.0 {
            continue;
        }
        report.dark_original += 1;
        if luma(after) < 170.0 {
            continue;
        }
        let inside = allowed.iter().any(|(bx, by, bw, bh)| {
            x >= *bx && y >= *by && x < bx.saturating_add(*bw) && y < by.saturating_add(*bh)
        });
        if inside {
            report.erased_inside += 1;
        } else {
            report.erased_pixels += 1;
        }
    }
    report
}

/// Number of characters the font cannot draw (whitespace/control ignored).
pub fn missing_glyphs<F: Font>(font: &F, text: &str) -> usize {
    text.chars()
        .filter(|character| !character.is_whitespace() && !character.is_control())
        .filter(|character| font.glyph_id(*character).0 == 0)
        .count()
}

/// True when every sample of the text rectangle is inside the bubble polygon.
pub fn text_inside_polygon(polygon: &Polygon, rect: Rect) -> bool {
    rect_inside_polygon(polygon, rect)
}

/// Where the ink of a rendered text layer actually landed relative to the
/// bubble polygon. `dx`/`dy` place the layer in page-local coordinates.
#[derive(Clone, Debug, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct GlyphInkReport {
    pub ink_pixels: u64,
    pub outside_pixels: u64,
    pub outside_fraction: f32,
}

/// Count drawn glyph pixels (alpha > 8) that fall outside `polygon`. This is the
/// post-render check: the fitter can only verify a box, this verifies the ink.
pub fn glyph_ink_inside(layer: &RgbaImage, dx: i32, dy: i32, polygon: &Polygon) -> GlyphInkReport {
    let mut ink_pixels = 0u64;
    let mut outside_pixels = 0u64;
    for (x, y, pixel) in layer.enumerate_pixels() {
        if pixel[3] <= 8 {
            continue;
        }
        ink_pixels += 1;
        let page_x = dx + x as i32;
        let page_y = dy + y as i32;
        if !polygon.contains(page_x as f32 + 0.5, page_y as f32 + 0.5) {
            outside_pixels += 1;
        }
    }
    GlyphInkReport {
        ink_pixels,
        outside_pixels,
        outside_fraction: if ink_pixels > 0 {
            outside_pixels as f32 / ink_pixels as f32
        } else {
            0.0
        },
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use image::{Rgb, RgbImage, Rgba};

    #[test]
    fn identical_pages_have_zero_diff() {
        let page = RgbImage::from_pixel(20, 20, Rgb([100, 120, 140]));
        let diff = compare_pages(&page, &page);
        assert_eq!(diff.changed_fraction, 0.0);
        assert!(diff.diff_bbox.is_none());
    }

    #[test]
    fn changed_region_is_measured() {
        let original = RgbImage::from_pixel(20, 20, Rgb([0, 0, 0]));
        let mut final_image = original.clone();
        for y in 5..10 {
            for x in 5..10 {
                final_image.put_pixel(x, y, Rgb([255, 255, 255]));
            }
        }
        let diff = compare_pages(&original, &final_image);
        assert!(diff.changed_fraction > 0.0);
        let bbox = diff.diff_bbox.unwrap();
        assert_eq!(bbox, (5, 5, 5, 5));
    }

    #[test]
    fn damage_counts_changes_outside_allowed_boxes() {
        let original = RgbImage::from_pixel(20, 20, Rgb([0, 0, 0]));
        let mut final_image = original.clone();
        for y in 2..6 {
            for x in 2..6 {
                final_image.put_pixel(x, y, Rgb([255, 255, 255]));
            }
        }
        let inside = cleaning_damage(&original, &final_image, &[(1, 1, 6, 6)]);
        assert_eq!(inside.changed_pixels, 16);
        assert_eq!(inside.changed_outside, 0);
        assert_eq!(inside.outside_of_changed, 0.0);
        let outside = cleaning_damage(&original, &final_image, &[(10, 10, 4, 4)]);
        assert_eq!(outside.changed_pixels, 16);
        assert_eq!(outside.changed_outside, 16);
        assert_eq!(outside.outside_of_changed, 1.0);
        assert!(outside.page_area_fraction < 0.1);
    }

    #[test]
    fn contour_gap_is_detected() {
        let mut original = RgbImage::from_pixel(60, 60, Rgb([255, 255, 255]));
        for degree in 0..360 {
            let angle = (degree as f32).to_radians();
            let x = 30.0 + 20.0 * angle.cos();
            let y = 30.0 + 15.0 * angle.sin();
            original.put_pixel(x.round() as u32, y.round() as u32, Rgb([0, 0, 0]));
        }
        let polygon = Polygon::ellipse(30.0, 30.0, 20.0, 15.0, 64);
        let intact = contour_preservation(&original, &original, &polygon);
        assert!(intact.sampled > 20);
        assert_eq!(intact.ratio, 1.0);

        let mut damaged = original.clone();
        for degree in 0..70 {
            let angle = (degree as f32).to_radians();
            let x = 30.0 + 20.0 * angle.cos();
            let y = 30.0 + 15.0 * angle.sin();
            damaged.put_pixel(x.round() as u32, y.round() as u32, Rgb([255, 255, 255]));
        }
        let report = contour_preservation(&original, &damaged, &polygon);
        assert!(report.lost > 0, "{report:?}");
        assert!(report.ratio < 1.0);
    }

    #[test]
    fn bundled_font_covers_russian_text() {
        let font = ab_glyph::FontArc::try_from_slice(include_bytes!(
            "../assets/fonts/BalsamiqSans-Regular.ttf"
        ))
        .unwrap();
        assert_eq!(
            missing_glyphs(&font, "Съешь ещё этих мягких булок — Ёё!"),
            0
        );
    }

    #[test]
    fn text_outside_ellipse_is_detected() {
        let polygon = Polygon::ellipse(50.0, 50.0, 40.0, 30.0, 48);
        let inside = Rect {
            x: 30.0,
            y: 35.0,
            w: 40.0,
            h: 30.0,
        };
        let outside = Rect {
            x: 0.0,
            y: 0.0,
            w: 100.0,
            h: 100.0,
        };
        assert!(text_inside_polygon(&polygon, inside));
        assert!(!text_inside_polygon(&polygon, outside));
    }
    #[test]
    fn glyph_ink_outside_the_polygon_is_counted() {
        let polygon = Polygon::from_rect(Rect {
            x: 0.0,
            y: 0.0,
            w: 10.0,
            h: 10.0,
        });
        let mut layer = RgbaImage::new(20, 20);
        for y in 2..5 {
            for x in 2..5 {
                layer.put_pixel(x, y, Rgba([0, 0, 0, 255]));
            }
        }
        let inside = glyph_ink_inside(&layer, 0, 0, &polygon);
        assert_eq!(inside.ink_pixels, 9);
        assert_eq!(inside.outside_pixels, 0);
        for y in 12..15 {
            for x in 12..15 {
                layer.put_pixel(x, y, Rgba([0, 0, 0, 255]));
            }
        }
        let mixed = glyph_ink_inside(&layer, 0, 0, &polygon);
        assert_eq!(mixed.ink_pixels, 18);
        assert_eq!(mixed.outside_pixels, 9);
        assert!((mixed.outside_fraction - 0.5).abs() < 1e-6);
    }

    #[test]
    fn outline_erosion_inside_the_allowed_box_escapes_the_pixel_metric() {
        // Page 62 failure mode: cleaning ate a piece of the bubble outline, but
        // the change sits inside the allowed text box, so the area metric is 0.
        let mut original = RgbImage::from_pixel(60, 60, Rgb([255, 255, 255]));
        for degree in 0..360 {
            let angle = (degree as f32).to_radians();
            let x = 30.0 + 20.0 * angle.cos();
            let y = 30.0 + 15.0 * angle.sin();
            original.put_pixel(x.round() as u32, y.round() as u32, Rgb([0, 0, 0]));
        }
        let mut damaged = original.clone();
        for degree in 0..70 {
            let angle = (degree as f32).to_radians();
            let x = 30.0 + 20.0 * angle.cos();
            let y = 30.0 + 15.0 * angle.sin();
            damaged.put_pixel(x.round() as u32, y.round() as u32, Rgb([255, 255, 255]));
        }
        let damage = cleaning_damage(&original, &damaged, &[(0, 0, 60, 60)]);
        assert!(damage.changed_pixels > 0);
        assert_eq!(damage.changed_outside, 0);
        assert_eq!(damage.outside_of_changed, 0.0);

        let polygon = Polygon::ellipse(30.0, 30.0, 20.0, 15.0, 64);
        let contour = contour_preservation(&original, &damaged, &polygon);
        assert!(contour.lost > 0, "{contour:?}");
        assert!(contour.ratio < 1.0);
    }

    #[test]
    fn erased_ink_is_only_counted_outside_the_allowed_boxes() {
        let mut original = RgbImage::from_pixel(40, 20, Rgb([255, 255, 255]));
        for x in 10..30 {
            original.put_pixel(x, 5, Rgb([0, 0, 0]));
            original.put_pixel(x, 15, Rgb([0, 0, 0]));
        }
        let mut final_image = original.clone();
        for x in 10..30 {
            final_image.put_pixel(x, 15, Rgb([255, 255, 255]));
        }
        // The bottom stroke is inside the allowed box: it is original lettering.
        let inside = erased_ink(&original, &final_image, &[(5, 12, 30, 6)]);
        assert_eq!(inside.erased_pixels, 0);
        assert_eq!(inside.erased_inside, 20);
        // The same erasure outside the box is damage.
        let outside = erased_ink(&original, &final_image, &[(5, 0, 30, 6)]);
        assert_eq!(outside.erased_pixels, 20);
        assert_eq!(outside.erased_inside, 0);
        assert_eq!(outside.dark_original, 40);
    }
}
