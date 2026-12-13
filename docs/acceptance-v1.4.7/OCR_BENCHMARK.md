# OCR benchmark — v1.4.7

Real chapter-69 crops and repository fixtures. References were transcribed from
the original images. CER = Levenshtein over whitespace-stripped text / reference
length. The benchmark is reproducible with:

```bash
python3 scripts/ocr_benchmark.py --dir docs/acceptance-v1.4.7/ocr-benchmark
```

`auto` mirrors the app: Simplified first; Traditional replaces it only when it
wins by 8+ confidence points and does not merely rewrite the same glyph count of
a readable Simplified column.

## Tesseract 5.5.0 LSTM

| Image | Mode | CER | Glyphs | Conf | Time |
| --- | --- | ---: | ---: | ---: | ---: |
| title_traditional.png | sim | 1.107 | 31 | 38.4 | 1063 ms |
| title_traditional.png | tra | 0.393 | 34 | 80.2 | 1241 ms |
| title_traditional.png | **auto** | **0.393** | 34 | 80.2 | 1005 ms |
| title_traditional.png | auto+prep | 0.607 | 40 | 69.2 | 1138 ms |
| bubble_simplified.png | sim | 0.167 | 6 | 94.9 | 654 ms |
| bubble_simplified.png | **auto** | **0.167** | 6 | 94.9 | 740 ms |
| credits_simplified.png | sim | 0.000 | 14 | 85.8 | 795 ms |
| credits_simplified.png | **auto** | **0.000** | 14 | 85.8 | 778 ms |
| vertical_japanese.png | **auto** | **0.000** | 5 | 92.9 | 136 ms |
| vertical_chinese.png | sim | 0.000 | 4 | 59.2 | 129 ms |
| vertical_chinese.png | tra | 0.250 | 4 | 96.5 | 131 ms |
| vertical_chinese.png | **auto** | **0.000** | 4 | 59.2 | 131 ms |
| outlined_vertical_caption.png | sim | 0.500 | 3 | 11.8 | 127 ms |
| outlined_vertical_caption.png | **auto** | **0.500** | 3 | 11.8 | 128 ms |

### What changed in v1.4.7

1. **Punctuation is no longer counted as recognized content.** A noisy
   `格 | 头 ，` read used to beat a clean shorter read because it contained four
   non-whitespace characters. `weighted_score` now counts only alphanumeric/CJK
   glyphs and multiplies by the real-glyph share, so punctuation clutter cannot
   inflate a candidate.
2. **Vertical Simplified is not rewritten as Traditional.** The vertical
   Traditional model reports 96.5 % confidence on `中國文字` while the Simplified
   model reports 59.2 % on the correct `中国文字`. The script picker now keeps a
   readable Simplified read when both reads have the same glyph count. Before the
   fix `auto` produced CER 0.250; after it produces **0.000**.
3. **Outlined caption remains open.** Raw `chi_sim_vert` reads `7 抬头` (CER 0.5,
   one noise glyph), but the app's variant/scoring pipeline selects a different
   noisy read (`襄记 / 把六`) and still does not produce `抬头`. The test is kept
   as evidence and the issue stays OPEN.

## Engine audit (carried from v1.4.5, unchanged)

- **RapidOCR** full-page title: CER 0.143, but `畫→蛊`, no vertical Japanese,
  no outlined caption. +100 MB models/ONNX runtime.
- **Tesseract `tessdata_best`**: traditional title CER 0.179→0.107, but only
  spaces added on simplified lines and no outlined-caption fix.
- Neither is integrated: no objective improvement on the problem cases at
  acceptable packaging cost. See `docs/acceptance-v1.4.5/OCR_BENCHMARK.md`.

## Limits

- Six crops are a regression smoke set, not a corpus.
- Confidence is not correctness (the traditional vertical model is more confident
  on a simplified source).
- Decorative/outline glyphs remain model-limited.
