# Quality recovery report — chapters 69, 70, 71

Branch `release/v1.6.1-quality-closure`. Date 2026-12-23. Nothing pushed.

## Chapter 70 — preserved (reference quality)
- Untouched: 85 pages, curated manifest **23/23**, text fit 23/23, 0 missing glyphs,
  visual QA 0 damage. **Status: ready.** Compatible with the shared glossary (names unchanged).

## Chapter 71 — redone as a COMPLETE chapter (both parts), auto quality
- Re-acquired both parts (`0_72.html` + `0_72_2.html`) → 88 pages (47+41) in order.
- Re-ran pipeline: **33 bubbles (4 cross-page), 33/33 translated, 0 API errors**,
  text fit **23/33** (10 misses), cleaned **29/33**, **visual QA 88 pages / 0 damage /
  0 erased ink outside lettering**.
- **Not "ready":** 10 replies did not fit (long Russian in small bubbles → `fits=false`,
  not overflow); ~4 bubbles not repainted (dark/textured → original Chinese kept);
  OCR rejected 78 small regions (possible missed dialogue); cover page may still get a stray
  small detection. These need a curated manifest or a renderer fix → `needs_manual_review`.
- Page 45 (dark spiky bubble) still shows Chinese — the cleaner cannot safely repaint dark
  bubbles without damaging art; kept as original and flagged (not silently altered).

## Chapter 69 — partial recovery (honest limits)
- Downloaded originals from `0_70.html` → **48 pages (part 1 only)**. Part 2
  (`0_70_2.html`, ~41 pages) was **not** fetched this pass → full ch69 originals are incomplete.
- Existing 82-page render (auto 24/28) was **not overwritten** (no regression). It was **not
  re-curated**: a proper fix of the 4 problem regions needs the full original set (both parts)
  plus manual curation. **Status: needs_manual_review / partial.**

## Chapters 72–75 — incomplete halves
- Acquired via `--url` → **part 1/2 only** (47–50 pages each). Translated (e.g. 72: 27/27,
  73: 25/25, 74: 19/19, 75: 17/17) but **incomplete** (part 2 missing). **Status: incomplete.**

## What could not be achieved automatically (and why)
- Reaching chapter-70 quality requires a **curated manifest per chapter** (human-checked text
  + boxes). Automatic OCR + fit is bounded: ~30–40% fit misses, dark bubbles untranslated.
- Full chapter acquisition needs **both parts**; the orchestrator still fetches one part per
  `--url` call (top follow-up: fetch `0_{N+1}.html` + `0_{N+1}_2.html`, concat, then pipeline).
- No pipeline algorithm was weakened or faked to raise metrics; statuses reflect real output.
