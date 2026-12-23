# OCR validation report — chapter 70 baseline (2026-12-22)

Engine: Tesseract 5.5.0, language `chi_sim`. Pipeline: `stitch(crop=original)
-> detect(auto, chi_sim) -> ocr(chi_sim, parallel, reuse_duplicates,
fallback=false)`. No typeset, no export. 85 pages / 151–178 s (debug build).

Ground truth: `proba/report/manifest.json`, **23 hand-verified bubbles**. This
is a *partial* annotation: unmatched detections are not proven false positives,
and precision against it is only a lower bound. The manifest pages are 1-based
(detected automatically by the evaluator).

Artifacts (reproducible):

```
proba/validation/ocr_baseline/metrics.json
proba/validation/ocr_baseline/detections.json
proba/validation/ocr_baseline/fragments_summary.json
python3 scripts/dev-env/eval_chapter_ocr.py \
  --source proba/original/Глава_70 --run <run-dir> \
  --manifest proba/report/manifest.json --out <out-dir>
```

## Detection vs the annotated bubbles

| IoU | TP | FN | recall | unmatched detections |
| --- | --- | --- | --- | --- |
| 0.30 | 17 | 6 | **0.739** | 79 |
| 0.50 | 5 | 18 | **0.217** | 91 |
| 0.75 | 0 | 23 | **0.000** | 96 |

The detector finds the *vicinity* of 17 of 23 annotated bubbles, but its boxes
are systematically imprecise: only 5 pass IoU 0.5 and none pass 0.75. This is
the measured reason for the low OCR confidence and the many fragments — the
crop handed to Tesseract usually contains the wrong area.

Detection precision is **NOT MEASURED**: the manifest covers 23 bubbles while
the detector returns 313 regions, and there is no exhaustive annotation to
decide which of the remaining 290 are false.

## Recognition on matched bubbles (IoU 0.5)

| Metric | Value |
| --- | --- |
| Matched bubbles | 5 |
| CER | **0.171** |
| Exact matches | 1 of 5 |
| Empty after OCR | 0 of 5 |
| Survived the CJK filter | 5 of 5 |

Per-bubble detail (truth → OCR):

- `凌家确实不是我们能高攀得上的，你…` → `凌家确实不是 我们能高驳得 上的，你也得` (CER 0.04)
- `怎么办，已经过了门禁时间。` → `乓双耸，已 经过了门禁 时间。` (CER 0.23)
- `那不行！你的脚还受伤呢。` → `那不行 ! 你 的脚还受伤 了昵 zs` (CER 0.42)
- `你要干什么！` → `你要干 什么 !` (CER 0.17)
- `谢谢……` → `谢谢 ……` (CER 0.00)

Note the difference from the synthetic ground truth (block CER 0.010): with a
*correct* box Tesseract reads Chinese well; with the detector's box it does not.
Recognition quality cannot be assessed on this chapter until detection boxes are
better.

## Filtering A/B (same run, offline comparison)

| | raw OCR blocks | after CJK-fragment rule |
| --- | --- | --- |
| Total regions with text | 313 | 78 kept + 216 fragments + 19 empty |
| Annotated bubbles covered (IoU ≥ 0.3) | 17 | 15 (before this change) → **fragments retained, so 17 remain reachable** |
| Annotated bubbles lost | — | 1 (`ch70-15 来，踩上去。`, OCR read `H 士`) |

Before this change the single-glyph rule **deleted** that region silently. It is
now kept as a fragment with its box, text and confidence (48.4) in
`ocr_fragments.json` and counted in `qa.json` (`ocr_fragments`, plus a problem
entry). Fragments are never translated and never lettered, so they cannot
pollute the output — but they are no longer invisible.

The rule itself is still coarse (<2 CJK glyphs without punctuation). It removed
216 regions whose mean confidence is 30.9 and whose samples are noise
(`区`, `NS`, `WA 帮 / 9 4`, `|\n2`). A confidence- and context-aware classifier is
required before this can be called correct; the current behaviour is documented,
not hidden.

## Fallback A/B — NOT RUN

The `page_pass` fallback (`detect_bubbles` + block OCR when the page pass finds
fewer than two regions) is only active when `detect` is not in the job. Both
runs here used `detect(auto)`, so the fallback was inert and cannot be judged
from them. The flag exists (`[steps.ocr] fallback = true|false`); the A/B run
(`stitch -> ocr` with and without it) was not executed in this cycle.

## What this proves and what it does not

- Proves: detection box quality is the bottleneck; recognition on correct boxes
  is good; the filter no longer hides a lost annotated bubble.
- Does not prove: detection precision or chapter-level recall (needs exhaustive
  annotation); fallback benefit; behaviour on Japanese/Korean.

## Status

| Item | Status |
| --- | --- |
| Ground truth verified (23 bubbles, 1-based pages) | `VERIFIED WITH LIMITATIONS` |
| IoU evaluation (0.3/0.5/0.75) | `VERIFIED` |
| Detection recall | `VERIFIED` (0.739 / 0.217 / 0.000) |
| Detection precision | `NOT MEASURED` |
| CER on matched bubbles | `VERIFIED` (0.171, n=5) |
| Baseline `crop=original` | `VERIFIED` |
| Filtering A/B | `VERIFIED WITH LIMITATIONS` (offline, same run) |
| Fallback A/B | `NOT RUN` |
