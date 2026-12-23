# Acceptance report (2026-12-22)

Branch `feat/manga-studio-production-engine`, based on `c9d69ba`.
No push, merge, PR or branch deletion was performed.

## Verdicts

| Area | Verdict | Evidence |
| --- | --- | --- |
| Build (Rust) | `VERIFIED` | `cargo check --locked --all-targets` exit 0 |
| Rust tests | `VERIFIED` | 394 passed / 0 failed / 38 ignored |
| Frontend tests | `VERIFIED` | 464/464, `tsc` exit 0 |
| QA metric semantics | `VERIFIED` | 3 tests + `qa.json` from a real run |
| Duplicate handling | `VERIFIED` | exact-only reuse; false-positive test |
| Reading order in pipeline | `VERIFIED` | RTL unit test + auto detect in E2E |
| Real translation path | `VERIFIED WITH LIMITATIONS` | mock Ollama end-to-end; live providers not called |
| Cleaning before lettering | `VERIFIED` | pixel-level test + E2E `очищено 3 из 3` |
| PDF export through pipeline | `VERIFIED` | 3 pages, 3 `/DCTDecode` |
| Smart crop UI preview | `NOT VERIFIED` | commands exist, no screen |
| OCR Router / multi-engine | `NOT VERIFIED` | not implemented |
| ChapterMap | `NOT VERIFIED` | only `PageTransform` exists |
| Chapter 69/70 re-run | `NOT VERIFIED` | sources absent from the repository |
| Flaky WindowViewer test | `NOT VERIFIED` | 7/7 passed, cause unknown |
| ML detector (PR #15) | `NOT VERIFIED` | not merged, runtime not exercised |
| Production readiness | `PARTIALLY VERIFIED` | engine path works end-to-end; UI workflow incomplete |

## What changed for the user

Before: the application could run `stitch/detect(manual)/ocr/translate(none)/
mask/inpaint/typeset/export`; real translation was refused, the original text
stayed under the drawn text, and the new localization modules were reachable only
from an example binary.

After: the same job file can detect bubbles automatically, apply reading order,
reuse exact duplicate pages, translate through a real provider with a glossary
and an optional review pass, erase the original strokes before lettering, and
write `qa.json` / `translations.json` / `dialogue_units.json` with numbers that
describe the final pixels.

## Honest summary

The pipeline is no longer a demo: it runs through the command the GUI calls and
produces consistent, auditable artifacts. It is not yet a complete product:
OCR is still Tesseract-only, bubble detection misses cases, smart crop has no
preview screen, and no real chapter was re-translated in this environment
because the source pages are not in the repository.
