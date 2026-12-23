# Architecture: source of truth

Decisions for the five mechanisms that exist twice. The rule applied: a
mechanism is the source of truth if the **real pipeline or renderer already
depends on it** and it has tests for its coordinate/geometry contract.
Similar names are not a reason to merge.

## 1. Smart crop → `page_analysis.rs`

| | production (`page_analysis`) | universal (`smart_crop`) |
| --- | --- | --- |
| Wired into pipeline | yes (`stitch` stage) | no |
| Commands | `analyze_pages`, `apply_smart_crops` | none |
| Types | `CropRect`, `PageAnalysis`, `PageTransform` | `Rect`, `CropProposal`, `CropTransform` |
| Tests | 14 (incl. transform round-trip, clipping, NaN) | module tests |
| Extra data | blank, exact duplicate, similar, kind, skew | proposal confidence + reason string |

**Decision:** `page_analysis` is the engine. `CropProposal`'s user-facing
reason/confidence is already covered by `PageAnalysis.notes` and
`.confidence`; port any missing field into `PageAnalysis` instead of keeping a
second crop implementation. `smart_crop.rs` must not be added as a parallel
engine; if integrated at all, it becomes a thin adapter over `page_analysis`.

## 2. Chapter map → `chapter.rs` (universal), with one direction type

`chapter.rs` is the only real chapter-level model (`ChapterMap`, `PageNode`,
`ReadingDirection`, `build_chapter_map`). The production branch has only
`PageTransform`.

**Decision:** adopt `chapter.rs` as the source of truth for page order and
direction, and wire it: the pipeline's `detect` stage must take its direction
from `chapter::ReadingDirection` and pass a boolean into
`vision::reading_order`. Do not keep two direction enums — `PageKind` and
`ReadingDirection` exist in both lines and one copy must be deleted.

## 3. DialogueUnit → `dialogue.rs`

| | production (`dialogue`) | universal (`manga`) |
| --- | --- | --- |
| Wired into pipeline | yes (`translate` stage) | no |
| Dedupe | `dedupe_units` | — |
| Cross-page | `cross_page_neighbours` inside `build_units` | `link_cross_page` |
| Context | `unit_context` | — |
| Classification | `vision::classify` | `manga::classify`, `qa_flags` |

**Decision:** `dialogue::DialogueUnit` is the single model. Port the useful
signals from `manga::link_cross_page` (position + punctuation evidence) into
`build_units`, and delete `manga::DialogueUnit`. `manga::qa_flags` may stay only
as a helper feeding `qa.rs`, not as a second unit type.

## 4. QA → one report (`qa.rs`), pixel checks as inputs

`qa.rs` produces the chapter report and the scores the pipeline writes to
`qa.json`. `visualqa.rs` is a different thing: pixel-level checks
(`contour_preservation`, `erased_ink`, `glyph_ink_inside`, `DamageReport`).

**Decision:** keep both, but with one entry point. `qa::ChapterQa` owns the
report; `visualqa` functions are called by the cleaning/lettering stages and
their results are attached as QA flags. Do not create a second "QA" document and
do not collapse the separate dimensions (OCR, detection, translation, cleaning,
lettering, visual, export) into one score.

## 5. Text fit → `render::fit_font_size`, polygon as a check

`render::fit_font_size` is what the renderer actually uses (and it must match
Konva wrapping). `textfit.rs` adds polygon containment and a generic fitter.

**Decision:** `render::fit_font_size` stays the single fitter. `textfit`'s
`rect_inside_polygon` / `Polygon` are adopted as a **validation** step: a block
whose rendered box is not inside the known bubble polygon is skipped and
flagged, never re-fitted by a second algorithm.

## Compatible, low-risk transfers from the universal branch

| Item | Why it is safe |
| --- | --- |
| WindowViewer `interacted` ref + invariant test | fixes the open flaky test; isolated file, no pipeline dependency |
| `analyze_chapter` command + `ChapterAnalysisDialog` | read-only, one command, no overlap with the pipeline, no OCR |

`analyze_chapter` depends on `analysis.rs` and `chapter.rs`; transferring it
requires those two modules (and `smart_crop.rs` only if `analysis.rs` calls it).
That dependency must be checked per file, not by copying the branch.

## Rules going forward

1. One type per entity (`PageKind`, `ReadingDirection`, `DialogueUnit`, `Rect`).
2. No new module may implement crop, reading order, dialogue grouping or text
   fitting again.
3. Every coordinate transform must have a round-trip test.
4. A QA dimension is a separate field, never folded into a single score.

## Technical debt accepted for now

- Two `PageKind` copies exist until the chapter map is integrated.
- `smart_crop.rs` and `textfit.rs` remain in the other branch, unused here.
- `visualqa` pixel checks are not wired into `qa.json` yet.
