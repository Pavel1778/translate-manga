# OCR benchmark — v1.4.3

Reproducible comparison on real chapter-69 crops. Reference strings were
transcribed after viewing the original images; confidence is reported but is not
treated as proof of correctness.

Run:

```bash
python3 scripts/ocr_benchmark.py --dir docs/acceptance-v1.4.3/ocr-benchmark
```

CER = Levenshtein distance over whitespace-stripped text / reference length.
`auto` mirrors the app: Simplified first, Traditional replaces it only when it is
at least 8 confidence points better; a Simplified read at 90+ skips the
Traditional pass.

## Tesseract 5.5.0 (LSTM)

| image | mode | CER | chars | conf | ms |
| --- | --- | ---: | ---: | ---: | ---: |
| title_traditional.png | sim | 1.107 | 31 | 38.4 | 1040 |
| title_traditional.png | tra | 0.393 | 34 | 80.2 | 1063 |
| title_traditional.png | **auto** | **0.393** | 34 | 80.2 | 1040 |
| title_traditional.png | auto+prep | 0.607 | 40 | 69.2 | 1125 |
| bubble_simplified.png | sim | 0.167 | 6 | 94.9 | 683 |
| bubble_simplified.png | tra | 0.500 | 6 | 95.1 | 669 |
| bubble_simplified.png | **auto** | **0.167** | 6 | 94.9 | 666 |
| bubble_simplified.png | auto+prep | 0.167 | 6 | 94.9 | 659 |
| credits_simplified.png | sim | 0.000 | 14 | 85.8 | 816 |
| credits_simplified.png | tra | 0.500 | 14 | 87.0 | 816 |
| credits_simplified.png | **auto** | **0.000** | 14 | 85.8 | 804 |
| credits_simplified.png | auto+prep | 0.000 | 14 | 85.8 | 1344 |
| vertical_japanese.png | sim (jpn_vert) | 0.000 | 5 | 92.9 | 128 |
| vertical_japanese.png | **auto** | **0.000** | 5 | 92.9 | 135 |

The confirmed bug (畫 → 书/另) is a script-model problem, not a preprocessing
problem. `chi_sim+eng` scores CER 1.107 on the traditional title line; the
guarded auto mode selects `chi_tra+eng` and reaches CER 0.393. The residual 0.393
is leading artwork noise and a trailing `1` instead of `」`, not wrong glyphs.
Simplified pages keep Simplified: the bubble and credits rows stay at their
`sim` CER. Aggressive preprocessing (`auto+prep`) does not help this title and
adds noise, so it is not used by default.

## RapidOCR (evaluated, not integrated)

`rapidocr-onnxruntime` (PP-OCR ch + en models, CPU) was installed in a temporary
venv and run on the same crops:

| image | RapidOCR output | CER |
| --- | --- | ---: |
| title_traditional.png | `本漫由包子漫收集整理，更多免漫画搜索「包子漫」` | 0.214 |
| bubble_simplified.png | `有没有受伤？` | 0.000 |
| credits_simplified.png | `爱奇艺漫画爱奇艺文学联合出品` | 0.000 |
| vertical_japanese.png | *(no text)* | 1.000 |

RapidOCR reads simplified horizontal text well and even beats Tesseract on the
noisy title crop, but it drops `畫` entirely, has no vertical-Japanese model in
the default bundle, and would add a Python/ONNX runtime plus ~100 MB of models
to the installer. It is therefore **not** shipped as a mandatory dependency.
A future optional backend would need a Rust ONNX runtime, separate model
download with SHA256 verification, and a user-selected install path.

## Limits

- Four crops are a smoke benchmark, not a corpus. They cover the reported
  regression (traditional title), a speech bubble, a mixed credits line and
  vertical Japanese.
- Confidence is not correctness: the Traditional model reports higher
  confidence on the simplified credits line (87.0 vs 85.8) while producing the
  wrong script. The confidence-gap rule exists because of this.
- Decorative/outlined glyphs remain model-limited; see Known Issues.
