# Multi-document GUI acceptance report

## MD-RESTORE-3 — PASS
1. Launch `… a b c` (multi-path) → tabs a, b, c in order.
2. Add TXT-A, TXT-B, TXT-C in the three documents.
3. Switch tabs (flushes autosave); `session.json` v2 has 3 docs, distinct ids,
   `clean:false`, per-doc `workspace`; three `autosave-<docId>.zpproj` dirs each
   contain the matching single item (TXT-A/B/C) — no cross-content.
4. `kill -9`, relaunch → recovery modal lists a (1), b (1), c (1).
5. Restore → 3 tabs, active `a`, each shows its own TXT-A/TXT-B/TXT-C, all dirty;
   `a` restored to page 2 (workspace).
Screenshots: `docs/acceptance-stage5/03..06`.

## Isolation
Switching a→b→c→a preserved each document's items and dirty state; no
cross-document contamination observed.

## Not run in GUI
- Undo in A with B/C open (unit/Stage-3 coverage) — not re-driven this stage.
- Multi-document save-all / close-one/restart-leftovers in GUI.
