# Stage 5 implementation report
Date: 2026-12-14 · Input HEAD `0c2cbce` · Version 1.4.9 · Branch `main`.
Push/PR/tag/release not performed; `v1.4.9` unchanged.

## Implemented
- **Multi-path startup** (`startup_paths` command + boot loop): launching with
  several paths opens each as a separate tab, in order, skipping duplicates,
  reporting per-path errors without losing the others. Enabled deterministic
  GUI acceptance (no native folder chooser needed).
- **Per-document workspace**: `EditorSnapshot` now carries `zoom`, `splitView`,
  `compareMode` (plus existing page/pageY); snapshots round-trip them on switch.
  `session.json` docs carry an opaque `workspace` object; recovery restores it.
  Pure `sanitizeDocWorkspace` with tests.
- **Doc-id race fix** in rapid sequential opens (synchronous `docIdRef` updates +
  flush delay) so per-doc snapshots register under the correct id.
- **Legacy project page bug fix** (PAGE-INFO-01): `open_project` now returns the
  document's actual `page_infos` after `ensure_pages`, so projects saved without
  `page_infos` open with the real page count instead of 0.

## Verification
- Multi-path: 3 chapters opened as tabs a/b/c (GUI).
- 3-document crash restore: edits TXT-A/B/C, per-doc autosave, `kill -9`,
  recovery modal lists 3, restore → 3 tabs with correct unique content, dirty,
  active doc `a`, page restored to 2 (workspace).
- 8 saved projects opened as tabs; RSS sampled (~192–198 MB, small docs).

## Tests
`tsc` PASS · `vitest` 418/58 · `cargo test` (see acceptance) · clippy 0 · fmt PASS.

## Limitations
- LRU eviction→reload GUI not conclusively captured (stats toast flooded by tile
  error toasts); mechanism + safety unit test present.
- Zoom/split per-doc restore implemented + unit-tested, not changed in GUI.
- AI isolation GUI (mock provider) not built this stage; unit tests + wiring only.
- Windows/macOS/NSIS NOT TESTED.
