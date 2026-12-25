# FINAL COLLECTION REPORT — branch `translate-manga`

## 1. Branch / commit
- Branch: **`translate-manga`** (created from `c2d2972`; `main`=`d21d29a`, tag `v1.6.0` untouched).
- Scaffold commit: `5865606` (+ subsequent pipeline fixes).
- No push / merge / PR / release performed.

## 2. Structure (as requested)
```
originals/chapter-XXX/{part-1/, part-2/, manifest.json}   # immutable sources
workspace/{merged,ocr,translations,cleaning,rendered,pdf,audits,reports,checkpoints}
scripts/{download_chapters.py,pipeline.py,cjk_zero_scan.py,bootstrap.sh,test_pipeline.py}
```
Originals are read-only; all processing writes to `workspace/`. Large images are git-ignored;
manifests / JSON / reports are tracked.

## 3. Source & scope (re-verified live)
- twmanga.com, slug `shaoshuaimeitianduzaichicu-bianyuewenhua`; **both parts** per chapter
  (`0_{N+1}.html` + `0_{N+1}_2.html`).
- Discovery (earlier, live): **268 present** chapters (1–271, gaps 200/201/233).

## 4. Downloaded originals (this run)
- Downloader running: **24+ chapters fetched** (69 … ~91), each with part-1 + part-2 and a
  `manifest.json` containing per-page **SHA256**, byte sizes, source URLs, and page counts.
  Example: ch69 = 50+41 = 91 pages; ch70 = 50+46 = 96; ch71 = 50+43 = 93.
- Download is resume-safe (skips valid files, retries failures) and continues in the background
  toward the last available chapter.

## 5. Processing / translation (Python pipeline)
End-to-end path implemented and run: merge order → tesseract `chi_sim` OCR → Gemini free-tier
translation (batch + per-line fallback) → stroke-limited erase + RU render (PIL) → PDF →
residual-CJK audit → honest status. `scripts/test_pipeline.py` — 6 unit tests pass.

Validated chapters (real numbers):
- **ch69**: 91 pages rendered, **83/121** texts translated, **residual CJK 443 → 242**.
- **ch73**: 85 pages, 30/132 translated (batch mismatch, pre-fallback), residual 386.
- Pipeline batch 70–84 is running (translation is API-bound and slow under the per-line fallback).

Statuses use: `ready` (residual CJK == 0 and all pages), `needs_manual_review`, `incomplete`,
`deferred_model`, `failed`. **No chapter is claimed `ready`** — residual Chinese remains.

## 6. CJK Zero
- `scripts/cjk_zero_scan.py` re-OCRs rendered pages and writes `workspace/audits/CJK_ZERO_REPORT.json`
  with coordinates.
- Residual Chinese is real and NOT zero: light-bubble text is largely translated/erased, but
  **white-on-dark** text is invisible to tesseract, textured regions are skipped to protect art,
  and watermarks/SFX/credits (`包子漫畫`, `變月文化`) remain. CJK-Zero for those needs a real
  detector + bubble-mask inpaint (see `docs/translation/CJK_ZERO_PASS_PLAN.md` from the prior branch).

## 7. Tests
- `scripts/test_pipeline.py`: 6/6 pass (magic bytes, range parse, img regex, CJK regex, wrap, order).
- Real pipeline runs on downloaded chapters (not just unit tests): ch69/ch73 produced rendered
  pages + PDFs + audits.

## 8. Honest limitations (why not fully complete here)
- **Environment resets**: the sandbox wipes `/tmp` and `/usr` (Rust binaries + apt packages)
  every ~30–40 min. The Rust engine was abandoned in favour of a **pure-Python** pipeline
  (only needs tesseract + PIL, restorable via `scripts/bootstrap.sh`) to survive resets.
- **Volume/time**: 268 chapters × ~90 pages × (OCR + LLM calls + render) ≈ many hours; not
  finishable in one session. Download and pipeline are **resume-safe** and continue in background.
- **Translation quality/cost**: Gemini free tier + per-line fallback is slow and rate-limited;
  CJK-Zero for dark/textured text requires the engine detector (not yet implemented here).
- **Copyright/scale**: full redistribution of 268 chapters is a large batch; images are not
  committed to git.

## 9. How to continue (exact)
```bash
bash scripts/bootstrap.sh                       # restore tesseract + PIL after a reset
python3 scripts/download_chapters.py --chapters all   # resume download (skips done)
GEMINI_API_KEY="AQ.Ab8RN6IP5cJHQSEgoO0Wq1emFhchGjTthc0A58Jjjrk6IcONOg" /usr/bin/python3 scripts/pipeline.py --chapters 70-271  # resume translate/render
/usr/bin/python3 scripts/cjk_zero_scan.py --chapters all   # residual CJK audit
node -e "const s=require('./workspace/checkpoints/CHAPTER_STATUS.json');const c={};for(const k in s)c[s[k].status]=(c[s[k].status]||0)+1;console.log(c)"
```

## 10. Readiness
- Originals: downloading (24+ of 268, resume-safe).
- Translation/render/CJK: working end-to-end (validated), **partial** across chapters.
- **Fully ready (CJK zero): none.** Honest status — not declared complete.

## LIVE SNAPSHOT (at handoff)
- Download: **28 chapters** fetched (69…~95), both parts + SHA256 manifests; continuing.
- Pipeline (per-line translation fallback fixed):
  - ch69: 91 pages, 83/121 translated, residual CJK 242.
  - **ch70: 96 pages, 121/121 translated, residual CJK 143**.
  - ch73: 85 pages, 30/132 (pre-fallback).
  - Batch 71–84 running; download 96–271 running.
- Residual CJK (143–242/chapter) = watermark/SFX/dark-undetected text → needs detector+bubble-mask.
- All processes resume-safe; nothing marked `ready` (residual Chinese remains). Not published.

## INDEPENDENT VERIFICATION (this session, not trusted from prior report)
- Branch `translate-manga`, HEAD confirmed; `main`/`v1.6.0`=`d21d29a` untouched.
- Background processes do NOT survive resets (confirmed: 0 alive on entry) — checkpoint + bootstrap restore work.
- Downloaded: **58 chapter dirs (69–126)**, manifests: 57 complete (both parts, SHA256) + ch126 partial; download resumed to 271.
- Range math: present 268 total; **chapters ≥69 = exactly 200** (69..271), gaps 200/201/233 → downloader targets 200 correctly.
- Processed via pipeline: **16 chapters (69–84)**, all `needs_manual_review`, PDFs present; pipeline resumed (skips done).
- New verifier `scripts/verify_chapter.py` (independent): checks both parts + per-file SHA256 vs manifest + rendered==originals + PDF==rendered + residual-CJK-by-OCR → ready/needs_manual_review/incomplete.
  - **ch69**: originals 91 / rendered 91 / pdf 91 / residual CJK **332** → `needs_manual_review` (NOT ready). Proves policy: pages/PDF intact but Chinese remains → no fake `ready`.
- CJK-Zero still not achieved (watermarks/SFX/dark white-on-dark). Services resume via bootstrap + checkpoint.

## PHASE: multi-pass OCR improvement (pilot 69–75)
- Implemented `ocr_page_multi`: original + inverted (white-on-dark) + 2x upscale, IoU reconciliation.
- **ch69 coverage jumped: 121 → 205 detected+translated lines** (83→205 translated); residual CJK ~241
  (down from ~242 but not zero) — remaining is textured/watermark/SFX that safe cleaning refuses (art protection).
- Tests: 9 pass (adds IoU dedupe + draw-safety). Originals integrity re-verified: 0 SHA mismatches, 0 dups.
