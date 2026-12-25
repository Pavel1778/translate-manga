# Smart crop engine

`src-tauri/src/smart_crop.rs`.

## Safety first

The engine proposes a crop; it never destroys the source. The pipeline currently
writes `crop_proposals.json` and does **not** apply crops. Applying is possible
with `apply_crop` but is not wired into the chapter strip because changing page
heights also changes every region coordinate.

## Algorithm

1. Sample the four corners for the border color.
2. Scan rows/columns inward while ≥98.5% of the line matches the border color
   within tolerance.
3. Stop before any **protected box** (bubble, text, panel, important art).
4. Reject when:
   - the crop would remove >55% of the page;
   - the result is <16 px;
   - a protected box would fall outside the crop;
   - less than 0.5% would be removed (no meaningful border);
   - the page is smaller than 16 px.

## Modes

- `Original` — never crop.
- `Smart` — proposal with confidence and reason.
- `Auto` — same algorithm; intended for non-text pages once application is wired.
- `Manual` — caller supplies a rectangle (UI).

## Result

`CropProposal { page_id, mode, rect, confidence, reason, rejected, removed_fraction }`.

## Verified

Unit tests: white border, black border, protected bubble in the border, full-bleed
page, blank page, original mode. Chapter 70: 12 proposals, 73 rejected.

## Open

- Applying crop to the strip and remapping all region coordinates.
- Preview UI (Original / Cropped) in the app.
- Page-kind-specific rules for covers/credits/full-page illustrations.
