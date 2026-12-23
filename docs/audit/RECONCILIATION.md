# Reconciliation: production engine vs universal-engine RC (read-only)

Date: 2026-12-22. Nothing was merged, rebased or pushed into either branch.

## Heads

| Ref | SHA | Note |
| --- | --- | --- |
| `origin/main` | `1807246` | base of both lines |
| `origin/feat/manga-studio-production-engine` | `9a48ff2` | 3 commits: pipeline + OCR metrics |
| `origin/integration/universal-engine-rc-publish` | `256bd5e` | 2 commits: universal engine RC + app analysis |

## Ancestry

All three merge-bases are `1807246`: the branches are siblings, not ancestor and
descendant.

```
1807246 (main)
  ├── 141d4fa → 6eb2ea3 → 9a48ff2   feat/manga-studio-production-engine
  └── bd9f5a5 → 256bd5e             integration/universal-engine-rc-publish
```

## What each line adds

| Area | `feat/manga-studio-production-engine` | `integration/universal-engine-rc-publish` |
| --- | --- | --- |
| Smart crop | `page_analysis.rs`: `CropMode`, `CropRect`, `PageAnalysis`, `PageTransform`, `apply_crop` | `smart_crop.rs`: `CropMode`, `Rect`, `CropProposal`, `CropTransform`, `apply_crop` |
| Page analysis | `page_analysis::analyze_pages` (blank, exact duplicate, similar, kind, skew) | `analysis.rs`: `analyze_chapter`, `ChapterAnalysis`, `CropInfo` |
| Chapter map | not modelled (only `PageTransform`) | `chapter.rs`: `ChapterMap`, `PageNode`, `PageKind`, `ReadingDirection`, `build_chapter_map` |
| Dialogue | `dialogue.rs`: `DialogueUnit`, `build_units`, `dedupe_units`, `unit_context`; order in `vision.rs` | `manga.rs`: `DialogueUnit`, `LogicalReply`, `link_cross_page`, `sort_reading_order`, `classify`, `qa_flags` |
| QA | `qa.rs`: `ChapterQa` scores (`cleaning`, `lettering`, `translation`) | `visualqa.rs`: `DamageReport`, `contour_preservation`, `erased_ink`, `glyph_ink_inside`, `missing_glyphs` |
| Text fit | `render::fit_font_size` + `textMetrics` | `textfit.rs`: `Polygon`, `rect_inside_polygon`, `fit_text`, `fit_text_with` |
| Pipeline | `detect auto`, `reuse_duplicates`, real `translate`, `clean` typeset, `qa` stage, artifacts | not touched |
| App UI | none | `ChapterAnalysisDialog.tsx` + `analyze_chapter` command (read-only) |
| OCR metrics | `examples/ocr_ground_truth.rs`, `proba/metrics/*` | chapter 69/70 artifacts, `visual_qa.json` |

## Duplication (must be resolved by choosing a source of truth)

Five concerns are implemented twice with different data types:

1. **Smart crop** — `page_analysis` vs `smart_crop` (`CropRect` vs `Rect`,
   `PageAnalysis` vs `CropProposal`).
2. **Page kind / chapter map** — `page_analysis::PageKind` vs
   `chapter::PageKind`; only the second branch has `ChapterMap`.
3. **Dialogue units** — `dialogue.rs` vs `manga.rs` (both define `DialogueUnit`).
4. **QA** — `qa.rs` scores vs `visualqa.rs` pixel metrics. They are
   complementary (scores vs contour damage), not identical, but both claim "QA".
5. **Text fit** — `render::fit_font_size` vs `textfit::fit_text`.

Merging both as-is would leave two smart-crop implementations, two
`PageKind`/`DialogueUnit` types and two QA entry points.

## Conflicts (computed with `git merge-tree --write-tree`)

Six files conflict:

| File | Why |
| --- | --- |
| `AGENTS.md` | both append a section |
| `docs/DEVELOPMENT_GUIDE.md` | add/add |
| `docs/USER_GUIDE.md` | both edit |
| `src-tauri/examples/chapter69_pipeline.rs` | 1039-line rewrite upstream vs my 31-line QA-contract update |
| `src-tauri/src/lib.rs` | both add `pub mod` lines and command registrations |
| `src/lib/api.ts` | both add exports |

No conflict in `cleaner.rs` or `render.rs` (auto-merged).

## Compatibility findings

- **`ChapterAnalysisDialog` is compatible.** It calls one new read-only command
  `analyze_chapter(path)` and does not touch OCR or the pipeline. It can be
  cherry-picked onto my branch independently of the algorithm duplication.
- **The WindowViewer flaky test is actually fixed upstream.** The other branch
  adds an `interacted` ref so a late snapshot does not overwrite a user zoom,
  and rewrites the assertion to the real invariant (`left == right` after the
  click). This confirms the code-level cause I could not reproduce; my branch
  should take that fix.
- **`main` is untouched** by both branches.

## Recommended integration order (do not merge blindly)

1. Take the WindowViewer fix (component + test) — small, isolated, closes an
   open defect.
2. Take `analyze_chapter` + `ChapterAnalysisDialog` — read-only, no overlap with
   the pipeline.
3. Decide one source of truth per duplicated concern:
   - smart crop: `page_analysis` (already wired into the pipeline) or
     `smart_crop` (has proposals and transforms); keep one, port the missing
     fields into it;
   - dialogue: `dialogue::build_units` (pipeline-wired) vs `manga::link_cross_page`
     (cross-page linking) — merge the algorithms behind one struct;
   - QA: keep `qa.rs` scores and add `visualqa.rs` pixel checks as a separate
     report, not a second "QA";
   - text fit: `textfit` polygon support should replace, not shadow,
     `render::fit_font_size`.
4. Only then reconcile `examples/chapter69_pipeline.rs` (upstream rewrite is
   larger; my change is a 4-line QA contract update and can be re-applied).
5. Re-run Rust + frontend suites on the merged tree.

## Verdict

`READY WITH BLOCKERS`: both lines are safe to keep published, but a merge
requires an explicit decision on the five duplicated concerns. No merge was
performed.
