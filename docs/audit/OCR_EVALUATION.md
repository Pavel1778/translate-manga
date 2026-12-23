# OCR evaluation methodology

## Why the earlier IoU numbers were misleading

The 23-bubble manifest annotates **text blocks**. `vision::detect_bubbles`
returns **bubble regions** (white balloon including its padding and outline).
Comparing the two by IoU is comparing different objects, so low IoU does not by
itself prove a bad detector.

Measured on chapter 70 (`bubbleBoxes` = detector output):

| Boxes | recall@0.3 | recall@0.5 | recall@0.75 |
| --- | --- | --- | --- |
| bubble boxes | 0.739 | 0.217 | 0.000 |

Example of the mismatch (`ch70-01`, page 11):

```
GT text box  (425, 390, 300, 145)
detector box (362, 302, 394, 183)   IoU 0.327
```

The detector box is larger and shifted up/left: the text sits in the lower part
of the balloon. Shrinking the detector box to the dark ink inside it does **not**
help (`scripts/dev-env/detection_geometry_probe.py`): the outline touches the
box edges, so the ink bbox equals the box.

## Correct methodology

1. Detection is evaluated in the **bubble** domain: a separate bubble annotation
   is required. Until then, detection recall is only “did we cover the text
   area”, not “did we find the balloon”.
2. Recognition is evaluated per region against the annotated text, using the
   box the OCR engine itself reports.
3. The pipeline now emits `textBox` (union of the OCR lines) next to the block
   box, so the text-level comparison is possible:
   `eval_chapter_ocr.py --use-text-box`.
4. `textBox` measurement is **NOT RUN**: the sandbox lost the Rust toolchain
   before the binary could be rebuilt (see `FAILURE_LOG.md`).

## Metrics and their meaning

| Metric | Meaning | Status on chapter 70 |
| --- | --- | --- |
| recall@IoU (bubble) | share of annotated text areas covered | 0.739 / 0.217 / 0.000 |
| detection precision | share of detections that are real | **NOT MEASURED** (no exhaustive annotation) |
| CER (text) | edit distance on matched bubbles | 0.171 (n = 5) |
| empty OCR | detected bubble with no text | 19 of 313 |
| fragments | < 2 CJK glyphs, no punctuation | 216, mean confidence 30.9 |

## Rules

- Unmatched detections are reported as “unmatched”, never as proven false
  positives.
- Confidence is not correctness.
- Synthetic fixtures (block CER 0.010) measure recognition on a correct box, not
  chapter quality.
- CER is only compared between runs on the same annotation and the same pages.
- `chi_sim`/`jpn`/`kor` tokenisation differs; WER is not compared across
  languages.

## Measured: bubble domain vs text domain (db8f084)

Same run (85 pages, `crop=original`, `detect(auto)`, `chi_sim`), same manifest,
only the box set differs.

| Domain | boxes | recall@0.3 | recall@0.5 | recall@0.75 | CER (matched@0.5) |
| --- | --- | --- | --- | --- | --- |
| Bubble boxes (`detect_blocks.json`) | 313 | 0.739 | 0.217 | **0.000** | 0.171 (n=5) |
| Text boxes (`textBox`, 78 kept blocks) | 78 | 0.696 | 0.478 | **0.348** | 0.220 (n=11) |

Recall at IoU 0.75 rises from 0.000 to 0.348 and at 0.5 from 0.217 to 0.478, so a
large part of the earlier "detection is broken" reading was the domain mismatch:
the manifest annotates text, the detector returns balloons.

**Important caveat (the reviewer's point is accepted):** `textBox` is derived
from the OCR lines, so it is conditioned on recognition having succeeded and on
the CJK filter keeping the block. 78 blocks can only match 78 of 23 annotated
bubbles, and 12 of the annotated bubbles are still missed at 0.5. This table
measures *"is the text we read located on the annotated text"*, not independent
bubble detection.

Artifacts: `proba/validation/ocr_text_domain/metrics_{bubble,text}_domain.json`.

## Required next measurements (not done)

1. Hand-annotated **bubble** contours on a small sample -> independent bubble
   detection precision/recall/F1.
2. Hand-annotated **text** boxes (not OCR-derived) -> independent text detection.
3. Manual transcription for the same regions -> CER/WER not tied to OCR boxes.


## Text-domain measurement completed (merged branch, 2026-12-23)

The text-box measurement that was "NOT RUN" above was completed on the merged
branch with a fresh `tmanga run` on chapter 70 (Tesseract 5.5, `chi_sim`,
`stitch = {}` — smart crop applied to 8 pages):

| Domain | Detections | recall@0.3 | recall@0.5 | recall@0.75 | matched | CER |
|---|---|---|---|---|---|---|
| bubble boxes | 315 | 0.696 | 0.174 | 0.000 | 4 | 0.109 |
| text boxes | 79 | 0.696 | 0.435 | 0.304 | 10 | 0.211 |

The text-tight domain doubles matching at IoU 0.5 and makes IoU 0.75 possible;
it confirms the domain-mismatch diagnosis. The manifest is partial, so precision
against it is a lower bound and unmatched detections are not proven false
positives. Artifacts: `proba/validation/ocr_text_domain_2026-12-23/`.
