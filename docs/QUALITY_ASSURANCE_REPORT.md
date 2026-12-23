# Quality assurance report

Date: 2026-12-23. Chapter 70, 85 pages, curated OCR + edited offline MT.

## Metrics and what they mean

| Metric | Value | Meaning |
|---|---|---|
| `textFit.checked` | 23 | replies that reached the fitter |
| `textFit.fits` | 23 | replies whose lines fit the polygon |
| `textFit.missingFont` / `missingGlyphs` | 0 / 0 | every glyph is drawable |
| `layout.inkOutsideItems` | 0 | rendered glyph pixels outside the polygon |
| `visualQa.damagePages` | 0 | no page over the damage thresholds |
| `visualQa.maxOutsideOfChanged` | 0.0000 | no change outside allowed boxes |
| `visualQa.maxPageAreaFraction` | 0.0000 | no page-area damage |
| `visualQa.erasedInk` | 0 | no dark ink lost outside the lettering area |
| `cleaning.protectedInk` | 20 687 px | ink the cleaner tried to erase on box borders and was restored |

`erased_ink` is the check that sees the page-62 failure mode: an outline erased
*inside* the OCR box is invisible to a page-area ratio. During this pass the
metric alone still missed it, because the outline was inside the padded box;
the structural fix is `restore_border_connected_ink` (border-connected long/large
dark components are restored), and the visual review confirmed the outline.

## Regression tests for image protection

- `cleaner::protect_border_ink` has three deterministic fixtures: a U-shaped
  outline touching the box border is restored while interior glyphs stay
  cleaned; a small glyph touching the border is *not* restored; a large artwork
  patch is restored. This is the regression suite the page-62/45 defects needed.

## Text fit

- Font sizes 18–48 px; no block below the 12 px floor.
- The renderer receives `lines` verbatim; `rendererUsesVerifiedLayout = true`.
- Post-render check: 0 glyph pixels outside the bubble polygon across 23 items.

## Visual review

Compared side by side with the originals:

- page 11 — clean bubble, no artefacts;
- page 12 — clean, text inside;
- page 21 — bubble over artwork, outline and artwork intact;
- page 45 — two bubbles; no leftover CJK punctuation after the refined
  border-ink rule;
- page 62 — the previously damaged outline is intact, no Chinese remnants.

30 pages differ from the originals: 23 carry text, 7 are touched by cleaning of
text that crosses a page seam.

## PDF

- 85 pages, 6.2 MB, first page 800×862 pt; opened with `pdfinfo`.
- Page order follows the manifest; page count matches the chapter.

## What these checks do not prove

- OCR recall (no exhaustive ground truth).
- Translation correctness beyond the agent edit (no independent reviewer).
- Absence of subtle outline changes that keep the same ink count.
- Panel reading order (not implemented).
