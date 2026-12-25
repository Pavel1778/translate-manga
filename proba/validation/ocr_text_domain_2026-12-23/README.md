# OCR evaluation on chapter 70 (merged branch, 2026-12-23)

Fresh run of the production pipeline (`tmanga run`) on the 85-page chapter 70
source, then `scripts/dev-env/eval_chapter_ocr.py` in both domains.

Conditions:

- Tesseract 5.5, `chi_sim`, `parallel = true`, debug build;
- job: `stitch = {}` (smart crop applied to 8 pages), `detect = { mode = "auto",
  language = "chi_sim" }`, `ocr = { lang = "chi_sim", parallel = true }`;
- manifest: `proba/report/manifest.json` — 23 human-checked text boxes, a
  **partial** annotation; unmatched detections are not proven false positives;
- detect: 315 blocks; OCR: 79 blocks with text, 18 empty, 218 fragments.

Results:

| Domain | Detections | recall@0.3 | recall@0.5 | recall@0.75 | matched | CER |
|---|---|---|---|---|---|---|
| bubble boxes | 315 | 0.696 | 0.174 | 0.000 | 4 | 0.109 |
| text boxes (`textBox`) | 79 | 0.696 | 0.435 | 0.304 | 10 | 0.211 |

The text-tight box domain roughly doubles matching at IoU 0.5 and makes IoU 0.75
possible at all; recognition CER is measured on 10 matched replies (0.211) and
on 4 bubble-domain replies (0.109), so the two CER values are not comparable
one-to-one.

The numbers differ from `proba/validation/ocr_text_domain/metrics_*.json`
(production branch) because this run applied smart crop to 8 pages and used a
fresh detection pass; both runs are kept.
