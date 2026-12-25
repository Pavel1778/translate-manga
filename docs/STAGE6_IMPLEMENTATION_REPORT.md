# Stage 6 implementation report
Date: 2026-12-14 · Input HEAD `26d335a` · Version 1.4.9 · Branch `main`.
No push/PR/tag/release; `v1.4.9` unchanged.

## Fixed
- **RENDER-TILE-01 / TILE-HEADER-01 (P1/P2)**: `get_tile` now returns the
  actual clamped `width/height` (8-byte header) and the frontend builds
  `ImageData` with those sizes (degenerate -> 1x1) instead of the requested
  `w/h`, eliminating `IndexSizeError` when the active document changes
  mid-request. Tile cache invalidation/stale guard now keys on document identity
  (`docId:epoch` via a new `docKey` prop) instead of just `widthxheight`, so two
  same-size documents no longer share tiles.
- **EVICT-SWITCH-01 (P1)**: `documents::activate()` stashed the previous live
  document inline but never ran `evict_locked`, so LRU eviction never triggered
  on tab switch. `activate()` now evicts after the target is live (target can't
  be evicted).

## GUI verification (Xvfb, release binary)
- 51 rapid A/B/C switches: no tile-error toast, canvas correct.
- 8 saved projects: switching gave `resident 6, evicted 1`; switching to an
  early document rendered its raster again (reload from project).

## Tests
`tsc` PASS · `vitest` 418/58 · `cargo test` 245/32 ignored · clippy 0 · fmt PASS.
