# Baseline report (2026-12-22)

## Git

| Item | Value |
| --- | --- |
| Branch | `feat/smart-localization` |
| HEAD | `c9d69ba` (1 commit on `1807246`) |
| `main` / `origin/main` | `1807246` |
| `release/ml-ort` (PR #15, open) | `fe7d7de` (1 commit on `9bdd15a`) |
| Working tree | clean |
| `integration/universal-engine` / `1784fce` | **does not exist** locally, in `git ls-remote`, or via the GitHub API |

Work continues on `feat/manga-studio-production-engine`, created from `c9d69ba`.
Nothing was pushed, merged or deleted.

## Module integration before this pass

| Module | Implemented | Pipeline | Tauri | Frontend | Tested | Status |
| --- | --- | --- | --- | --- | --- | --- |
| `page_analysis` | yes | stitch | `analyze_pages`, `apply_smart_crops` | API only, no screen | 14 unit | integrated (no UI preview) |
| `vision` | yes | no | no | no | 6 unit | example only |
| `dialogue` | yes | no | no | no | 3 unit | example only |
| `translation` | yes | no | no | no | 7 unit | example only |
| `glossary` | yes | no | no | no | 4 unit | example only |
| `qa` | yes | no | no | no | 5 unit | example only |
| `cleaner` | yes | mask/inpaint | editor tools | yes | 12 unit | integrated |
| `ocr` | yes | ocr | chapter OCR | yes | unit + real | integrated |
| `render` | yes | typeset | canvas + export | yes | unit + real | integrated |

Consequence: the "Smart Localization Pipeline" existed as
`examples/chapter69_pipeline.rs`, not as a product feature. The GUI/CLI pipeline
(`Pipeline::run`, used by «Файл → Запустить pipeline…» and `tmanga run`) could
not translate at all (`translate` returned an error for every real provider) and
drew text over the original without cleaning it.

## Confirmed defects in the baseline

1. `qa.rs`: the `cleaning` score was `1 - rejected/regions`, so it was 1.0
   whenever the cleaner did not refuse. Regions erased and then restored from
   the original were counted as `cleaned: true`.
2. `qa.rs`: the `lettering` basis called skipped regions "overflowing".
3. `page_analysis`: duplicate detection used an 8x8 average hash plus a 32x32
   mean difference, so two pages with different text were marked duplicates.
4. `pipeline`: duplicate pages were re-OCR'd and re-translated; identical source
   lines could receive different translations.
5. `pipeline`: `detect` supported only `manual`; vision and reading order were
   unreachable.
6. `pipeline`: `translate` refused every provider except `none`.
7. `pipeline`: `typeset` drew the translation over the original text (residual
   CJK under Russian).
8. `pipeline`: no QA stage, no `qa.json`, no dialogue/translation artifacts.
9. `page_analysis`: crop had no stored coordinate transform.
10. Chapter 69 diagnostics (`proba/independent/report/ocr.json`) contain
    `rawRegions: 0`, `rejected: 0`, `pages: []`; the reported 105/44/61 numbers
    came from a cached earlier run (the report itself admits the quota reuse).

## Environment

Rust 1.100.1, Node 24, Tauri 2, 4 vCPU. Tauri system libraries and `cmake`
(needed by `sentencepiece-sys`) were installed in the sandbox; Tesseract 5.5.0
with `eng` and `chi_sim` was installed for the end-to-end run.
