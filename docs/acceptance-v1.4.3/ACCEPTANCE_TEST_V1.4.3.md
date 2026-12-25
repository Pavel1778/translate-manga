# Acceptance test — v1.4.3

Date: 2026-12-12. Linux sandbox, Tesseract 5.5.0, Xvfb 1600×1000,
release binary `/tmp/target/release/zato-pereveli-studio`.

## Environment

- Repository: `/workspace/project/translate-manga`
- Branch: `feature/v1.4.3-ocr-quality`
- Source of test pages: `Глава_69.zip` (82 real pages, extracted to
  `/tmp/mts-data/ch69/Глава_69`).
- Tesseract packs installed: `chi_sim`, `chi_tra`, `chi_sim_vert`,
  `chi_tra_vert`, `jpn`, `jpn_vert`, `kor`, `kor_vert`, `rus`, `eng`, `osd`.
- Offline MT models: Argos `zh_en` 1.9, `en_ru` 1.9, `ja_en` 1.1
  (downloaded into `/tmp/mt-models/mt-models` for the ignored tests).

## OCR

Reproducible benchmark: `docs/acceptance-v1.4.3/OCR_BENCHMARK.md`.

| Case | Before (chi_sim+eng) | After (chi_auto+eng) |
| --- | ---: | ---: |
| Traditional title (page 001) | CER 1.107 | **CER 0.393** |
| Simplified bubble (page 006) | CER 0.167 | CER 0.167 |
| Simplified credits (page 003) | CER 0.000 | CER 0.000 |
| Vertical Japanese fixture | CER 0.000 | CER 0.000 |

GUI evidence:

- `v143_ocr_auto_language.png` — OCR tool shows
  «Китайский (авто: упр./трад.) + англ.».
- `v143_ocr_traditional_title.png` — real drag over the title line returns
  `本漫畫由包子漫畫收集整理，更多免費漫畫請搜索「包子漫畫」`, confidence 89 %,
  2357 ms. The `畫` glyph is preserved.

RapidOCR was installed and measured (title CER 0.214, bubble 0.000,
credits 0.000, vertical JP 1.000 — no text) but is not integrated; see the
benchmark document for the dependency/size reasons.

## Multi-region

- `v143_multi_region.png` — two page-linked regions (title and logo), toast
  «OCR-регион добавлен», dirty indicator «Не сохранено».
- `v143_region_moved_resized.png` — selected region with Konva transformer
  handles; dragging/resizing updates the region without touching the page.
- Per-region buttons: «Распознать», «Перевести», «Очистить», delete icon.
- Unit tests: `OcrPanel.test.tsx` (selected-page OCR, single-region OCR,
  single-region delete), `ocrRegions.test.ts` (page-local rect conversion).

## Translation (offline, real models)

Command:

```bash
ZPS_MT_MODELS=/tmp/mt-models \
  cargo test --locked -- --ignored --nocapture offline_mt_real
```

Result: **6 passed, 0 failed** (50.8 s).

- `zh→en`: `Hello.`; `zh→ru`: `Добрый день, это комический разговор.`
- `ja→ru`: `Здравствуй, мир. Это комический разговор.`
- Paragraphs: `Здравствуйте, весь мир.\n\nЭто комический разговор.`
- Long dialogue (5 paragraphs, order and breaks kept):
  `Здравствуйте, я Форести. ... Учитель сказал не приближаться к этому холму.
  ... Беги, не оглядывайся!`
- Glossary: `Привет, я Линь Фэн. учитель здесь.` — name protected.

Network isolation via `unshare -n` is **BLOCKED** in this sandbox
(`Operation not permitted`). The translation path uses only local CTranslate2
models and ran without API keys, but this is not a substitute for `unshare`.

## Export

Real-file test: `export_writes_png_and_cbz_with_ordered_pages`.

- PNG: 3 files, PNG signature `89 50 4E 47`, names `001.png`–`003.png`,
  width 300, non-trivial size.
- CBZ: archive `.cbz`, 3 JPEG entries in order `001.jpg`, `002.jpg`,
  `003.jpg`, each starts with `FF D8`.
- Source strip pixel unchanged after export.
- Existing tests cover JPEG and ZIP (`export_writes_jpeg_and_zip`,
  `zip_archive_contains_every_exported_page`).

GUI: `v143_export_dialog.png` shows the native folder chooser opened by
«Файл → Экспорт главы…». Automating the GTK chooser in the headless session
did not complete, so the GUI-to-file step is **PARTIAL**; the export engine
itself is verified with real files by the Rust test.

## Stress tests (20 / 50 / 100 pages)

Controlled set built from real chapter-69 pages (repeated to the target count;
not presented as new manga). `page_ops_bench` in release mode.

| Pages | Strip | Import (decode+stitch) | Export PNG | Peak RSS |
| ---: | --- | ---: | ---: | ---: |
| 20 | 800×10 240 | 153 ms | 344 ms | 196 MB |
| 50 | 800×25 383 | 364 ms | 881 ms | 442 MB |
| 100 | 800×50 506 | 704 ms | 1 702 ms | 790 MB |

Viewport tiles stayed at ~6.8 ms; page thumbnails for the whole chapter were
10.9 / 28.4 / 54.0 ms. OCR on the 20-page set (`chi_auto`, page pass):
17.7 s total, 886 ms/page average, 36 regions, 4 empty pages, 0 failures.

## Editor / GUI

- `v143_zip_import.png` — ZIP import, 20 pages, version 1.4.3.
- `v143_split_view.png` — Split View original/result, OCR overlay.
- Dirty flag visible after adding an OCR region («Не сохранено»).
- Existing frontend suites cover Escape rollback, dirty recomputation
  (`isDirtyAfterHistory`), Undo/Redo and shortcuts.

## Not tested / blocked

- **Windows GUI/NSIS** — no Windows VM. Rust CI only.
- **Updater signing** — no production keys.
- **IME composition in GUI** — no IME in the headless sandbox; Unicode
  insertion is covered by tests, IME is NOT TESTED.
- **GUI export to a chosen folder** — native chooser automation PARTIAL.
- **Decorative/outlined fonts** — still model-limited; see Known Issues.
- **Literary pivot quality** — functional, but still literal; OPEN.
