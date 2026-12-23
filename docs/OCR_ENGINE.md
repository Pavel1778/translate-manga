# OCR engine

## Current engine

- Tesseract 5.5.0 (`chi_sim`, `chi_tra`, `jpn`/vertical when installed) with
  preprocessing variants, PSM 6/11, upscale and binarization.
- The pipeline is bubble-first: regions are validated against the image (light
  uniform interior + dark strokes), split when one block spans two bubbles,
  re-read from an upscaled crop when weak, and unioned across page cuts.
- Noise handling: symbol/latin tokens removed, short replies preserved, region
  boxes tightened to real line boxes.

## Completeness checks

- Detection recall/precision, text length vs bubble area, low confidence,
  partial text → re-OCR or QA flag.
- **Automatic run, chapter 70 (no manifest):** 27 bubbles, 27/27 translated;
  missed 4 manifest bubbles (pages 29, 52, 58, 62) and found 6 noise boxes
  (pages 8, 10, 17, 46, 51, 75). QA flags were empty — a false negative, because
  QA compares translation to the recognised text, not to the true image.
- Curated manifest (23 bubbles) gives 23/23; this is a human-checked result, not
  an OCR result.

## Planned ML engines

- **PaddleOCR v5 ONNX** (`ogkalu/ppocr-v5-onnx`) for Chinese/Korean: det+rec+dict,
  CPU via ONNX Runtime (`ort` rc.15 `load-dynamic`). First choice.
- **manga-ocr** (MIT) for Japanese; `manga-ocr-rs` pins `ort` rc.12 and conflicts
  with the static protobuf, so a direct rc.15 port is preferred.
- Models are not bundled; licences and hashes must be recorded.

## Status

Tesseract path: **VERIFIED** on chapter 70 (with the caveats above).
PaddleOCR/manga-ocr: **OPEN** (A.1 detector exists on `release/ml-ort`).
