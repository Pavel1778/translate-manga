# Manga OCR / CV / translation — research

Status: research note for the translation-quality work on top of `d09aca1`.
Nothing in this document is a new runtime dependency by itself.

## What the pipeline uses today

- OCR: local Tesseract 5.5.0 (`chi_sim`, vertical models, preprocessing variants).
- Text regions: Tesseract TSV blocks, merged by `ocr.rs`; the headless pipeline
  additionally tightens boxes with `recognize_region` line boxes.
- Translation: existing AI providers (`Ollama`, OpenAI-compatible, Anthropic,
  Gemini) through `ai::translate_batch`; no mandatory paid API.
- Rendering: `render.rs` (ab_glyph + fontdb, bundled Balsamiq Sans, DejaVu
  glyph fallback).
- Cleaning: `cleaner::clean_text_region` (near-neutral dark mask, flat-bubble
  repaint, diffusion inpaint).
- Optional ML detector: `release/ml-ort` branch, `ort` 2.0.0-rc.15 with
  `load-dynamic`, A.1 RT-DETR bubble/text detector behind `--features ml`.

## Candidate technologies

| Candidate | What it does | Problem it solves | Integration | Resources | License | Local |
|---|---|---|---|---|---|---|
| **PaddleOCR v5 ONNX** (`ogkalu/ppocr-v5-onnx`) | DBNet text detection + SVTR/CTC recognition + dictionaries (ch, korean, latin, eslav) | Chinese/Korean recognition on stylised bubbles; per-bubble crops | Add as a second OCR engine behind the `ml` feature; run with the same `ort` rc.15 `load-dynamic` runtime; feed text bubbles from A.1; CTC decode with the shipped dict | CPU, ONNX Runtime; models are a few MB to tens of MB, downloaded on demand, not bundled | PaddleOCR Apache-2.0; model repo Apache-2.0 (verify `MODEL_LICENSE` before shipping) | Yes, CPU via ONNX Runtime |
| **manga-ocr** (`mayocream/manga-ocr-onnx`, MIT; `manga-ocr-rs` 1.0.0) | Japanese ViT encoder + BERT decoder | Japanese vertical/handwritten dialogue | Prefer a direct encoder/decoder port on `ort` rc.15; `manga-ocr-rs` pins `ort` rc.12 with static `download-binaries`, which reintroduces the protobuf clash we removed | CPU; encoder/decoder models ~400 MB, on demand | MIT | Yes, CPU |
| **ogkalu comic-text-and-bubble-detector** | RT-DETR-v2, classes `bubble`, `text_bubble`, `text_free`; int8 ONNX 11.1 MB, 640×640 | Geometric bubble/text detection instead of the "only bubbles" heuristic; per-bubble OCR; cleaning inside bubbles | A.1 already implemented in `release/ml-ort`; use `text_bubble`/`text_free` as OCR seeds and `bubble` as the clean mask | CPU; 11 MB model, on demand | Apache-2.0 (verify model card) | Yes |
| **Panel detection** (Magi/DeepPanel-class models) | Panel boxes and order | Reading order across panels; large-page structure | Not integrated; needs a verified local model + license review. Defer until A.1/A.2 is stable | GPU/CPU, model size varies | varies; several are non-commercial | Not verified |
| **LLM context / glossary / QA** | Context-aware batch translation, glossary, second-pass editing | Fragments, unnatural Russian, inconsistent names | Already supported by `ai::translate_batch` (glossary + context + instructions); add context windows, glossary file, QA pass | Provider quota; Ollama keeps it local | provider-dependent | Ollama: yes |
| **Russian grammar/style checkers** (LanguageTool self-hosted) | Grammar/style suggestions | Grammar and punctuation QA | Optional offline service; not required for the pipeline | JVM + ~200 MB | LGPL/MPL (server) | Yes, self-hosted |

## What we verified in this environment

- `ort` 2.0.0-rc.15 builds and runs with `load-dynamic`; `Environment` init is
  tested; A.1 detector matches a reference Python run (page 035: `bubble 0.961`,
  `text_bubble 0.919`).
- crates.io sparse index returns 200 for `ort` and `manga-ocr-rs` (the earlier
  403 was the web API rate limit).
- `ogkalu/ppocr-v5-onnx` exposes `ch_PP-OCRv5_mobile_det.onnx`,
  `ch_PP-OCRv5_rec_mobile_infer.onnx`, `korean_PP-OCRv5_rec_mobile_infer.onnx`
  and dictionaries; `ogkalu/comic-text-and-bubble-detector` exposes
  `detector-v4-s_int8.onnx` (11 120 765 bytes).
- Comic Neue has no Cyrillic; Balsamiq Sans and Comic Relief both do (see
  `docs/OCR.md`). The integrated line keeps Balsamiq Sans because it has a more
  comic look and the renderer validates glyph coverage per string; Comic Relief
  was verified on control pages as an alternative.

## Recommended order

1. Keep Tesseract as the default engine.
2. Finish **A.2 (c)**: PaddleOCR v5 ONNX for Chinese/Korean on `ort` rc.15
   `load-dynamic`, fed by A.1 text bubbles. This is the highest-value fix for
   chapter 70 (Chinese) and avoids the `manga-ocr-rs` rc.12 conflict.
3. Then **(a)** port manga-ocr encoder/decoder to rc.15 for Japanese.
4. Add panel detection only after a model and license are verified.
5. Keep LLM translation optional: Ollama local must remain a first-class path.

## Rules for adopting a model

- Do not bundle large models; download on demand and document the URL + hash.
- Record the license and the exact file names in this document.
- Add a unit test for preprocessing/postprocessing that does not need the model,
  and an ignored end-to-end test that runs when the model path is set.
- Never claim an engine is "verified" without an end-to-end run on a real page.
