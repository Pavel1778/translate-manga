//! Smart page crop.
//!
//! Detects uniform scan/letterbox borders and proposes a crop that never cuts
//! protected content (bubbles, text, panels, characters). Proposals are
//! non-destructive: the caller previews them and applies explicitly.

use image::RgbImage;
use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum CropMode {
    Original,
    Smart,
    Auto,
    Manual,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Rect {
    pub x: u32,
    pub y: u32,
    pub w: u32,
    pub h: u32,
}

impl Rect {
    pub fn right(&self) -> u32 {
        self.x + self.w
    }

    pub fn bottom(&self) -> u32 {
        self.y + self.h
    }

    pub fn area(&self) -> u64 {
        self.w as u64 * self.h as u64
    }

    pub fn intersects(&self, other: &Rect) -> bool {
        self.x < other.right()
            && other.x < self.right()
            && self.y < other.bottom()
            && other.y < self.bottom()
    }
}

#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct CropProposal {
    pub page_id: usize,
    pub mode: CropMode,
    pub rect: Option<Rect>,
    pub confidence: f32,
    /// The confidence is a heuristic score, not a calibrated probability.
    pub confidence_calibrated: bool,
    /// Protected boxes come from detected bubbles; a missed bubble is a blind
    /// spot the proposal cannot know about.
    pub protection_complete: bool,
    pub reason: String,
    pub rejected: bool,
    pub removed_fraction: f32,
}

impl CropProposal {
    fn rejected(page_id: usize, mode: CropMode, reason: impl Into<String>) -> Self {
        Self {
            page_id,
            mode,
            rect: None,
            confidence: 0.0,
            confidence_calibrated: false,
            protection_complete: false,
            reason: reason.into(),
            rejected: true,
            removed_fraction: 0.0,
        }
    }
}

fn corner_color(image: &RgbImage) -> [u8; 3] {
    let width = image.width().max(1);
    let height = image.height().max(1);
    let points = [
        (0, 0),
        (width - 1, 0),
        (0, height - 1),
        (width - 1, height - 1),
    ];
    let mut sum = [0u32; 3];
    for (x, y) in points {
        let pixel = image.get_pixel(x, y);
        for channel in 0..3 {
            sum[channel] += pixel[channel] as u32;
        }
    }
    [(sum[0] / 4) as u8, (sum[1] / 4) as u8, (sum[2] / 4) as u8]
}

fn matches(pixel: &image::Rgb<u8>, color: [u8; 3], tolerance: u8) -> bool {
    (0..3).all(|channel| (pixel[channel] as i32 - color[channel] as i32).abs() <= tolerance as i32)
}

fn row_is_border(image: &RgbImage, y: u32, color: [u8; 3], tolerance: u8) -> bool {
    let mut total = 0u32;
    let mut matching = 0u32;
    for x in 0..image.width() {
        total += 1;
        if matches(image.get_pixel(x, y), color, tolerance) {
            matching += 1;
        }
    }
    total > 0 && matching as f32 / total as f32 >= 0.985
}

fn column_is_border(image: &RgbImage, x: u32, color: [u8; 3], tolerance: u8) -> bool {
    let mut total = 0u32;
    let mut matching = 0u32;
    for y in 0..image.height() {
        total += 1;
        if matches(image.get_pixel(x, y), color, tolerance) {
            matching += 1;
        }
    }
    total > 0 && matching as f32 / total as f32 >= 0.985
}

fn protected_stripe(boxes: &[Rect], stripe: Rect) -> bool {
    boxes.iter().any(|box_| box_.intersects(&stripe))
}

/// Propose a crop for one page. Protected boxes are page-local and must survive.
pub fn propose_crop(
    image: &RgbImage,
    page_id: usize,
    protected: &[Rect],
    mode: CropMode,
    tolerance: u8,
) -> CropProposal {
    if mode == CropMode::Original {
        return CropProposal::rejected(page_id, mode, "original");
    }
    if image.width() < 16 || image.height() < 16 {
        return CropProposal::rejected(page_id, mode, "page too small");
    }
    let color = corner_color(image);
    let mut left = 0u32;
    let mut top = 0u32;
    let mut right = image.width();
    let mut bottom = image.height();

    while top + 1 < bottom
        && row_is_border(image, top, color, tolerance)
        && !protected_stripe(
            protected,
            Rect {
                x: 0,
                y: top,
                w: image.width(),
                h: 1,
            },
        )
    {
        top += 1;
    }
    while bottom > top + 1
        && row_is_border(image, bottom - 1, color, tolerance)
        && !protected_stripe(
            protected,
            Rect {
                x: 0,
                y: bottom - 1,
                w: image.width(),
                h: 1,
            },
        )
    {
        bottom -= 1;
    }
    while left + 1 < right
        && column_is_border(image, left, color, tolerance)
        && !protected_stripe(
            protected,
            Rect {
                x: left,
                y: 0,
                w: 1,
                h: image.height(),
            },
        )
    {
        left += 1;
    }
    while right > left + 1
        && column_is_border(image, right - 1, color, tolerance)
        && !protected_stripe(
            protected,
            Rect {
                x: right - 1,
                y: 0,
                w: 1,
                h: image.height(),
            },
        )
    {
        right -= 1;
    }

    let rect = Rect {
        x: left,
        y: top,
        w: right - left,
        h: bottom - top,
    };
    let original = image.width() as u64 * image.height() as u64;
    let removed = 1.0 - rect.area() as f32 / original.max(1) as f32;
    if rect.w < 16 || rect.h < 16 {
        return CropProposal::rejected(page_id, mode, "crop would erase the page");
    }
    if removed > 0.55 {
        return CropProposal::rejected(page_id, mode, "crop would remove more than 55%");
    }
    // A protected box must not be even partially outside the proposed crop.
    if protected.iter().any(|box_| {
        box_.x < rect.x
            || box_.y < rect.y
            || box_.right() > rect.right()
            || box_.bottom() > rect.bottom()
    }) {
        return CropProposal::rejected(page_id, mode, "protected content outside the crop");
    }
    let confidence =
        (0.4 + removed.min(0.4) + (1.0 - (removed - 0.2).abs()).clamp(0.0, 0.2)).clamp(0.0, 0.99);
    if removed < 0.005 {
        return CropProposal::rejected(page_id, mode, "no meaningful border");
    }
    CropProposal {
        page_id,
        mode,
        rect: Some(rect),
        confidence,
        confidence_calibrated: false,
        protection_complete: false,
        reason: "uniform border removed".to_string(),
        rejected: false,
        removed_fraction: removed,
    }
}

/// Reversible mapping between original page coordinates and a cropped page.
/// Applying a crop is only safe when every object can be mapped with this
/// transform; it is deliberately a separate step from `propose_crop`.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CropTransform {
    pub x: u32,
    pub y: u32,
    pub w: u32,
    pub h: u32,
}

impl CropTransform {
    pub fn new(rect: Rect) -> Self {
        Self {
            x: rect.x,
            y: rect.y,
            w: rect.w,
            h: rect.h,
        }
    }

    fn right(&self) -> u32 {
        self.x.saturating_add(self.w)
    }

    fn bottom(&self) -> u32 {
        self.y.saturating_add(self.h)
    }

    /// Original point -> cropped point; `None` when the point is cut away.
    pub fn to_cropped_point(&self, x: f32, y: f32) -> Option<(f32, f32)> {
        if x < self.x as f32
            || y < self.y as f32
            || x >= self.right() as f32
            || y >= self.bottom() as f32
        {
            return None;
        }
        Some((x - self.x as f32, y - self.y as f32))
    }

    /// Cropped point -> original point; `None` outside the cropped page.
    pub fn to_original_point(&self, x: f32, y: f32) -> Option<(f32, f32)> {
        if x < 0.0 || y < 0.0 || x >= self.w as f32 || y >= self.h as f32 {
            return None;
        }
        Some((x + self.x as f32, y + self.y as f32))
    }

    /// Original rectangle -> cropped rectangle, clipped to the crop.
    pub fn to_cropped_rect(&self, rect: Rect) -> Option<Rect> {
        let left = rect.x.max(self.x);
        let top = rect.y.max(self.y);
        let right = rect.right().min(self.right());
        let bottom = rect.bottom().min(self.bottom());
        if right <= left || bottom <= top {
            return None;
        }
        Some(Rect {
            x: left - self.x,
            y: top - self.y,
            w: right - left,
            h: bottom - top,
        })
    }

    /// Cropped rectangle -> original rectangle.
    pub fn to_original_rect(&self, rect: Rect) -> Rect {
        Rect {
            x: rect.x.saturating_add(self.x),
            y: rect.y.saturating_add(self.y),
            w: rect.w,
            h: rect.h,
        }
    }
}

/// Apply a crop (non-destructive for the source image). Rejects empty or
/// out-of-bounds rectangles and arithmetic overflow.
pub fn apply_crop(image: &RgbImage, rect: Rect) -> Result<RgbImage, String> {
    if rect.w == 0 || rect.h == 0 {
        return Err("crop rectangle is empty".into());
    }
    let right = rect
        .x
        .checked_add(rect.w)
        .ok_or_else(|| "crop rectangle overflows".to_string())?;
    let bottom = rect
        .y
        .checked_add(rect.h)
        .ok_or_else(|| "crop rectangle overflows".to_string())?;
    if right > image.width() || bottom > image.height() {
        return Err("crop rectangle is outside the image".into());
    }
    Ok(image::imageops::crop_imm(image, rect.x, rect.y, rect.w, rect.h).to_image())
}

#[cfg(test)]
mod tests {
    use super::*;
    use image::{Rgb, RgbImage};

    fn page_with_border(border: [u8; 3], content: [u8; 3]) -> RgbImage {
        let mut image = RgbImage::from_pixel(100, 120, Rgb(border));
        for y in 20..100 {
            for x in 15..85 {
                image.put_pixel(x, y, Rgb(content));
            }
        }
        image
    }

    #[test]
    fn detects_white_border() {
        let image = page_with_border([255, 255, 255], [20, 20, 20]);
        let proposal = propose_crop(&image, 0, &[], CropMode::Smart, 10);
        assert!(!proposal.rejected);
        let rect = proposal.rect.unwrap();
        assert_eq!((rect.x, rect.y, rect.w, rect.h), (15, 20, 70, 80));
    }

    #[test]
    fn detects_black_border() {
        let image = page_with_border([0, 0, 0], [200, 200, 200]);
        let proposal = propose_crop(&image, 0, &[], CropMode::Auto, 10);
        assert!(!proposal.rejected);
        assert_eq!(proposal.rect.unwrap().w, 70);
    }

    #[test]
    fn protected_bubble_blocks_border_removal() {
        let image = page_with_border([255, 255, 255], [20, 20, 20]);
        // A bubble sits in the white border on the left.
        let protected = [Rect {
            x: 2,
            y: 40,
            w: 10,
            h: 20,
        }];
        let proposal = propose_crop(&image, 0, &protected, CropMode::Smart, 10);
        // The crop may remove border left of the bubble, but must keep it whole.
        assert!(!proposal.rejected);
        let rect = proposal.rect.unwrap();
        let box_ = protected[0];
        assert!(box_.x >= rect.x && box_.y >= rect.y);
        assert!(box_.right() <= rect.right() && box_.bottom() <= rect.bottom());
    }

    #[test]
    fn full_bleed_page_is_not_cropped() {
        let image = RgbImage::from_fn(80, 80, |x, y| Rgb([(x * 3) as u8, (y * 3) as u8, 90]));
        let proposal = propose_crop(&image, 0, &[], CropMode::Smart, 10);
        assert!(proposal.rejected);
    }

    #[test]
    fn blank_page_is_rejected() {
        let image = RgbImage::from_pixel(100, 100, Rgb([255, 255, 255]));
        let proposal = propose_crop(&image, 0, &[], CropMode::Smart, 10);
        assert!(proposal.rejected);
    }

    #[test]
    fn apply_crop_rejects_invalid_rectangles() {
        let image = RgbImage::from_pixel(20, 20, Rgb([0, 0, 0]));
        assert!(apply_crop(
            &image,
            Rect {
                x: 0,
                y: 0,
                w: 5,
                h: 5
            }
        )
        .is_ok());
        assert!(apply_crop(
            &image,
            Rect {
                x: 18,
                y: 18,
                w: 5,
                h: 5
            }
        )
        .is_err());
        assert!(apply_crop(
            &image,
            Rect {
                x: 0,
                y: 0,
                w: 0,
                h: 5
            }
        )
        .is_err());
        assert!(apply_crop(
            &image,
            Rect {
                x: u32::MAX,
                y: 0,
                w: 2,
                h: 2
            }
        )
        .is_err());
    }

    #[test]
    fn original_mode_never_crops() {
        let image = page_with_border([255, 255, 255], [20, 20, 20]);
        let proposal = propose_crop(&image, 0, &[], CropMode::Original, 10);
        assert!(proposal.rejected);
        assert!(proposal.rect.is_none());
    }
    #[test]
    fn crop_transform_round_trips_points_and_rectangles() {
        let transform = CropTransform::new(Rect {
            x: 100,
            y: 50,
            w: 200,
            h: 300,
        });
        assert_eq!(transform.to_cropped_point(150.0, 100.0), Some((50.0, 50.0)));
        assert_eq!(
            transform.to_original_point(50.0, 50.0),
            Some((150.0, 100.0))
        );
        assert_eq!(transform.to_cropped_point(99.0, 100.0), None);
        assert_eq!(transform.to_cropped_point(300.0, 100.0), None);

        let inner = Rect {
            x: 120,
            y: 80,
            w: 50,
            h: 40,
        };
        let cropped = transform.to_cropped_rect(inner).expect("inside");
        assert_eq!(
            cropped,
            Rect {
                x: 20,
                y: 30,
                w: 50,
                h: 40
            }
        );
        assert_eq!(transform.to_original_rect(cropped), inner);
    }

    #[test]
    fn crop_transform_clips_and_rejects_rectangles() {
        let transform = CropTransform::new(Rect {
            x: 10,
            y: 10,
            w: 40,
            h: 40,
        });
        let clipped = transform
            .to_cropped_rect(Rect {
                x: 0,
                y: 0,
                w: 30,
                h: 30,
            })
            .expect("partial");
        assert_eq!(
            clipped,
            Rect {
                x: 0,
                y: 0,
                w: 20,
                h: 20
            }
        );
        assert!(transform
            .to_cropped_rect(Rect {
                x: 0,
                y: 0,
                w: 10,
                h: 10
            })
            .is_none());
        assert!(transform
            .to_cropped_rect(Rect {
                x: 60,
                y: 60,
                w: 5,
                h: 5
            })
            .is_none());
        assert_eq!(transform.to_original_point(39.9, 39.9), Some((49.9, 49.9)));
        assert_eq!(transform.to_original_point(40.0, 0.0), None);
    }
}
