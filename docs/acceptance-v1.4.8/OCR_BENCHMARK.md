# OCR benchmark — v1.4.8

Real chapter-69 crops + repository fixtures. References were verified visually.
CER = Levenshtein over whitespace-stripped text / reference length.

Command:

```bash
python3 scripts/ocr_benchmark.py --dir docs/acceptance-v1.4.8/ocr-benchmark
```

`auto` mirrors the app script selection (Simplified first, Traditional only when
it wins by 8+ points and does not rewrite a readable Simplified column).

## Tesseract 5.5.0 results

| Image | Mode | CER | Glyphs | Conf | ms |
| --- | --- | ---: | ---: | ---: | ---: |
| title_traditional | sim | 1.107 | 31 | 38.4 | 1174 |
| title_traditional | tra | 0.393 | 34 | 80.2 | 1009 |
| title_traditional | auto | 0.393 | 34 | 80.2 | 8743* |
| title_traditional | auto+prep | 0.607 | 40 | 69.2 | 1533 |
| bubble_simplified | sim | 0.167 | 6 | 94.9 | 642 |
| bubble_simplified | auto | 0.167 | 6 | 94.9 | 646 |
| credits_simplified | sim | 0.000 | 14 | 85.8 | 784 |
| credits_simplified | auto | 0.000 | 14 | 85.8 | 809 |
| vertical_japanese | auto | 0.000 | 5 | 92.9 | 128 |
| vertical_chinese | sim | 0.000 | 4 | 59.2 | 128 |
| vertical_chinese | tra | 0.250 | 4 | 96.5 | 130 |
| vertical_chinese | auto | 0.000 | 4 | 59.2 | 128 |
| outlined_vertical_caption | raw sim | 0.500 | 3 | 11.8 | 127 |
| outlined_vertical_caption | raw tra | 2.500 | 5 | 5.7 | 133 |
| chinese_horizontal | auto | 0.000 | 10 | 95.0 | 1297 |
| japanese_horizontal | auto | 0.000 | 14 | 92.9 | 406 |
| korean_horizontal | auto | 0.000 | 12 | 94.8 | 227 |
| russian_horizontal | auto | 0.158 | 19 | 94.5 | 164 |
| english_horizontal | auto | 0.038 | 25 | 95.8 | 361 |

\* The 8.7 s outlier is a cold model-load in this container; warm runs are ~1 s.
Timings vary with CPU load and are not used to claim quality.

The Russian CER 0.158 is a Latin/Cyrillic glyph confusion in `OCR` (Latin
letters emitted in a Cyrillic word); English 0.038 is a missing final period.

## v1.4.7 → v1.4.8: the outlined caption

| Pipeline | Output | CER | Confidence |
| --- | --- | ---: | ---: |
| v1.4.7 app | `襄记 / 把六` (upscaled variant) | 1.000 | ~17.5 |
| v1.4.7 other variants | `格 / 头` | 0.500 | 45.2 |
| **v1.4.8 app** | **`抬头`** | **0.000** | **23.7** |

Root cause found by instrumenting every variant/PSM attempt:

- original `chi_sim_vert` PSM 5 read `7\n抬头` (noise `7` confidence 0);
- 2× upscaled `chi_sim_vert` invented `襄记\n把六` with higher weighted score;
- horizontal models read `格 | 头 ，` / `始 說`.

v1.4.8 changes:

1. zero-confidence **non-CJK** single-glyph words are dropped during TSV
   assembly (the `7` goes away, a real `国` is kept);
2. narrow tall columns (≤120×320) run the vertical model only and use only the
   original/contrast image, so upscale/binarize cannot invent glyphs; horizontal
   remains a fallback when no vertical model is installed.

All other benchmark CER values are unchanged versus v1.4.7. No regression on
simplified/traditional horizontal, vertical Chinese, vertical Japanese, Korean,
Russian or English fixtures.
