//! Optional ML inference (feature `ml`).
//!
//! Off by default: the base build does not compile ONNX Runtime and stays
//! small and CPU-only. `--features ml` adds `ort` and the A.1 bubble/text
//! detector. Models are never bundled — the detector loads
//! `detector-v4-s_int8.onnx` from `ZPS_ML_DETECTOR`, `$ZPS_DATA_DIR/ml/`, or
//! `./models/`.
//!
//! OCR uses the detector only when `ZPS_ML_OCR=1` and a model is present;
//! otherwise it falls back to the Tesseract heuristic unchanged.
//!
//! Verified on this branch: `ort` 2.0.0-rc.15 builds and links on Linux, and
//! the detector matches a reference Python run on chapter 70 pages. A.2
//! routing (manga-ocr / PaddleOCR) is scaffolded but NOT TESTED.

pub mod detector;
pub mod env;
pub mod ocr;
pub mod routing;

use std::sync::{Arc, OnceLock};

pub use detector::{Detection, Detector, DetectorConfig};

static DETECTOR: OnceLock<Option<Arc<Detector>>> = OnceLock::new();

/// True when ML OCR was requested and a detector model is available.
pub fn ocr_enabled() -> bool {
    env_flag("ZPS_ML_OCR") && detector::locate_model().is_some()
}

/// Lazily load the shared detector. Returns `None` when the model is missing or
/// fails to load; callers fall back to Tesseract.
pub fn shared_detector() -> Option<Arc<Detector>> {
    DETECTOR
        .get_or_init(|| {
            let path = detector::locate_model()?;
            let mut config = DetectorConfig::new(path);
            if let Ok(threads) = std::env::var("ZPS_ML_THREADS") {
                if let Ok(n) = threads.trim().parse::<usize>() {
                    config.intra_threads = n;
                }
            }
            match Detector::load(config) {
                Ok(detector) => Some(Arc::new(detector)),
                Err(error) => {
                    eprintln!("ml: детектор не загружен, откат на Tesseract: {error}");
                    None
                }
            }
        })
        .clone()
}

fn env_flag(name: &str) -> bool {
    matches!(
        std::env::var(name).ok().as_deref().map(str::trim),
        Some("1") | Some("true") | Some("yes")
    )
}
