# Per-document workspace acceptance report

- Page/pageY restore verified in GUI (3-doc crash restore put `a` back on page 2).
- zoom/split/compare are stored in `EditorSnapshot` and session `workspace`
  (`sanitizeDocWorkspace`, tests) and restored via `applyWorkspace`/`applySnapshot`.
- GUI change of zoom/split was not driven this stage (shortcut not exercised),
  so status is **PARTIAL**; no evidence that one document's workspace is applied
  to another was observed.
