# Per-document workspace report

## Data per docId
`EditorSnapshot` + `session.json` docs[].workspace store
`{ page, pageY, zoom, splitView, compareMode }`. `sanitizeDocWorkspace` bounds
values and `applyWorkspace`/`applySnapshot` restore them.

## Verified
- GUI: document `a` restored to page 2 (pageY 240) after crash+restore.
- Sanitizer covered by `docWorkspace.test.ts`; session v2 persists workspace for
  all open docs (`docs/acceptance-stage5/session-v2.json.txt`).

## Limitations
- Zoom/split changes not driven through the GUI this stage (restore implemented
  and unit-tested only) -> PARTIAL.
- Named workspaces (`workspaces.json`) remain single-document (MD-L03).
- Scroll is represented by `pageY`; separate pixel offset not persisted.
