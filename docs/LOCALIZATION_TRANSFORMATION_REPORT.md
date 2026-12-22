# Localization transformation report (2026-12-22)

## A. Git

- Branch: `feat/smart-localization` (local; **not pushed** — the task rules require
  the owner's permission before sending changes to GitHub).
- Based on `main` / `origin/main` `1807246`.
- Working tree: source/docs changed, independent artifacts under
  `proba/independent/` are untracked. Nothing was merged, no PR was opened.
- PR #15 (`release/ml-ort`) audited, **not merged**: mergeable, ML CI green,
  `linux-native-smoke` fails on tauri-driver (`tcp connect error`), not on ML.

## B. Implementation status

| Capability | Status | Where |
| --- | --- | --- |
| Content-aware smart crop | IMPLEMENTED | `src-tauri/src/page_analysis.rs` |
| Blank/duplicate/split/page-kind detection | IMPLEMENTED | same |
| Deskew ±3° + preview data | PARTIAL (detection implemented, UI preview not built) | same |
| Smart crop Tauri commands | IMPLEMENTED | `analyze_pages`, `apply_smart_crops` |
| Vision region classification + reading order | IMPLEMENTED (heuristic) | `src-tauri/src/vision.rs` |
| Bubble candidate detection (CPU) | IMPLEMENTED (heuristic) | `vision::detect_bubbles` |
| ML/ONNX detector | PARTIAL (PR #15, not merged) | `release/ml-ort` |
| PaddleOCR/manga-ocr | NOT IMPLEMENTED | planned A.2 |
| Dialogue units / cross-page merge / dedupe | IMPLEMENTED | `src-tauri/src/dialogue.rs` |
| Character context | PARTIAL (glossary names/addresses; no face recognition) | `glossary.rs`, `dialogue.rs` |
| Glossary persistence + conflicts | IMPLEMENTED | `src-tauri/src/glossary.rs` |
| Contextual translation prompt | IMPLEMENTED | `src-tauri/src/translation.rs` |
| Independent review pass | IMPLEMENTED (optional/second call) | `translation.rs`, example |
| Translation quality scanner | IMPLEMENTED | `translation.rs` |
| Adaptive cleaning | IMPLEMENTED | `cleaner::erase_text_region` |
| Outline restoration / safety guards | IMPLEMENTED | `cleaner::restore_long_dark_components`, example |
| Lettering by region type | IMPLEMENTED | example items + `render.rs` |
| Visual QA + overlays | IMPLEMENTED | `src-tauri/src/qa.rs`, `qa/*.png` |
| Export PNG/JPG/PDF/CBZ/long | IMPLEMENTED | `exporter`, `pdf` |
| UI preview screen for crops | PARTIAL | commands/API exist, no dedicated screen |
| Full UI workflow | PARTIAL | existing editor retained; new commands exposed |

## C. Tests and verification

- Rust: **380 passed, 38 ignored, 0 failed** (`cargo test --locked --lib`).
  New tests: smart crop, full-bleed, white bubble, blank, credits, duplicates,
  deskew, page order, vision classification, bubble detector, dialogue merge,
  glossary conflicts, translation issues, OCR noise, QA scores.
- `cargo fmt --check`: PASS.
- Frontend `npx tsc --noEmit`: PASS.
- `npm test`: 463/464 passed; `WindowViewer > mirrors zoom between panes while
  sync is on` failed once under CPU load, then passed alone (11/11). Treated as
  a flaky timing test, not a regression.

## D. Practical result — chapter 70 regression

Existing verified dataset: 23 bubbles, 23 cleaned, 0 untranslated CJK, 0
truncated, 0 missing glyphs; 85 PNG + 85-page PDF + long PNG; 59 unchanged
pages byte-identical to originals. See `proba/report/TRANSLATION_REPORT.md`.

## E. Independent chapter 69 (no manifest, automatic path)

Source: `Глава_69.zip` (82 pages), extracted to `/tmp/ch69_src`.
Output: `proba/independent/Глава_69/001.png…082.png`,
`proba/independent/Глава_69.pdf`, `proba/independent/Глава_69_длинный.png`,
diagnostics in `proba/independent/report/`.

Results:

- 82 pages; smart crop: **16 pages cropped**, **4 exact duplicate pages**,
  0 blank, 0 split candidates. All 82 pages present; 54 pages pixel-identical
  to originals, 16 changed only by crop.
- OCR: 105 raw regions, 44 kept, 61 rejected; bubble detector added 17
  candidates → **28 logical bubbles**, 2 cross-page merges, 2 re-OCR fixes.
- Dialogue: 26 units after dedupe; 24 translations came from the automatic
  translation cache; **12 items rendered** after safety guards.
- 16 bubbles were deliberately left in the original language and **restored
  untouched** because OCR covered only part of the bubble or the cleaner would
  damage the outline. This is reported, not hidden.
- 0 untranslated CJK in rendered items, 0 truncated, 0 fragments, 0 missing
  glyphs; font 23–48 px.
- QA scores: detection 0.81, translation 0.43, cleaning 1.0, lettering 0.43,
  composition 1.0. The low translation/lettering scores reflect the 16
  skipped bubbles, not a false "success".
- PDF: 82 pages; long PNG 800×40015.

**API-quota note:** Gemini free tier reached its 500-request daily limit during
the final independent run. The final pass reused the **automatic** OCR and
translation diagnostics produced by the same pipeline (no manual coordinates,
no manual translations) and applied the final cleaning/dedupe/JSON/safety
fixes. A fresh end-to-end run with new API quota is required for a complete
performance timing.

## F. Documentation

Created:
`PROJECT_ARCHITECTURE.md`, `SMART_PAGE_PROCESSING.md`, `OCR_AND_VISION.md`,
`TRANSLATION_ENGINE.md`, `IMAGE_CLEANING_AND_LETTERING.md`,
`EXPORT_AND_COMPOSITION.md`, `QUALITY_ASSURANCE.md`, `DEVELOPMENT_GUIDE.md`.

Updated: `PIPELINE.md`, `USER_GUIDE.md`, `MASTER_ISSUE_REGISTRY.md`, `AGENTS.md`.

## G. Residual problems / honest limitations

1. **Tesseract is the ceiling.** Stylized vertical CJK and lines cut by page
   boundaries are read partially. 16/28 bubbles on chapter 69 were left
   untouched for this reason. The full fix is A.2 (PaddleOCR/manga-ocr) or the
   PR #15 ML detector, neither of which is merged.
2. **ML detector not integrated.** PR #15 is mergeable but has a flaky GUI smoke
   job; rule 13 forbids merging without the owner's permission.
3. **Character context** is glossary/address based; no face recognition or
   automatic character clustering.
4. **UI preview** for smart crop is not a dedicated screen; Tauri commands and
   TS API exist.
5. **No ground truth** for detection/translation; QA scores are diagnostic.
6. **Cross-page/partial bubbles**: when OCR sees only a fragment, the pipeline
   now restores the original instead of drawing a translation over it. This is
   safe but leaves untranslated bubbles.
7. Watermarks/SFX are intentionally not translated.
