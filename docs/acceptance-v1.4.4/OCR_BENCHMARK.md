# OCR benchmark — v1.4.4

Real chapter-69 crops and the repository vertical fixtures. Reference strings were
transcribed after viewing the original images. CER = Levenshtein over
whitespace-stripped text / reference length.

## Baseline carried from v1.4.3 (Tesseract 5.5.0 `chi_auto`)

| Case | chi_sim | chi_auto |
| --- | ---: | ---: |
| Traditional title (page 001) | 1.107 | 0.393 |
| Simplified bubble (page 006) | 0.167 | 0.167 |
| Simplified credits (page 003) | 0.000 | 0.000 |
| Vertical Japanese fixture | 0.000 | 0.000 |

## v1.4.4: additional engines and model sets

### RapidOCR (`rapidocr-onnxruntime`, PP-OCR ch+en, CPU)

Installed in a temporary venv and run on the same material.

| Input | RapidOCR output | CER |
| --- | --- | ---: |
| Full page 001 title | `本漫畫由包子漫畫收集整理，更多免费漫画搜索「包子漫蛊」` | 0.143 |
| Small outlined caption (`抬头`) | *(no text)* | 1.000 |
| Vertical Japanese fixture | *(no text)* | 1.000 |

RapidOCR handles the full-page traditional title better than its v1.4.3 crop run,
but it still drops/reshapes `畫→蛊`, finds nothing in the small outlined
caption, and has no vertical-Japanese model in the default bundle. It adds an
ONNX/Python runtime and ~100 MB of models. **Not integrated**: it does not solve
the cases the project needs and would make the installer impractical.

### Tesseract `tessdata_best` (optional model set)

Measured with the same Tesseract 5.5.0 binary and `--tessdata-dir`:

| Case | `tessdata_fast` (system) | `tessdata_best` | CER fast → best |
| --- | --- | --- | ---: |
| Traditional title, `chi_tra`, PSM 6 | `EE計本漫畫由包子漫畫收集整理, 更多免費漫畫請搜索「包子漫畫` | `N本漫畫由包子漫畫收集整理, 更多免費漫畫請搜索「包子漫畫1` | 0.179 → **0.107** |
| Simplified bubble, `chi_sim` | `有没有受伤?` | `有 没有受伤 ?` | 0.167 → 0.167 |
| Simplified credits, `chi_sim` | `爱奇艺漫画 爱奇艺文学联合出品` | `爱 奇 艺 漫画 爱 奇 艺 文 学 联合 出 品` | 0.000 → 0.000 |
| Outlined caption, `chi_sim` | `格\|头，` | `者\| 头 ，` | no improvement |

`tessdata_best` improves the traditional title (~40 % lower CER) but only adds
spaces elsewhere and does not fix the outlined caption. It is documented as an
optional manual upgrade, not shipped as the default.

## Small outlined caption (page 004, `抬头`)

This is the clearest remaining decorative case. The current app output is
`格 / 头` (confidence 45.2) instead of `抬头`. Tesseract keeps the caption but
misreads the outlined first glyph. A 4× binary preprocessing variant was tried
and produced `抬` in one pass, but the selector still chose the horizontal
`格头` read; the variant was removed rather than keeping an unproven slowdown.
The fixture is kept as an ignored test (`ocr_region_reads_outlined_caption`).

**Status: PARTIAL / OPEN.** Decorative/outline glyphs are not solved in v1.4.4.
A justified future fix would be an optional Rust ONNX backend with a dedicated
CJK recognition model, separate SHA256-verified download and user selection.
