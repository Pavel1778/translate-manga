# Batch execution plan — full collection (all 268 chapters)

Branch `release/v1.6.1-quality-closure`. Nothing pushed. No paid API.

## Scope
- **All 268 available chapters** from `translate-all/DISCOVERED_CHAPTERS.json`:
  1–271 **minus gaps 200, 201, 233** (272+ = 404). Not a range — the full present set,
  including 1–68 and 76–271.
- **Recovery (both parts, rebuilt):** 69, 72, 73, 74, 75 are force-rebuilt; 72 already validated
  (both parts → 92 pages, PDF 92, 42/42 translated, cjk=0, `needs_manual_review`).
- **Preserved:** 70 = `ready` (curated). 71 = complete both parts (88 pages), `needs_manual_review`.

## Orchestrator — `scripts/dev-env/batch_translate.py`
Per chapter:
1. fetch **both parts** `0_{N+1}.html` + `0_{N+1}_2.html` (isolated `--profile`, no cache collision);
2. concatenate part1 then part2, renumber `001..`, write `original/manifest.json` (SHA256);
3. run pipeline (`chapter69_pipeline`, OCR chi_sim → Gemini free tier → clean → typeset → QA → export);
4. normalize output names, verify **PDF page count == rendered pages**;
5. compute **honest status** and checkpoint (`translate-all/CHAPTER_STATUS.json` + `BATCH_QUEUE.log`).

Status rules (never faked):
- `ready` — pages==pdf, bubbles==translated, fit misses==0, cleaned==bubbles, damage==0,
  erasedInk==0, missingGlyphs==0, `untranslatedCjk==0`.
- `needs_manual_review` — complete + all transcribed + translation + 0 damage, but some fit/clean gaps
  or dark bubbles keep original.
- `incomplete` — page count off or untranslated/failed parts.
- `deferred_model` — quota/429 hit; retried on a later pass.
- `failed` — download/pipeline error; queue continues.

Reliability: resume (skip `ready`/`needs_manual_review` with existing PDF), per-chapter checkpoint,
per-chapter logs (`/tmp/q_pipe_Глава_N.log`), one bad chapter never stops the queue, transient
download retries inside `tmanga`, quota → defer + continue.

## Model route (see `MODEL_ROUTE.md`)
Gemini `gemini-flash-lite-latest`, free tier, `GEMINI_API_KEY`. OpenHands Cloud is the execution
env, **not** a wired translation model. **No paid API/model/fallback.**

## Time / quota (honest)
- ~5 min per complete chapter locally (OCR+render dominate); translation is quota-bound.
- Full 268 chapters ≈ **20+ hours** of wall-clock, longer if the free tier rate-limits
  (deferred chapters extend the run). Not a guaranteed single-session completion.
- $0 in free tier.

## Commands
```bash
# build once
cd src-tauri && cargo build --locked --bin tmanga --example chapter69_pipeline
# full queue (all present chapters; force-recover the broken ones)
python3 scripts/dev-env/batch_translate.py --chapters all --force "69,73,74,75"
# resume after interruption (same command; completed chapters are skipped)
python3 scripts/dev-env/batch_translate.py --chapters all --force "69,73,74,75"
# refresh discovery + index after batches
python3 scripts/dev-env/discover_twmanga.py shaoshuaimeitianduzaichicu-bianyuewenhua 380 translate-all/DISCOVERED_CHAPTERS.json
```

## Priority (owner)
1. no residual Chinese in final pages; 2. Russian in place; 3. all pages; then art-safety/readability;
   then ideal placement / literary polish. Auto output is at least "Chinese removed + Russian in
   place where it fits"; dark/fit residuals are `needs_manual_review`, never silently dropped.
