# LRU eviction → reload GUI report

## Bug found and fixed
`activate()` (tab switch) stashed the live document inline but never called
`evict_locked`; eviction only ran in `stash_active` (open path). So switching
tabs never evicted — registry showed `resident 7, evicted 0` with 8 clean
projects and limit 6.

## Fix
`activate()` calls `evict_locked` after the target is moved to the live slot, so
the target cannot be evicted and clean+save-backed inactive documents are
evicted to keep <= 6 resident.

## GUI acceptance
8 saved projects (`p1..p8.zpproj`), alternating the first/last tabs:
`Память: открыто 8, резидентно 6, выгружено 1`. Switching to an early document
rendered its raster again (reload from the project on activation).
Evidence: `docs/acceptance-stage6/02_eviction_stats.png`, `04/05 reload`.
Safety: only clean, save-backed documents are evicted (unit test
`never_evicts_documents_without_a_saved_clean_state`).
