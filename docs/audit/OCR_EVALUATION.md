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
