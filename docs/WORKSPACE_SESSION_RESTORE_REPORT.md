# Workspace / session restore report

## Session format v2
`session.json` (data dir) now stores:
- `version: 2`
- `docs: [{ docId, title, kind, projectPath, sourcePath, active, order, clean, updatedAt }]`
- legacy `projectPath / updatedAt / clean` for backward compatibility.

The reader tolerates the old single-document object (missing `docs` => empty),
and the legacy `autosave.zpproj` is still recognised as a `legacy` recovery entry.

## Behaviour
- The frontend persists the session (debounced 600 ms) whenever the tab set,
  active tab, order or dirty state changes (`buildSessionDocs`).
- Backend `save_session` merges `sourcePath`/`projectPath` from the previous
  session entry so chapter source paths survive even though the frontend does not
  track them directly.
- On startup: `doc_recovery_list` drives a modal listing recoverable dirty
  documents; "Восстановить" recovers each via `doc_recover(docId)` into its own
  tab (same `docId`), keeps it dirty; "Отклонить" discards their autosaves.
- Missing files: a document whose source/project path is gone is not re-created
  automatically; recovery only restores documents that have a valid autosave.
  No phantom tabs are created.
- Duplicate opens are still prevented by `find_by_path` (switch to existing tab).

## GUI evidence
Crash restore of a single edited document verified (see
`docs/acceptance-stage4/02_recovery_modal.png`, `03_recovered_document.png`).

## Limitations / not tested
- Restoring **multiple** documents at once through the GUI was not exercised
  (headless native folder chooser friction); the restore loop is implemented and
  the registry/session logic is unit-tested.
- Split-view / zoom / viewport per-document restore is not yet persisted in the
  session (session stores document identity and dirty state, not per-document
  viewport). This remains DEFERRED (MD-L03).
- Workspace (`workspaces.json`) is still single-document (MD-L03).
