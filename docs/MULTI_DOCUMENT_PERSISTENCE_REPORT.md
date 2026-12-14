# Multi-document persistence report

## Per-document save
Each open document has its own `docId` and its own project path (restored from the
registry on activation). `save_project` writes the active document to that path;
`doc_autosave` writes a specific document. Saving A never touches B.

## Per-document autosave
- Path: `<data>/autosave-<docId>.zpproj` (`project::autosave_path_for`).
- Active document: saved from `AppState.doc`.
- Inactive document: `documents::save_inactive_to` serialises the stashed raster
  plus the vector/meta payload the frontend supplies from its `docId` snapshot.
- Dirty tracking via `recovery::mark_doc_dirty` and the session `docs[].clean`
  flag; a document is not treated as saved by autosave.
- Autosave loop covers all dirty tabs; switch flushes the outgoing doc.

## Independent dirty/undo
Per-`docId` snapshots keep items, OCR, translations, vector history and the saved
signature, so dirty/Undo are independent (verified Stage 3 and re-checked with
the new session layer).

## GUI evidence (Xvfb, real release binary)
1. Opened `pa`, added text "AAA" (dirty).
2. Autosave produced `autosave-doc-…-1.zpproj` with 1 item; `session.json` v2
   listed the doc with `clean:false`.
3. `kill -9` (simulated crash), relaunched → recovery modal "pa — 1 объект".
4. Restored: document with "AAA", dirty, toast "Восстановлено документов: 1".

Screenshots: `docs/acceptance-stage4/`.

## Limitations
- Simultaneous restore of several documents is implemented (restore loop) but not
  GUI-driven here; only the single-document crash path was exercised in the GUI.
- Background autosave writes the raster while holding the registry lock; acceptable
  for periodic autosave, noted for future optimisation.
- `sourcePath` for chapters is preserved by merging with the existing session
  entry; the frontend does not track it directly.
