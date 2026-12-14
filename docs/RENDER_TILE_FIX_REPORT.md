# RENDER-TILE-01 fix report

## Root cause
1. Backend `get_tile` clamps `w/h` to the live document and returned raw RGBA
   without dimensions. Frontend did `new ImageData(bytes, w, h)` with the
   *requested* size; when the active document changed between request and
   execution (active-slot swap/tab switch), the byte length did not match
   `w*h*4` -> `IndexSizeError`.
2. Tile invalidation/stale guard used only `widthxheight`; two same-size
   documents (identical fixtures) collided and could show each other's tiles.

## Fix
- `get_tile` prefixes actual `u32` width/height; `api.getTile` parses them and
  builds `ImageData` with the real size (0-size -> 1x1, length mismatch ->
  explicit error).
- `CanvasStage` gained a `docKey` prop (`docId:documentEpoch`) used in the
  invalidation effect, request key and stale guard; tiles drawn with
  `data.width/height`.
- Shared `lib/tiles.ts` (split view) uses actual dims and supports `docKey`.

## GUI acceptance
51 rapid switches between 3 documents: no `IndexSizeError`, no tile-error
toast, canvas renders. Evidence: `docs/acceptance-stage6/01_51_switches_clean.png`.
Residual: a transient "Глава не открыта" tile toast can appear during the
initial multi-path open (tile request before the live doc is set) — cosmetic,
recorded as TILE-NOTOPEN-01.
