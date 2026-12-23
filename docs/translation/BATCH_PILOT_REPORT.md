# Batch pilot report — chapters 71–75 (free-tier Gemini)

Branch `release/v1.6.1-quality-closure`. Date 2026-12-23. Nothing pushed.

Provider: Gemini `gemini-flash-lite-latest` (free tier), OCR local (Tesseract `chi_sim`),
render/QA local. No paid API used. The OpenHands-provider free model is not wired into the
pipeline (no endpoint/model configured); the existing Gemini free-tier path was used.

## Per-chapter results (measured from report.json)

| Глава | Страниц | Ч. части | OCR raw→kept | Реплик | Переведено | OCR-проблемы (rejected) | Очистка | Text-fit misses | Visual QA | API-вызовы | Статус |
|---|---|---|---|---|---|---|---|---|---|---|---|
| 71 (both parts) | 88 | 1/2+2/2 | 119→41 | 33 (4 cross-page) | 33/33 | 78 rejected | 29/33 | 10/33 | 0 damage, 0 erased | ~13 (6 batch + 7 retry) | needs_manual_review |
| 72 | 50 | **1/2 only** | 62→22 | 27 | 27/27 | 40 | 27/27 | 7/27 | 0 damage | 8 | incomplete (part 2 missing) |
| 73 | 49 | **1/2 only** | 70→? | 25 | 25/25 | — | 24/25 | 9/25 | 0 damage | 8 | incomplete |
| 74 | 50 | **1/2 only** | 69→? | 19 | 19/19 | — | 15/19 | 2/19 | 0 damage | 7 | incomplete |
| 75 | 48 | **1/2 only** | 57→? | 17 | 17/17 | — | 14/17 | 7/17 | 0 damage | 6 | incomplete |

Totals across the pilot: **5 chapters processed, 4 complete-halves + 1 full (71)**, 373 pages
rendered, **121 bubbles translated, 0 API errors, 0 visual-damage pages**.
Problems are quality, not crashes: OCR rejects many small/textured regions; long Russian text
fails to fit small bubbles (→ `fits=false`, not overflow); dark/spiky bubbles keep Chinese.

## API usage (measured)
- Calls: 71 ≈ 13, 72 = 8, 73 = 8, 74 = 7, 75 = 6 → **~42 calls / 5 chapters**.
- Calls ≈ `ceil(bubbles/6)` batch + retries (batch size 6). Full chapters (33 bubbles) ≈ 6 + up to 7 retries.

## Cost / token estimate and extrapolation
- Rough tokens: ~1–1.5k per call → pilot ≈ **~50–60k tokens** total.
- Per **complete** chapter (both parts, ~33 bubbles, ~88 pages): ~13 calls, ~15–20k tokens.
- Remaining collection (268 chapters, complete): ~268 × 13 ≈ **~3,500 calls**,
  ~268 × 18k ≈ **~5M tokens**.
- Time (local OCR+render dominates): ~5 min/complete-chapter → **~20–22 hours** wall-clock.
- Money: $0 within Gemini free tier; at typical flash-lite rates ~5M tokens is roughly
  **single-digit dollars or less** — an estimate only. No paid tier enabled.

## Key correctness finding
`tmanga parse --url` fetches **part 1 only** (`(1/2)`). The pilot's 72–75 are therefore
**incomplete halves**. Chapter 71 was redone from both parts (88 pages) — the correct pattern.
Bulk execution must fetch `0_{N+1}.html` + `0_{N+1}_2.html` and concatenate before OCR.

## Conclusion
The pipeline scales (batches run unattended, resume-safe, 0 errors), but **automatic output is a
draft**: expect 20–40% text-fit misses and untranslated dark bubbles. For "ready" chapters a
curated manifest (like chapter 70) is required, or a pipeline fix for fit/dark-bubble rendering.
Bulk run of 268 chapters is **not started** — it needs owner budget approval (~20h / ~3.5k calls).
