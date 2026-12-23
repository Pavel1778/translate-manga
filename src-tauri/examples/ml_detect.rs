//! Run the A.1 detector on one image.
//!
//! ```bash
//! cargo run --features ml --example ml_detect -- page.png [detector.onnx]
//! ```
//!
//! Without an explicit model path it uses `ZPS_ML_DETECTOR` or the default
//! search paths. Prints one detection per line: `label score x,y WxH`.

use zato_pereveli_studio_lib::ml::detector::locate_model;
use zato_pereveli_studio_lib::ml::{Detector, DetectorConfig};

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let args: Vec<String> = std::env::args().collect();
    let image_path = args
        .get(1)
        .ok_or("usage: ml_detect <image> [detector.onnx]")?;
    let model = match args.get(2) {
        Some(path) => std::path::PathBuf::from(path),
        None => locate_model().ok_or("model not found; set ZPS_ML_DETECTOR or pass a path")?,
    };
    let detector = Detector::load(DetectorConfig::new(model))?;
    let image = image::open(image_path)?.to_rgb8();
    let detections = detector.detect(&image)?;
    println!(
        "{} detections on {}x{}",
        detections.len(),
        image.width(),
        image.height()
    );
    for detection in detections {
        println!(
            "{} {:.3} {:.0},{:.0} {:.0}x{:.0}",
            detection.label, detection.score, detection.x, detection.y, detection.w, detection.h
        );
    }
    Ok(())
}
