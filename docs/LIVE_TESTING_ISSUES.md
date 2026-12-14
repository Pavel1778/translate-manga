# Live testing issue registry (v1.5.0)

Separate from `docs/MASTER_ISSUE_REGISTRY.md`; IDs `LT-*`. Status FIXED requires
a regression test + confirmation.

| ID | Date | Release | Platform | Severity | Summary | Status |
| --- | --- | --- | --- | --- | --- | --- |
| LT-001 | 2026-12-14 | 1.5.0 | Linux | P3 | Transient "Глава не открыта" tile toast during rapid multi-path open (cosmetic; canvas then renders) | OPEN (== TILE-NOTOPEN-01) |
| LT-002 | 2026-12-14 | 1.5.0 | Linux | P3 | No AppImage built in this environment (no FUSE; DEB published instead) | OPEN (packaging) |

No P0/P1/P2 defects were observed in the automated live-testing scenarios
executed so far (install, launch, chapter open, multi-doc switches, eviction).
