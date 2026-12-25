# Failure log

A record of attempts that did not work, so they are not repeated blindly.

## 2026-12-22 — sandbox resets wiped the build environment (×3)

Each reset removes `~/.cargo`, `/tmp/target`, the Tauri system libraries,
Tesseract and Pillow. Reinstalling costs ~6 min for Rust + ~3 min for apt +
5–6 min for a cold `cargo build`.

Consequences:

- the OCR baseline for chapter 70 was rebuilt twice; the second run is the one
  reported;
- the `textBox` change (OCR line union) **was written but never compiled**: the
  toolchain disappeared before `cargo build`. Status `NOT VERIFIED`.
- a `crop=original` detection run with `detect_blocks.json` output was completed
  only after the first reset.

Mitigation used: every measurement writes its artifacts into the repository
(`proba/validation/*`, `proba/metrics/*`) so the numbers survive a reset.

## 2026-12-22 — Gemini free tier exhausted (HTTP 429)

```
429 You exceeded your current quota ...
metric: generativelanguage.googleapis.com/generate_content_free_tier_requests
```

Model `gemini-3.5-flash-lite` is valid (checked against `/v1beta/models`);
`gemini-2.5-flash-lite` and `gemini-2.0-flash` return 404 “no longer available
to new users”. OpenRouter has no credits here; Ollama is not installed.
Result: chapter 70 translation `BLOCKED`, no fake translation produced.

## 2026-12-22 — “shrink the detector box to the ink” did not change IoU

`detection_geometry_probe.py` shrank 280 of 313 boxes to the dark-ink bounding
box inside a 10% inset. Recall stayed exactly 0.739 / 0.217 / 0.000.

Cause: the balloon outline touches the detection box edge, so the ink bbox is
the box itself. The idea only works together with an outline-aware mask
(erode the border first), which is not implemented.

## 2026-12-22 — duplicate detection was too loose (fixed)

The 8×8 average hash plus a 32×32 mean difference marked pages with *different*
text as duplicates (a 36×16 text block vanishes at 32×32). Fixed earlier by
requiring byte-identical pages for `duplicate_of` and reporting near copies as
`similar_to` (never reused). Regression test:
`page_analysis::tests::pages_that_differ_in_small_text_are_not_duplicates`.

## 2026-12-22 — cleaning reported as success while pixels were restored (fixed)

The cleaner erased a box, then the safety guard restored the original pixels,
but the QA counted the region as `cleaned`. Fixed with `CleaningStats`
(`rolled_back`), so `cleaning` is `succeeded / attempted`. Test:
`qa::tests::rolled_back_cleaning_never_scores_one`.

## 2026-12-22 — single-glyph filter deleted a real bubble (fixed)

`ch70-15 来，踩上去。` was read as `H 士` (no CJK) and silently dropped by the
`<2 CJK` rule. Fixed: fragments are kept in `ocr_fragments.json` with their box,
text and confidence, counted in `qa.json`, never translated.

## 2026-12-22 — mock provider output mistaken for a translation (avoided)

A local mock Ollama server returned `MOCK: <request text>`. It validates the HTTP
path, prompt construction and JSON parsing only; it was never reported as a
chapter translation and the artifacts are labelled `mock`.

## 2026-12-22 — `--page-base` for the manifest

The manifest page indices are 1-based while pipeline pages are 0-based.
Assuming 0-based shifted every GT box by one page height and produced recall
0.000. The evaluator now auto-detects the base by testing both and keeping the
one with more matches (it reported `pageBase: 1`).
