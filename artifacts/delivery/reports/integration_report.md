# Integration report — chapter 70 end-to-end (real engine)

Run with the merged universal engine on the real 85-page chapter
(`proba/original/Глава_70`, Chinese, Tesseract `chi_sim`).

## Curated acceptance run (manifest of 23 human-checked bubbles)
Command (headless driver, `src-tauri/examples/chapter69_pipeline.rs`):
```
CH69_CHAPTER=proba/original/Глава_70 \
CH69_MANIFEST=proba/report/manifest.json CH69_LANG=chi_sim CH69_STAGE=all \
cargo run --example chapter69_pipeline
```
Results (`proba/report/report.json`, `artifacts/delivery/chapter70/report.json`):
- Import: 85 pages, strip 800×41041.
- Bubbles: 23 curated; translated 23/23; cleaned 23/23; `protectedInk` 20 687 px (bubble outlines kept).
- Text fit: 23/23, 0 misses, 0 missing glyphs, verified-layout renderer.
- Visual QA: 85 pages, 0 damage flags, 0 erased ink outside lettering,
  max outside-of-changed 0.0000.
- Export: 85 PNG, PDF (85 pages), long strip PNG 800×41041.

## Live automatic translation (no manifest; proves the MT stage is not blocked)
```
CH69_KIND=gemini CH69_MODEL=gemini-flash-lite-latest CH69_PAGES_LIST=11,12,15 ...
```
- OCR found 3 real bubbles (1 cross-page); live Gemini translated 3/3; fit 3/3; cleaned 3/3.
- Quality is bounded by OCR: page-12 bubble correct («С твоей ногой всё в порядке?»); one
  cross-page bubble truncated by OCR (`已经疫`) and mistranslated. Recorded in
  `proba/report/auto_gemini/`.
- Conclusion: translation engine works; curated manifest remains the reproducible acceptance path.

## Application smoke (installed RC)
- Installed deb launches and imports chapter 70 (85 pages) — see release_report.md.
- Project persistence/recovery backed by passing Rust tests
  `project_save_load_roundtrip_preserves_content`, `per_document_autosave_and_recovery_roundtrip`,
  and a written `session.json` from the real app.
