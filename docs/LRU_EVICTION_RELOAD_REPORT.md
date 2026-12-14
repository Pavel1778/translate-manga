# LRU eviction -> reload report

## Policy
`MAX_RESIDENT_INACTIVE = 6`; only clean, save-backed inactive documents are
evicted; raster reloaded from the project on activation; unsaved never evicted
(`never_evicts_documents_without_a_saved_clean_state` test).

## GUI attempt
- 8 saved projects (`p1..p8.zpproj`) opened via multi-path -> 8 tabs.
- Switched tabs; RSS `/proc`: VmRSS 191 856 kB -> 197 908 kB.
- `doc_registry_stats` toast on switch was flooded by a repeated tile-error
  toast, so the evicted count screenshot was not cleanly captured.

## Status
Mechanism + safety test done; **GUI eviction/reload evidence PARTIAL**. Observed
`RENDER-TILE` IndexSizeError on switch/restore (registry, OPEN).
