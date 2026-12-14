# Live testing log (v1.5.0)

| # | Date | Scenario | Result | Notes |
| --- | --- | --- | --- | --- |
| L1 | 2026-12-14 | Install DEB 1.5.0 (`dpkg -i`) | PASS | version 1.5.0 |
| L2 | 2026-12-14 | Launch installed app (no args) | PASS | start screen, no crash |
| L3 | 2026-12-14 | Launch with chapter folder (2 pages) | PASS | renders JP+EN page, v1.5.0 shown |
| L4 | 2026-12-14 | Multi-path 3 chapters (Stage 5/6 evidence) | PASS | ordered tabs |
| L5 | 2026-12-14 | 51 rapid A/B/C switches | PASS | no IndexSizeError (Stage 6) |
| L6 | 2026-12-14 | 8 saved projects eviction | PASS | resident 6, evicted 1 |

## Not yet run (real chapters / AI)
- OCR→AI→translate→export on a real chapter with a provider key.
- Vertical CJK on real pages; decorative glyphs.
- Export matrix on release build; crash recovery on release build.
These require real fixtures/keys and are queued for manual live testing.
