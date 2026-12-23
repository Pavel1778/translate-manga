# Batch execution plan — remaining chapters

Branch `release/v1.6.1-quality-closure`. Nothing pushed/published.

## Real inventory (from discovery)
- Authoritative list: `translate-all/DISCOVERED_CHAPTERS.json` — **268 present** chapters
  (1–271, gaps 200/201/233; 272–380 = 404).
- Processed so far: **69, 70, 71, 72, 73, 74, 75** (see index). Remaining: **~261** chapters.

## Orchestrator
`scripts/dev-env/batch_translate.sh` (reference; the run used `/tmp/batch2.sh`). Per chapter:
1. `tmanga parse --url .../0_{N+1}.html --out translate-all/Глава_${N}/original
   --profile .twmanga-profile/Глава_${N} --headless` (isolated profile → no cache collision);
2. move `Глава_0/*` up; record page count;
3. `chapter69_pipeline` (OCR chi_sim → Gemini → clean → typeset → QA → export);
4. normalize hardcoded names (`Глава_70.pdf` → `Глава_${N}.pdf`), drop `.zpproj` dir;
5. append a JSON line to `BATCH_STATUS.jsonl`.

Properties: **resume** (skips a chapter whose `Глава_${N}.pdf` exists), **checkpoint per
chapter** (`BATCH_STATUS.jsonl` + per-chapter `/tmp/batch_${N}.log`), no duplicate requests,
per-chapter isolation, graceful API errors (pipeline records `translation.errors`, keeps going).

## Cost / time model (measured on 72–75)
Per chapter (47–50 pages):
- local OCR + render: ~2.5–3 min CPU; 0 API.
- translation: **3 API calls** (batch=6, ~16 bubbles: 6+6+4), 0 errors observed.
- estimate ~0.8–1.2k tokens/call → **~3–4k tokens/chapter**.

Whole remaining collection (~261 chapters):
- **calls:** ≈ 261 × 3 ≈ **~780 API calls**.
- **tokens:** ≈ 261 × 3.5k ≈ **~0.9M tokens**.
- **compute time (local):** ≈ 261 × 2.8 min ≈ **~12 hours** wall-clock on this VM.
- **money (Gemini flash-lite free tier):** $0 within free quota; if it were billed at typical
  flash-lite rates the ~0.9M tokens is on the order of **< $1–2**, but this is an estimate.
- No paid fallback is used. If the free quota is hit, the run pauses (chapters stay queued).

## Recommended execution
- Run **in batches of ~20 chapters** with the orchestrator; after each batch re-run
  `discover_twmanga.py` (catch new/removed chapters) and regenerate the index.
- Chapters that end `needs_manual_review` (dark/textured bubbles, fit misses) are not `ready`.
- To reach chapter-70 quality on any chapter, build a curated manifest (skill `skill-translate`).

## Command to continue (exact)
```bash
cd src-tauri && cargo build --locked --bin tmanga --example chapter69_pipeline
# edit scripts/dev-env/batch_translate.sh CH_LIST to the next range, then:
bash scripts/dev-env/batch_translate.sh
python3 scripts/dev-env/discover_twmanga.py shaoshuaimeitianduzaichicu-bianyuewenhua 380 \
        translate-all/DISCOVERED_CHAPTERS.json
```

## Budget gate
Mass paid translation is **not** started. Only the free-tier pilot (71–75) was run. Proceed
beyond the pilot only with owner approval for the ~12h / ~780-call run.
