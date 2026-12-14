# Stage 4 implementation report

Date: 2026-12-14 · Base HEAD `186d507` · Version 1.4.9 (not bumped) · Branch `main`.
Push/PR/tag/release not performed; `v1.4.9` unchanged.

## Implemented
- **Per-document autosave**: `doc_autosave(docId,…)` writes `autosave-<docId>.zpproj`
  for the active *or* an inactive document (`documents::save_inactive_to`), marks
  the session entry dirty. Frontend autosaves every dirty tab (active from refs,
  inactive from per-`docId` snapshots) and flushes the outgoing document on tab
  switch.
- **Multi-document session v2**: `session.json` now stores `docs[]` (id, title,
  kind, project/source path, active, order, clean) alongside legacy fields;
  backward-compatible reader. `save_document_session` / `load_document_session`.
- **Multi-document recovery**: `doc_recovery_list` + `doc_recover(docId)` +
  `doc_discard_autosave`; startup modal restores recovered documents as tabs and
  keeps them dirty; legacy single autosave handled as a `legacy` entry.
- **AI request isolation**: immutable `RequestContext` (docId, requestId,
  docEpoch, region ids, source snapshot) + `planRequestApply`; wired into
  translation and OCR. Results apply only to the originating document/epoch and
  unchanged regions; closed/switched/duplicate/stale results are dropped.
- **Memory policy**: `MAX_RESIDENT_INACTIVE=6`; only clean, save-backed inactive
  documents are evicted (raster dropped, reloaded from the project on activate);
  unsaved work is never evicted. `doc_registry_stats` instrumentation.

## Tests
Frontend `tsc` PASS, `vitest` 415/415 (57 files), build PASS. Rust `cargo test`
(see acceptance report). New: `aiIsolation.test.ts` (7), documents registry tests
(6, incl. memory-safety), exporter atomic/cancel (3).

## Limitations
- 2+ simultaneous recovery through the GUI not driven (headless native folder
  chooser); single-document crash restore GUI-verified, multi-doc restore logic
  unit-tested.
- Eviction→reload path not GUI-tested; no formal RSS/heap profiler.
- AI isolation verified by unit tests and code; a deterministic GUI race test was
  not produced.
- Windows/macOS GUI still NOT TESTED.
