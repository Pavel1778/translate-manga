# OCR Engine 2.0: honest status

Date: 2026-12-23. No OCR Router 2.0 was implemented in this pass.

## What exists and is verified

- **Tesseract 5.5** is the only OCR engine actually used and verified. The
  sandbox has `chi_sim`, `chi_tra`, `eng`, `osd`; the pipeline runs parallel
  page OCR plus `chi_sim`/`chi_tra` block passes and re-OCR of weak bubbles.
- **OCR post-processing** (`clean_text`, `is_watermark`, `is_noise_line`):
  stroke-noise removal, CJK spacing, simplified + traditional credits
  (`編輯`, `腳本`, `責任編輯`, `編劇`, `主編`, …), Latin-heavy CJK lines and tiny
  fragments dropped. Short CJK-only replies are kept.
- **Classification and QA** (`manga.rs`): page/text kinds, reading order,
  cross-page linking, `qa_flags` (`untranslated_cjk`, `truncated`, `fragment`,
  `too_short`, `ocr_noise`, `idiom_miss`).
- **Chapter 70 curated manifest**: 23 human-checked bubbles. It is a *partial
  ground truth* for those boxes, not an exhaustive annotation.

## What does not exist

- **No multi-engine router.** `PaddleOCR` and `Manga-OCR` are not integrated,
  their weights are not installed, and no inference has been run. There is no
  candidate comparison, no calibrated confidence across engines.
- **Recall is measured only against a partial annotation.** Chapter 70 manifest:
  23 text boxes. Detection recall is 0.696@IoU0.3, 0.435@0.5, 0.304@0.75 in the
  text-box domain; 0.696/0.174/0.000 in the bubble domain. A missed bubble
  outside the manifest is still unmeasured, so this is a lower bound, not full
  recall.
- **No independent OCR ground truth.** Precision/recall cannot be computed:
  a missed bubble has no annotation. "23/23 translated" means 23 found bubbles,
  not 23/23 real bubbles.
- **No panel/bubble detector** beyond heuristics; `release/ml-ort` contains a
  feature-gated ONNX text/bubble detector (A.1) and a routing skeleton (A.2)
  whose `available_engine` is still Tesseract. It is not merged.

## Measured behaviour

- Synthetic ground truth (`ocr_ground_truth`): page-level precision 0.600,
  recall 0.375, CER 0.757; block-level CER 0.010 (segmentation is the bottleneck).
- Chapter 70 (partial manifest): see the table above; text-tight boxes double
  matching at IoU 0.5.

- Chapter 70, automatic OCR on pages 1–8 (`chi_sim+eng`): 9 raw regions, 3 kept,
  2 bubbles. The first pages are credits/title pages; the manifest exists
  because automatic OCR misses stylised and cut CJK.
- Chapter 70, curated manifest: 23 bubbles, 23 translated, 0 QA flags on the
  curated text.
- Chapter 69 automatic baseline (previous run, recorded in
  `docs/ACCEPTANCE_UNIVERSAL_ENGINE.md`): 34 bubbles, 26/34 text fit, QA flags
  1 `fragment` + 1 `truncated`.

## What OCR 2.0 would require

1. A router interface with per-engine availability, language selection,
   candidate comparison and calibrated confidence.
2. Real PaddleOCR (zh/ko) and manga-ocr (ja) inference, CPU-friendly, with
   model licensing and packaging decided.
3. A ground-truth set with exhaustive bubble annotations (not just curated
   boxes) to measure detection recall and CER/WER.
4. Blind chapters that were never used for tuning.

None of these is claimed as done.
