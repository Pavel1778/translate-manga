//! A.1 bubble/text detector.
//!
//! `ogkalu/comic-text-and-bubble-detector` (RT-DETR-v2, int8) exported to ONNX.
//! Input `images` is `[1, 3, 640, 640]` rescaled to `[0, 1]` (no mean/std),
//! squish-resized to 640×640. `orig_target_sizes` is `[width, height]`, which
//! the model uses to scale boxes back to page pixels. Outputs are `labels`,
//! `boxes` (`xyxy` in page pixels) and `scores` for 300 queries.
//!
//! Classes: 0 `bubble`, 1 `text_bubble` (text inside bubbles), 2 `text_free`
//! (text outside bubbles). OCR needs classes 1 and 2.

use image::imageops::{self, FilterType};
use image::RgbImage;
use ort::session::Session;
use ort::value::Tensor;
use serde::{Deserialize, Serialize};
use std::path::PathBuf;
use std::sync::Mutex;

pub const INPUT_SIZE: u32 = 640;
pub const CLASS_NAMES: [&str; 3] = ["bubble", "text_bubble", "text_free"];
pub const MODEL_FILE: &str = "detector-v4-s_int8.onnx";

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct Detection {
    pub class_id: usize,
    pub label: String,
    pub score: f32,
    pub x: f32,
    pub y: f32,
    pub w: f32,
    pub h: f32,
}

impl Detection {
    /// Text that needs OCR: text inside bubbles and free text, not the bubble
    /// outline itself.
    pub fn is_text(&self) -> bool {
        matches!(self.class_id, 1 | 2)
    }
}

#[derive(Clone, Debug)]
pub struct DetectorConfig {
    pub model_path: PathBuf,
    pub score_threshold: f32,
    pub iou_threshold: f32,
    /// 0 lets ONNX Runtime pick the default thread count.
    pub intra_threads: usize,
}

impl DetectorConfig {
    pub fn new(model_path: impl Into<PathBuf>) -> Self {
        Self {
            model_path: model_path.into(),
            score_threshold: 0.35,
            iou_threshold: 0.5,
            intra_threads: 0,
        }
    }
}

pub struct Detector {
    session: Mutex<Session>,
    config: DetectorConfig,
}

impl Detector {
    pub fn load(config: DetectorConfig) -> Result<Self, String> {
        if !config.model_path.is_file() {
            return Err(format!(
                "модель детектора не найдена: {}",
                config.model_path.display()
            ));
        }
        let environment = crate::ml::env::environment()?;
        let mut builder = Session::builder(environment)
            .map_err(|error| format!("ONNX Runtime session: {error}"))?;
        if config.intra_threads > 0 {
            builder = builder
                .with_intra_threads(config.intra_threads)
                .map_err(|error| format!("ONNX Runtime threads: {error}"))?;
        }
        let session = builder
            .commit_from_file(&config.model_path)
            .map_err(|error| format!("ONNX Runtime загрузка модели: {error}"))?;
        Ok(Self {
            session: Mutex::new(session),
            config,
        })
    }

    pub fn config(&self) -> &DetectorConfig {
        &self.config
    }

    /// Detect bubbles and text regions on one page image.
    pub fn detect(&self, page: &RgbImage) -> Result<Vec<Detection>, String> {
        let (input, width, height) = preprocess(page);
        let images = Tensor::<f32>::from_array((
            [1usize, 3, INPUT_SIZE as usize, INPUT_SIZE as usize],
            input,
        ))
        .map_err(|error| format!("вход images: {error}"))?;
        let sizes = Tensor::<i64>::from_array(([1usize, 2], vec![width as i64, height as i64]))
            .map_err(|error| format!("вход orig_target_sizes: {error}"))?;
        let mut session = self
            .session
            .lock()
            .map_err(|_| "детектор: mutex poisoned".to_string())?;
        let outputs = session
            .run(ort::inputs!["images" => images, "orig_target_sizes" => sizes])
            .map_err(|error| format!("ONNX Runtime inference: {error}"))?;
        let (_, labels) = outputs["labels"]
            .try_extract_tensor::<i64>()
            .map_err(|error| format!("labels: {error}"))?;
        let (_, boxes) = outputs["boxes"]
            .try_extract_tensor::<f32>()
            .map_err(|error| format!("boxes: {error}"))?;
        let (_, scores) = outputs["scores"]
            .try_extract_tensor::<f32>()
            .map_err(|error| format!("scores: {error}"))?;
        Ok(decode(
            labels,
            boxes,
            scores,
            width as f32,
            height as f32,
            self.config.score_threshold,
            self.config.iou_threshold,
        ))
    }
}

/// Resize to 640×640 (squish, no aspect padding), rescale to `[0, 1]`, and lay
/// out as NCHW. Returns the flat tensor plus the original page size.
pub(crate) fn preprocess(page: &RgbImage) -> (Vec<f32>, u32, u32) {
    let (width, height) = (page.width(), page.height());
    let resized = imageops::resize(page, INPUT_SIZE, INPUT_SIZE, FilterType::Triangle);
    let plane = (INPUT_SIZE * INPUT_SIZE) as usize;
    let mut data = vec![0.0f32; 3 * plane];
    for (index, pixel) in resized.pixels().enumerate() {
        data[index] = pixel[0] as f32 / 255.0;
        data[plane + index] = pixel[1] as f32 / 255.0;
        data[2 * plane + index] = pixel[2] as f32 / 255.0;
    }
    (data, width, height)
}

/// Turn raw RT-DETR outputs into page-pixel detections.
#[allow(clippy::too_many_arguments)]
pub(crate) fn decode(
    labels: &[i64],
    boxes: &[f32],
    scores: &[f32],
    width: f32,
    height: f32,
    score_threshold: f32,
    iou_threshold: f32,
) -> Vec<Detection> {
    let queries = scores.len().min(labels.len()).min(boxes.len() / 4);
    let mut detections = Vec::new();
    for query in 0..queries {
        let score = scores[query];
        if !score.is_finite() || score < score_threshold {
            continue;
        }
        let class_id = labels[query];
        if class_id < 0 || class_id as usize >= CLASS_NAMES.len() {
            continue;
        }
        let raw = &boxes[query * 4..query * 4 + 4];
        let x1 = raw[0].clamp(0.0, width);
        let y1 = raw[1].clamp(0.0, height);
        let x2 = raw[2].clamp(0.0, width);
        let y2 = raw[3].clamp(0.0, height);
        let w = (x2 - x1).max(0.0);
        let h = (y2 - y1).max(0.0);
        if w < 2.0 || h < 2.0 {
            continue;
        }
        detections.push(Detection {
            class_id: class_id as usize,
            label: CLASS_NAMES[class_id as usize].to_string(),
            score,
            x: x1,
            y: y1,
            w,
            h,
        });
    }
    // RT-DETR is end-to-end, but the int8 export can repeat a query per class;
    // drop near-duplicates per class.
    nms(&mut detections, iou_threshold);
    detections.sort_by(|a, b| {
        a.y.partial_cmp(&b.y)
            .unwrap_or(std::cmp::Ordering::Equal)
            .then(a.x.partial_cmp(&b.x).unwrap_or(std::cmp::Ordering::Equal))
    });
    detections
}

fn iou(a: &Detection, b: &Detection) -> f32 {
    let ix1 = a.x.max(b.x);
    let iy1 = a.y.max(b.y);
    let ix2 = (a.x + a.w).min(b.x + b.w);
    let iy2 = (a.y + a.h).min(b.y + b.h);
    let inter = (ix2 - ix1).max(0.0) * (iy2 - iy1).max(0.0);
    let union = a.w * a.h + b.w * b.h - inter;
    if union <= 0.0 {
        0.0
    } else {
        inter / union
    }
}

pub(crate) fn nms(detections: &mut Vec<Detection>, iou_threshold: f32) {
    detections.sort_by(|a, b| {
        b.score
            .partial_cmp(&a.score)
            .unwrap_or(std::cmp::Ordering::Equal)
    });
    let mut kept: Vec<Detection> = Vec::with_capacity(detections.len());
    for detection in detections.drain(..) {
        if kept.iter().any(|other| {
            other.class_id == detection.class_id && iou(other, &detection) > iou_threshold
        }) {
            continue;
        }
        kept.push(detection);
    }
    *detections = kept;
}

/// Find the detector model: `ZPS_ML_DETECTOR`, then `$ZPS_DATA_DIR/ml/`, then
/// `./models/`. The model is not bundled.
pub fn locate_model() -> Option<PathBuf> {
    if let Ok(value) = std::env::var("ZPS_ML_DETECTOR") {
        let path = PathBuf::from(value);
        if path.is_file() {
            return Some(path);
        }
    }
    let mut candidates = Vec::new();
    if let Ok(dir) = std::env::var("ZPS_DATA_DIR") {
        candidates.push(PathBuf::from(dir).join("ml").join(MODEL_FILE));
    }
    if let Some(dir) = dirs::data_dir() {
        candidates.push(dir.join("zato-pereveli-studio").join("ml").join(MODEL_FILE));
    }
    candidates.push(PathBuf::from("models").join(MODEL_FILE));
    candidates.into_iter().find(|path| path.is_file())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn detection(class_id: usize, score: f32, x: f32, y: f32, w: f32, h: f32) -> Detection {
        Detection {
            class_id,
            label: CLASS_NAMES[class_id].to_string(),
            score,
            x,
            y,
            w,
            h,
        }
    }

    #[test]
    fn preprocess_is_nchw_in_unit_range() {
        let page = RgbImage::from_pixel(3, 2, image::Rgb([255, 128, 0]));
        let (data, width, height) = preprocess(&page);
        assert_eq!((width, height), (3, 2));
        assert_eq!(data.len(), 3 * (INPUT_SIZE * INPUT_SIZE) as usize);
        let plane = (INPUT_SIZE * INPUT_SIZE) as usize;
        assert!((data[0] - 1.0).abs() < 1e-6);
        assert!((data[plane] - 128.0 / 255.0).abs() < 1e-6);
        assert!((data[2 * plane] - 0.0).abs() < 1e-6);
    }

    #[test]
    fn decode_filters_low_scores_and_clamps() {
        let labels = [1i64, 0, 2, 1];
        let scores = [0.9f32, 0.2, 0.8, 0.7];
        let boxes = [
            -5.0, 10.0, 100.0, 60.0, // clamped to x=0
            0.0, 0.0, 10.0, 10.0, // below threshold
            700.0, 400.0, 900.0, 600.0, // clamped to 800x487
            20.0, 20.0, 30.0, 30.0,
        ];
        let found = decode(&labels, &boxes, &scores, 800.0, 487.0, 0.35, 0.5);
        assert_eq!(found.len(), 3);
        let text: Vec<_> = found.iter().filter(|d| d.is_text()).collect();
        assert_eq!(text.len(), 3);
        assert_eq!(found[0].x, 0.0);
        let far = found.iter().find(|d| d.x >= 700.0).unwrap();
        assert_eq!(far.x, 700.0);
        assert_eq!(far.x + far.w, 800.0);
        assert_eq!(far.y + far.h, 487.0);
    }

    #[test]
    fn nms_drops_same_class_duplicates_but_keeps_other_classes() {
        let mut found = vec![
            detection(0, 0.9, 10.0, 10.0, 100.0, 100.0),
            detection(0, 0.8, 12.0, 12.0, 100.0, 100.0),
            detection(1, 0.7, 10.0, 10.0, 100.0, 100.0),
        ];
        nms(&mut found, 0.5);
        assert_eq!(found.len(), 2);
        assert!(found.iter().any(|d| d.class_id == 0 && d.score == 0.9));
        assert!(found.iter().any(|d| d.class_id == 1));
    }

    #[test]
    fn missing_model_is_reported() {
        let error = Detector::load(DetectorConfig::new("/nonexistent/detector.onnx"))
            .map(|_| ())
            .unwrap_err();
        assert!(error.contains("не найдена"), "{error}");
    }
}
