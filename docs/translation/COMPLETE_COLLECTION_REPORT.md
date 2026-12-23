# Complete collection report — acquisition & translation (corrected)

Branch `release/v1.6.1-quality-closure`. Date 2026-12-23. Nothing pushed/published.

## 1. Source & parser
- twmanga.com, **少帥每天都在吃醋 — 變月文化 — 包子漫畫**, slug
  `shaoshuaimeitianduzaichicu-bianyuewenhua`.
- Existing Rust parser (`tmanga`, `src-tauri/src/parser/*`) — built and used; no new parser.
- Two modes: `--url` (direct, works) and `--slug … --chapters` (DOM discovery **broken live** —
  AMP page). Reliable discovery added: `scripts/dev-env/discover_twmanga.py` (title-validated scan).

## 2. Real chapter list (discovery)
- **268 available chapters: 1–271, gaps 200/201/233**; 272+ = 404. `DISCOVERED_CHAPTERS.json`.
- **Each chapter is 2 parts**: `0_{N+1}.html` (1/2) + `0_{N+1}_2.html` (2/2).

## 3. What was acquired / translated
| Глава | Страниц | Части | Перевод | QA | Статус |
|---|---|---|---|---|---|
| 69 | 82 (old) | orig 1/2 only (48) | auto 24/28 | needs_manual_review | partial |
| 70 | 85 | both (repo) | curated 23/23 | ready | **ready** |
| **71** | **88** | **both** | **auto 33/33** | needs_manual_review | complete-auto |
| 72 | 50 | 1/2 | auto 27/27 | incomplete | half |
| 73 | 49 | 1/2 | auto 25/25 | incomplete | half |
| 74 | 50 | 1/2 | auto 19/19 | incomplete | half |
| 75 | 48 | 1/2 | auto 17/17 | incomplete | half |

- Processed: **7 chapters**; remaining **261** marked `available_not_fetched`.
- Chapters 72–75 are **part 1/2 only** → not counted as complete.

## 4. Pages / OCR / translation stats
- 71 (both parts): OCR 119 raw → 41 kept → 33 bubbles (4 cross-page); 33/33 translated;
  fit 23/33 (10 misses); cleaned 29/33; visual QA 88 pages, 0 damage, 0 erased ink.
- 72–75 (part 1): 19–27 bubbles each, 100% translated, visual QA 0 damage; 2–9 fit misses each.
- 0 API errors across the pilot. Provider: Gemini `gemini-flash-lite-latest` (free tier).

## 5. Visual QA
Automated `visualqa`: 0 damage pages in all processed chapters. Real defects (recorded, not hidden):
dark/spiky bubbles keep Chinese text (page 45, ch71); long Russian fails to fit small bubbles
(`fits=false`, not overflow); OCR rejects small/textured regions.

## 6. Artifacts
- `translate-all/CHAPTER_INDEX.json` (268 real entries), `DISCOVERED_CHAPTERS.json`,
  `GLOSSARY.md`, `SHA256SUMS.txt`, `README.md`.
- `translate-all/Глава_{69,70,71,72,73,74,75}/` (original/, pages/, PDF, long PNG, JSON, QA).
- Reports: `docs/translation/{PARSER_CAPABILITY_AUDIT,PARSER_DISCOVERY_FIX_REPORT,
  QUALITY_RECOVERY_REPORT,BATCH_PILOT_REPORT,BATCH_EXECUTION_PLAN}.md`.

## 7. Checksums
`translate-all/SHA256SUMS.txt` (PDF + long PNG for existing chapters).

## 8. Cost / scale (measured on pilot)
- ~42 API calls for 5 chapters (~50–60k tokens). Complete chapter ≈ 13 calls.
- Remaining 261 chapters (complete): ≈ **3.5k calls**, ≈ **5M tokens**, ≈ **20h local render**.
- $0 within Gemini free tier (no paid tier/fallback). Bulk run **not started** — needs owner budget.

## 9. Remaining problems (honest)
- Rust DOM discovery unpatched (scan script is the working path).
- Orchestrator fetches **one part**; must fetch both parts and concat (top follow-up).
- Automatic quality is a draft (fit misses, dark bubbles). Chapter-70 quality needs curated manifests.
- Chapter 69 full originals (part 2) not fetched; old render preserved.
- 261 chapters not processed.

## Readiness
- **ready:** 70. **complete but needs review:** 71. **partial/half:** 69, 72–75.
- **Fully translated complete collection: NOT achieved** — ~261 chapters remain; the system to
  do it is in place (discovery + orchestrator + cost model), but the bulk run is budget-gated.

## UPDATE — full-queue batch running + recovery done (HEAD 25580e5)

- **Recovered from BOTH parts (real, complete):** 69=89p, 72=92p, 73=83p, 74=89p, 75=85p —
  each 100% bubbles translated, `untranslatedCjk=0` (layout), visual QA damage 0,
  status `needs_manual_review`. (72 validated first: 51+42=92 pages, PDF 92.)
- **Chapter 70** preserved `ready`. **Chapter 71** complete (both parts, 88p) +
  `QA_REPORT.md` lists the 10 fit-missed replies for manual review. **ch1** done (82p).
- **Full-queue batch is running** over all **268** available chapters (gaps 200/201/233
  excluded), sequential with per-chapter checkpoint (`CHAPTER_STATUS.json`, `BATCH_QUEUE.log`),
  both parts, resume, per-chapter timeout, quota→defer. It has NOT finished (hundreds of
  chapters, hours); real counts at handoff: done = 1,69,70,71,72,73,74,75; 260 not yet processed.
- **PRIORITY #1 caveat (honest):** "no residual Chinese" holds for cleaned light bubbles
  (Chinese erased, Russian placed). It does **NOT** hold for **dark/textured/spiky bubbles**:
  the cleaner refuses to repaint them to avoid damaging art, so Chinese remains there and the
  chapter is `needs_manual_review` (e.g. chapter 71 page 45). These cannot be auto-fixed without
  art damage; they are flagged, never silently passed as ready. A pixel-level CJK re-OCR of the
  final pages is not yet wired into QA (only `untranslatedCjk` of items is reported) — recommended
  next hardening step.

## UPDATE — final-image CJK audit (reality check, HEAD after 25580e5)
`scripts/dev-env/cjk_zero_scan.py` re-OCRs the rendered PNGs (chi_sim). Results:
- **chapter 70** (curated "ready"): 14 pages, **163 CJK chars** — mostly NON-dialogue
  (site watermark 包子漫畫 / 變月文化 logo, SFX, credits) that the curated manifest correctly
  did not translate, plus cover pages.
- **chapter 71**: 21 pages, **331 CJK chars** — dark/spiky bubbles left in original + watermarks/SFX.
So `untranslatedCjk=0` (items) ≠ Chinese-free pixels. A true **CJK-Zero** pass must also decide
watermarks/SFX/credits (erase vs translate), not only dialogue bubbles. Plan+algorithm:
`docs/translation/CJK_ZERO_PASS_PLAN.md`. Queue keeps translating remaining chapters meanwhile.

## UPDATE — CJK-Zero erased-applied (proof of concrete progress)
`scripts/dev-env/cjk_zero_apply.py` (implemented): box-local, background-colour fill of glyph
strokes only, skips textured art. Applied to ch71: **331 → 127 detectable CJK** (84 boxes erased,
189 skipped); PDF regenerated (88p). ch70 left untouched (reference). **Still not zero**: dark
white-on-dark glyphs are invisible to tesseract, textured regions skipped — these need the
engine-level detector+inpaint pass. Queue continues translating the rest.
