# Acceptance test — v1.4.8

Linux container, Tesseract 5.5.0, chapter-69 fixtures, Xvfb.

## OCR

Benchmark: `docs/acceptance-v1.4.8/OCR_BENCHMARK.md` (11 cases).

| Case | v1.4.7 | v1.4.8 |
| --- | ---: | ---: |
| Outlined vertical `抬头` | 0.500 (`格/头`) | **0.000 (`抬头`)** |
| Traditional title | 0.393 | 0.393 |
| Simplified bubble | 0.167 | 0.167 |
| Credits | 0.000 | 0.000 |
| Vertical Chinese | 0.000 | 0.000 |
| Vertical Japanese | 0.000 | 0.000 |
| Chinese horizontal | — | 0.000 |
| Japanese horizontal | — | 0.000 |
| Korean | — | 0.000 |
| Russian | — | 0.158 |
| English | — | 0.038 |

Root cause and fix:

- original `chi_sim_vert` read `7\n抬头` (noise `7` conf 0); upscaled variant
  invented `襄记/把六` and won; horizontal variants read `格 | 头 ，`;
- v1.4.8 drops zero-confidence single non-CJK words, keeps single Han glyphs,
  and for narrow tall columns (≤120×320) uses the vertical model only on
  original/contrast.

## Regression tests

`ocr_region_reads` (4 PASS): vertical JP/CN, auto Simplified vertical, `抬头`.
`real_chapter_region_ocr` (3 PASS): title, bubble, credits.
`real_chapter_page_ocr` (2 PASS).
`inverted_chinese_fixture_is_read` PASS.
Full Rust: **225 passed, 32 ignored**; frontend **322 passed**.

## Other workflows

- Save/open, export 6 formats, offline MT, OCR Undo/Redo, dirty-state,
  batch OCR were not modified by the OCR-selection change and remain covered by
  the v1.4.7 suites.
- GUI Linux and IME evidence from v1.4.7 remains valid; v1.4.8 changes only the
  OCR backend selection.

## Blocked / not tested

- Windows GUI: BLOCKED (no desktop/VM); NSIS build/install-smoke in CI.
- Windows/macOS IME: NOT TESTED.
- Updater signing: BLOCKED.
- Arbitrary decorative fonts: model-limited.
- Pivot translation: literal.
