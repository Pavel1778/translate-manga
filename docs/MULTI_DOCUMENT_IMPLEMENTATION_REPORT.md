# Multi-Document implementation report

Date: 2026-12-13 · Stage 3 · version 1.4.9 (not bumped)

## 1. What was implemented

Multiple documents can now be open and edited in one process, each with its own
state. The design is the safe "active-slot swap" model from
`docs/MULTI_DOCUMENT_ARCHITECTURE_PLAN.md`, chosen because it keeps the ~40
document commands and 80 lock sites untouched.

### Backend (`src-tauri/src/documents.rs`)

- `MultiDocs` registry holding the *inactive* documents, their metadata
  (`id`, `title`, `project_path`, `source_path`) and open order.
- The active document stays in `AppState.doc` (the existing live slot), so all
  commands keep operating on it unchanged.
- `Document` already carries its own raster layers, page table and undo history,
  so an inactive document keeps its own state while stashed.
- Functions: `register_active`, `stash_active`, `activate`, `close`,
  `active_id`, `set_active_project_path`, `set_active_title`, `find_by_path`,
  `list`.
- Commands: `doc_open_project`, `doc_open_chapter`, `doc_open_archive`,
  `doc_new_document`, `doc_list`, `doc_activate`, `doc_close`.
- Duplicate handling: opening a path that is already open switches to the
  existing in-memory document (`find_by_path` on project/source path) instead of
  reloading from disk — this preserves unsaved raster edits.
- Failure safety: a failed open restores the previously active document so the
  live slot is never left empty while a tab exists.

### Frontend

- `src/lib/docTabs.ts` — pure tab helpers (`upsertTab`, `removeTab`,
  `nextActiveTab`, `tabLabel`, `anyDirty`).
- `src/components/DocumentTabs.tsx` — tab strip with active highlight, dirty dot,
  truncated long titles, close button; hidden for a single document.
- `EditorApp` keeps a `Map<docId, EditorSnapshot>` of the vector/OCR/translation
  state (items, groups, layers, OCR regions, translations, glossary, versions,
  meta, visibility, vector history, project path, active page, selection,
  dirty flag and the saved signature). Switching documents captures the live
  snapshot, calls `doc_activate`, refreshes `document_info`, and restores the
  target snapshot. `restoringDocRef` prevents the document effect from
  overwriting the restored saved signature, so the dirty flag is correct.
- All open paths (chapter folder, ZIP/CBZ, `.zpproj`, new document, and the
  startup path) now go through the `doc_*` commands and register a tab, so
  opening a second document never replaces the first.

## 2. Isolation verified

GUI (Xvfb), two chapters and a third 24-page chapter:

- Open ch1 (3 pages) → add text "DOC ONE" (dirty).
- Open ch2 → two tabs; ch2 shows its own 2 pages, no "DOC ONE", clean.
- Switch to ch1 → "DOC ONE", 3 pages, dirty restored.
- Ctrl+Z in ch1 removes "DOC ONE" and clears dirty (restored saved signature);
  Ctrl+Shift+Z re-adds it and marks dirty.
- Switch to ch2 → still clean, still no "DOC ONE" (no cross-contamination).
- Close ch2 (clean) → ch1 remains active with its state.

Unit tests (`documents::tests`): stable ids, two documents keep independent
raster+history, closing the active document activates another, closing the last
clears the live slot, missing-document errors.

## 3. Known limitations

- Satellites (read-only view windows) follow the **active** document only; a
  background document keeps just its JS state (`MD-L01`, PARTIAL).
- `autosave.zpproj` / `session.json` / `workspaces.json` are still single-document
  (`MD-L02`, `MD-L03`, DEFERRED).
- Switching documents is guarded by the UI busy state; an in-flight AI/OCR
  request belongs to the document that was active when it started, and its
  result is committed to the active editor state. A stricter per-request
  cancellation token is future work.
- Inactive documents keep their raster in memory (no LRU eviction yet).

## 4. Tests

- Rust: 5 registry unit tests (pass).
- Frontend: `docTabs.test.ts` (5), `DocumentTabs.test.tsx` (3) — pass.
- Full suite: see `STAGE3_IMPLEMENTATION_REPORT.md`.
