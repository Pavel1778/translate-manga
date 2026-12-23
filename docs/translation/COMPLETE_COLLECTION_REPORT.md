# Complete collection report — Manga acquisition & translation

Branch `release/v1.6.1-quality-closure`. Date 2026-12-23. Nothing pushed/published.

## 1. Source and parser used
- **Source:** twmanga.com — manga **少帥每天都在吃醋 — 變月文化 — 包子漫畫**,
  slug `shaoshuaimeitianduzaichicu-bianyuewenhua` (verified live, HTTP 200).
- **Parser:** the project's existing Rust parser — CLI `tmanga` (`src-tauri/src/bin/tmanga.rs`,
  `src-tauri/src/parser/*`). Built it (`cargo build --bin tmanga`), ran
  `tmanga parse --url ".../0_72.html" --headless`. It saved pages via reqwest with
  Referer/cookies, atomic write, resume, retries. **No new parser was written.**

## 2. Full chapter list (discovered)
- The manga page is a Nuxt app; static HTML exposes only the latest chapter
  (`0_372.html`). The parser's `discover` selector returns "выбранные главы не найдены"
  on the live site → **discovery is broken live** (documented selector drift).
- Numbering confirmed by live titles: `0_70.html`→第69話, `0_71.html`→第70話,
  `0_72.html`→第71話, latest `0_372.html` → **~371 chapters**, formula `chapter N → 0_{N+1}.html`.
- Machine index of all 371 entries: `translate-all/CHAPTER_INDEX.json`.

## 3. How many chapters acquired
- **Chapter 71** acquired from the live source this pass: 47/50 pages by the parser; the
  other **3 are genuine tiny blank webp strips** (800×155/68/50, 502/388/364 B) that the
  parser's min-size filter dropped — restored to keep the full 50-page sequence.
- Chapters 69 and 70 were already in the repo (69 = rendered result only, no originals;
  70 = originals under `proba/original/Глава_70`).
- Result: **3 chapters available (69, 70, 71)**; the other ~368 are listed but
  **not fetched** (see §4).

## 4. Chapters not available / not fetched (why)
- Chapters **72–371**: available at the source but **not fetched this pass**. Reason:
  volume + translation cost (hundreds of chapters × thousands of pages, OCR + paid LLM
  calls) and broken discovery (must crawl direct URLs). This is a bounded batch to run
  with owner budget approval — not fabricated.
- Chapter **69**: **originals are not in the repository** (only the automatic 24/28 render
  in `proba/independent`), so it cannot be re-curated without re-downloading its source.

## 5. Pages per chapter
| Глава | Страниц | Оригиналы | Перевод | PDF |
|---|---|---|---|---|
| 69 | 82 | нет | авто 24/28 | `translate-all/Глава_69/Глава_69.pdf` |
| 70 | 85 | да (85) | курируемый 23/23 | `translate-all/Глава_70/Глава_70.pdf` |
| 71 | 50 | да (50, парсер) | авто 16/16 | `translate-all/Глава_71/Глава_71.pdf` |

## 6. OCR / translation stats
- **Глава 71** (`report.json`): OCR 62 raw → 22 kept → 16 bubbles (3 cross-page);
  translated 16/16 (Gemini flash-lite); text fit 14/16 (2 fits=false: `too_tall`,
  `word_too_wide`); cleaned 12/16; **visual QA 50 pages, 0 damage, 0 erased ink outside**;
  `inkOutsideItems=1`.
- **Глава 70** (curated): 23/23, fit 23/23, 0 missing glyphs, 0 damage.
- **Глава 69** (auto): 24/28, 4 restored (OCR ceiling).

## 7. Visual QA
- Automated (`visualqa`): ch71 0 damage pages; ch70 0 damage; ch69 earlier 0 damage.
- Manual inspection this pass: ch71 page 45 — a **dark spiky bubble kept its Chinese
  text** (cleaner cannot safely repaint dark/textured bubbles). This is a real defect of
  automatic mode, recorded, not hidden.

## 8. Artifacts (paths)
- `translate-all/CHAPTER_INDEX.json`, `GLOSSARY.md`, `SHA256SUMS.txt`, `README.md`.
- `translate-all/Глава_71/{original/, pages/, Глава_71.pdf, Глава_71_длинный.png, ocr.json,
  translations.json, report.json, visual_qa.json, dialogue_units.json, QA_REPORT.md, README.md}`.
- `docs/translation/PARSER_CAPABILITY_AUDIT.md`.

## 9. Checksums
- `translate-all/SHA256SUMS.txt` (PDF + long PNG for 69/70/71).
- Per-page originals SHA256: `translate-all/Глава_71/original/manifest.json`.

## 10. Remaining problems (honest)
- Dark/textured bubbles not translated in automatic mode (ch71 p.45) — needs curated
  manifest or manual review.
- 2 ch71 replies not fitted (too_tall / word_too_wide) — flagged, not overlaid.
- 40 ch71 OCR regions rejected by the fragment filter — possible missed dialogue.
- Parser **discovery selector is broken on the live site**; acquisition works only via
  direct chapter URLs (per-chapter). A discovery fix is needed for `--chapters all`.
- ~368 chapters remain unfetched (volume/cost); chapter 69 lacks originals for re-curation.
- No curated re-run of ch69's 4 problem regions was done this pass (no originals).

## Summary of readiness
- **Fully ready:** chapter 70 (curated, QA pass).
- **Draft / needs review:** chapter 69 (auto 24/28, no originals), chapter 71
  (auto 16/16, dark bubbles + 2 fit misses).
- **Not fetched:** chapters 72–371 (available at source; batch pending budget).
