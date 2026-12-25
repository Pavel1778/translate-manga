# Production reliability report

## Already in place (Stage 2/3) and still valid
- Atomic project save (`project.rs` temp + rename) and atomic export writes
  (JPEG/PNG/ZIP/CBZ + PSD) — no truncated files on failure/ENOSPC/cancel.
- Export cancellation removes partial output and never leaves the UI locked.
- ZIP/CBZ import limits (size, count, traversal, absolute paths, symlinks, ADS).
- Image decode limits (600 MP).
- Provider error surfacing; API keys in OS keyring, redaction test.

## Stage 4 reliability changes
- Per-document autosave/atomic session writes (temp + rename in `write_multi`).
- `mark_saved` merges into the multi-session instead of clobbering it.
- `mark_clean_exit` no longer deletes dirty per-document autosaves (recovery of
  unsaved documents survives a normal close of another document).
- Failed `doc_recover` does not leave the live slot empty while a tab exists;
  `doc_open_*` already restore the previous document on failure.
- Memory policy never evicts unsaved documents (clean + saved only).

## Invariants
- Closing a document discards its autosave and session entry.
- Saving a document removes its autosave and marks its session entry clean.
- Recovery does not silently overwrite a newer main project: `recover_doc` backs
  up the original project directory before loading the autosave.

## Not tested / limitations
- Disk-full during project save/autosave not re-injected this stage (export
  disk-full is covered). The code path is the same atomic writer.
- Corrupt `session.json` falls back to defaults (empty docs) — no crash, but the
  GUI path for a corrupt session was not exercised.
- Panic/error boundaries: no new global error boundary added.
- Windows/macOS runtime reliability NOT TESTED.
