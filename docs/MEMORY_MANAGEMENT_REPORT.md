# Memory management report

## Policy
- The active document is always raster-resident.
- At most `MAX_RESIDENT_INACTIVE = 6` inactive documents stay raster-resident.
- **Only clean, save-backed documents are evicted** (`documents::evict_locked`):
  the document must have a project path that exists on disk and the session must
  mark it `clean`. Unsaved/unknown documents are never evicted.
- An evicted document keeps its `docId`, metadata and order; on activation its
  raster is reloaded from the project on disk (`activate`), while the frontend
  restores vector/OCR/translation state from its snapshot.
- Closing a document removes it from `inactive`, `evicted`, meta and order.

## Instrumentation
`doc_registry_stats` → `{ open, live, residentInactive, evicted,
maxResidentInactive }`. Used for profiling; a formal RSS/heap profiler is not
available in the sandbox, so memory numbers are NOT TESTED and no fabricated
figures are reported.

## Cache isolation
Rasters live per `Document`; vector/OCR/translation caches live in the per-`docId`
`EditorSnapshot`. Tile requests go through `AppState.doc` (the active document), so
there is no cross-document tile-cache collision. Snapshots keyed by `docId` prevent
page-id collisions across documents.

## Safety test
`never_evicts_documents_without_a_saved_clean_state`: 8 open documents with no
clean session state stay fully resident (evicted = 0) — unsaved work is never
dropped.

## Limitations
- Eviction→reload path is implemented but not exercised in a GUI run.
- Evicting a clean document drops its in-memory undo history (raster re-loaded
  from disk); documented trade-off for background, already-saved documents.
- No LRU test with many large chapters (time/space constraints).
