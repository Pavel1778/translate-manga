# Acceptance test — v1.4.5

Date: 2026-12-12. Linux sandbox, Tesseract 5.5.0, Xvfb 1600×1000, release binary
`/tmp/target/release/zato-pereveli-studio`.

## Environment

- Repository: `/workspace/project/translate-manga`
- Branch: `feature/v1.4.5-advanced-ocr`, base `d920394` (v1.4.3)
- Test material: `Глава_69.zip` (82 real pages), 20-page ZIP for GUI.
- Tesseract: `chi_sim`, `chi_tra`, `chi_sim_vert`, `chi_tra_vert`, `jpn`,
  `jpn_vert`, `kor`, `kor_vert`, `rus`, `eng`, `osd`.
- Offline MT: Argos `zh_en` 1.9, `en_ru` 1.9, `ja_en` 1.1.
- Fonts for the Unicode check: DejaVu Sans (default) and Noto Sans CJK KR
  (installed in the sandbox).

## OCR

Benchmark details: `docs/acceptance-v1.4.5/OCR_BENCHMARK.md`.

- Carried v1.4.3 `chi_auto` results: traditional title CER 0.393, simplified
  bubble 0.167, credits 0.000, vertical JP 0.000.
- RapidOCR full-page title CER 0.143 but drops `畫`; no vertical JP; no outlined
  caption. Not integrated.
- `tessdata_best` title CER 0.179 → 0.107; no change on simplified lines; no
  outlined-caption fix. Documented as optional manual upgrade.
- Outlined caption `抬头` still reads `格 / 头` — OPEN.

## Undo / Redo for OCR regions

GUI sequence with two history entries (add, move):

1. Add region → dirty «Не сохранено» (`v145_region_added_dirty.png`).
2. Drag region down → new position (`v145_region_moved.png`).
3. Undo → original position (`v145_region_undo_move.png`).
4. Undo add → region gone, dirty «Сохранено»
   (`v145_region_undo_add_saved.png`).
5. Redo add → region restored, dirty «Не сохранено»
   (`v145_region_redo_add_dirty.png`).

Unit coverage: `moveOcrRegion`/`deleteOcrRegion` helpers, history
`beforeOcr/afterOcr` round-trip.

## GUI export

`v145_gui_export_20_pages.png`: «Экспорт завершён», 20 страниц, ZIP path,
file range.

- Path typed into «Папка экспорта» (safe fallback, no unknown directory).
- Scope «Глава по страницам», format JPEG+ZIP.
- Files on disk: `001.jpg`…`020.jpg`, 20 files, JPEG signature `FF D8`,
  800 px wide; `gui-chapter.zip` with 20 JPEG entries in the same order.
- Modal offers «Открыть папку» (copies the path) and «Закрыть».
- PNG/CBZ are covered by `export_writes_png_and_cbz_with_ordered_pages`.

## IME / Unicode

- Pasted `Привет мир / 日本語のテキスト 😀 한글` into the inline editor via the
  clipboard (`v145_unicode_cjk_font.png`).
- Cyrillic, Japanese, emoji render; Korean renders correctly with
  `Noto Sans CJK KR`. With DejaVu Sans Korean showed boxes (missing Hangul in
  the font), which is a font-coverage limitation, not encoding loss.
- IME composition itself is **BLOCKED**: the headless sandbox has no input
  method. Unit tests `textUnicode.test.ts` cover CJK/emoji/combining metrics.

## Translation

`ZPS_MT_MODELS=/tmp/mt-models cargo test --locked -- --ignored --nocapture offline_mt_real`

**7 passed, 0 failed** (121.5 s): zh→ru, ja→ru, paragraphs, long dialogue (5
paragraphs, order kept), glossary. Pivot is still literal.

## Stress tests (20 / 50 / 100 pages, release)

| Pages | Import | Export PNG | Peak RSS |
| ---: | ---: | ---: | ---: |
| 20 | 157 ms | 358 ms | 203 MB |
| 50 | 370 ms | 852 ms | 442 MB |
| 100 | 708 ms | 1 731 ms | 807 MB |

Viewport tiles ~6.7 ms; thumbnails 10.9 / 27.3 / 54.3 ms. OCR 20 pages 19.2 s
(961 ms/page), 39 regions, 3 empty pages, 0 failures.

## Tests

| Check | Result |
| --- | --- |
| `npm test -- --run` | **327 passed / 44 files** |
| `npx tsc --noEmit` | PASS |
| `npm run build` | PASS |
| `npm audit --audit-level=high` | 0 vulnerabilities |
| `cargo fmt --check` | PASS |
| `cargo clippy --all-targets -- -D warnings` | 0 warnings |
| `cargo test --locked` | **211 passed, 0 failed, 30 ignored** |
| real offline MT | **7 passed, 0 failed** |
| `verify_release.py --config-only` | **15/15 PASS** |
| real OCR title/credits/vertical | PASS |

## Not tested / blocked

- Windows GUI/NSIS — BLOCKED (no VM).
- Updater signing — BLOCKED (no keys).
- IME composition — BLOCKED (no IME).
- Decorative/outline glyphs — OPEN.
- Additional OCR engine — evaluated, not integrated (PARTIAL).
