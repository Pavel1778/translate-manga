# Known issues

Ordered by impact. “Status” is the honest state, not the intent.

## Detection

| # | Issue | Impact | Status |
| --- | --- | --- | --- |
| D1 | Detector returns balloon-sized boxes, the annotation and the lettering need text-sized boxes | OCR crops include the outline and padding; mean confidence 30.9; recall@0.75 = 0 | `textBox` (OCR line union) added to artifacts, **NOT VERIFIED** (no build) |
| D2 | 313 detections on 85 pages vs 23 annotated bubbles | precision unknown; many spurious boxes | `NOT MEASURED` |
| D3 | 9 of 85 pages have no detection at all | whole pages can be skipped | `OPEN` |
| D4 | One bubble can split into several boxes | duplicated or fragmented dialogue | `OPEN` |
| D5 | Vertical CJK handling is heuristic | partial reads on rotated columns | `OPEN` |

## OCR

| # | Issue | Status |
| --- | --- | --- |
| O1 | Tesseract is the only engine | `OPEN` (no PaddleOCR/Manga-OCR integrated) |
| O2 | 19 of 313 detected bubbles return empty text | `OPEN`, counted in reports |
| O3 | 216 fragments (<2 CJK) with mean confidence 30.9 | kept for review, rule is coarse (`OPEN`) |
| O4 | CER 0.171 on the 5 matched annotated bubbles | measured, n is small |
| O5 | Fallback (page pass -> bubble pass) never A/B tested | `NOT RUN` |

## Translation

| # | Issue | Status |
| --- | --- | --- |
| T1 | Gemini free-tier quota 429, OpenRouter no credits, no local LLM | `BLOCKED` |
| T2 | Review pass doubles API calls | by design, untested at quota |
| T3 | No character/relationship context beyond glossary addresses | `OPEN` |
| T4 | Machine vs human translation states are not persisted | `OPEN` |

## Image processing

| # | Issue | Status |
| --- | --- | --- |
| C1 | Cleaning erases only light-background strokes; dark/noisy balloons are skipped | by design |
| C2 | Rollback is counted honestly but not visualised per region | `OPEN` |
| C3 | Lettering checks the block box, not the balloon polygon | `OPEN` |
| C4 | Contour/ink pixel checks (`visualqa` line) are not wired into `qa.json` | `OPEN` |

## Application

| # | Issue | Status |
| --- | --- | --- |
| A1 | `ChapterAnalysisDialog` not ported (needs ChapterMap consolidation) | `BLOCKED` |
| A2 | No screen for OCR box review or smart-crop preview | `OPEN` |
| A3 | WindowViewer fix landed; manual GUI checks not performed | `VERIFIED WITH LIMITATIONS` |

## Architecture

| # | Issue | Status |
| --- | --- | --- |
| R1 | Two `PageKind`, two crop engines, two `DialogueUnit` in the two branches | documented in `ARCHITECTURE_SOURCE_OF_TRUTH.md`, `OPEN` |
| R2 | `textfit` and `render::fit_font_size` are not unified | `OPEN` |
| R3 | `integration/universal-engine-rc-publish` is not reconciled | read-only analysis only |
