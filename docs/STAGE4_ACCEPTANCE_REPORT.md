# Stage 4 acceptance report

Date: 2026-12-14 · Base HEAD `186d507` · Version 1.4.9 · Branch `main`.

## Git
- New local commits: see `git log`. Push/PR/tag/release not performed.
- Working tree clean after commits; `v1.4.9` untouched.

## Automated tests (final cycle)
- `npx tsc --noEmit` — PASS
- `npx vitest run` — 415 / 57 files PASS (incl. `aiIsolation` 7, `docTabs` 5,
  `DocumentTabs` 3)
- `npm run build` — PASS
- `cargo test --locked` — see result (documents 6, exporter 7, psd 3, + existing)
- `cargo clippy --all-targets --locked` — 0 warnings
- `cargo fmt --check` — PASS

## GUI acceptance (Xvfb, real release binary)
| Scenario | Result |
| --- | --- |
| Open document, edit (dirty) | PASS |
| Per-document autosave file written (`autosave-<docId>.zpproj`) | PASS |
| Session v2 written (`docs[]`, clean=false) | PASS |
| `kill -9` (crash), relaunch | PASS |
| Recovery modal lists the unsaved document | PASS |
| Restore → document content + dirty restored | PASS |

Evidence: `docs/acceptance-stage4/` (screenshots + `session-v2.json.txt`).

## Not GUI-verified (honest)
- Simultaneous restore of 2+ documents (implementation present; only 1-doc crash
  restore driven in GUI).
- AI request isolation race (switching mid-request): unit-tested, not GUI-race
  deterministic.
- Memory eviction→reload under 6+ documents: implemented, safety-tested, not GUI.
- Windows/macOS GUI, NSIS runtime: NOT TESTED.

## Registry
`docs/MASTER_ISSUE_REGISTRY.md` — 201 items (was 193). New: MD-PERSIST-01,
MD-SESSION-01, MD-SAVE-ISO-01, AI-ISO-01, AI-ISO-02, MEM-LRU-01, MEM-PROF-01.
Counts verified by script: VERIFIED 53, FIXED 88, OPEN 3, PARTIAL 24, NOT TESTED 5,
DEFERRED 25, WONTFIX 3.

## Verdict
**READY WITH OPEN ISSUES.** Per-document autosave, multi-document session and crash
recovery work and are verified end-to-end for a real document; AI request
isolation and the safe memory policy are implemented and unit-tested. Remaining
open items are multi-document GUI restore of several docs, eviction/reload GUI,
platform (Windows/macOS) acceptance, and per-document workspace/viewport restore.
