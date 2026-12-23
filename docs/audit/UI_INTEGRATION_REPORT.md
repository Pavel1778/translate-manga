# UI integration report (2026-12-22)

## Transferred: WindowViewer zoom fix

Source: `integration/universal-engine-rc-publish` (read-only, no merge).

Ported by hand into `src/components/WindowViewer.tsx`:

- an `interacted` ref set by `applyLeft`/`applyRight`;
- the auto-fit effect now returns early once the user has interacted, so a late
  snapshot no longer overwrites a user zoom (the explicit fit button still
  works);
- `src/components/WindowViewer.test.tsx` now asserts the real invariant —
  after clicking zoom on the right pane, `right == rightBefore * 2` and
  `left == right` — instead of `left == leftBefore * 2`.

Verification:

| Check | Result |
| --- | --- |
| `npx tsc --noEmit` | exit 0 |
| Single test, 20 isolated runs | **20/20 passed** |
| Full frontend suite | 62 files, **464/464 passed**, exit 0 |

Caveat: 20 green runs do not by themselves prove flakiness is gone; the value of
this change is that the test now checks the invariant the component promises,
and that the component no longer discards a user interaction. Manual checks of
resize, split view and page switching were not performed (no GUI in this
environment).

## Not transferred: ChapterAnalysisDialog

`ChapterAnalysisDialog` + the `analyze_chapter` command are **NOT** ported.

Reason: the command is implemented on top of `analysis.rs`, which depends on
`chapter.rs` (ChapterMap) and `smart_crop.rs`. Porting the dialog means porting
three Rust modules and reconciling two `PageKind` types and two crop engines —
exactly the consolidation work that must happen first (see
`ARCHITECTURE_SOURCE_OF_TRUTH.md`). Copying the files would create a second
source of truth for smart crop and page kinds, which the task forbids.

Status: `BLOCKED` on the chapter-map consolidation step. No partial copy was
made.

## What the dialog would add (for the plan)

- read-only page analysis: page number, image size, page kind + confidence,
  crop proposal + removed fraction + reason, warnings;
- an explicit warning that the crop is a proposal and is not applied
  automatically.

The pipeline already exposes the same information through `analyze_pages`
(command) and the `detect_blocks.json` artifact, so the data exists; only the
screen and the chapter-map-backed command are missing.
