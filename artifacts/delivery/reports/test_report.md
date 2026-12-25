# Test report — 1.6.0 (final commit)

All commands run on the final source tree (post clippy fixes, version 1.6.0).

## Rust
| Suite | Result |
|---|---|
| `cargo fmt --all -- --check` | PASS |
| `cargo check --locked --all-targets` | PASS |
| `cargo clippy --locked --all-targets -- -D warnings` | PASS (0 warnings) |
| `cargo test --locked` — lib | **446 passed, 0 failed, 38 ignored** |
| `cargo test --locked` — tests/cli_pipeline.rs | 1 passed |
| `cargo test --locked` — tests/selftest.rs | 3 passed |
| **Total** | **450 passed, 0 failed, 38 ignored — EXIT 0** |

The 38 ignored tests are the `real_*` acceptance/soak/OCR/PDF tests that require external
fixtures, fonts, network keys or poppler; they are opt-in via env vars and listed in
`AGENTS.md`. They are NOT run in CI-style `cargo test`.

## Frontend
| Step | Result |
|---|---|
| `npm ci` | PASS |
| `npx tsc --noEmit` | PASS |
| `npm test` (vitest) | **466 passed (63 files)** |
| `npm run build` (tsc + vite) | PASS |

## Integration / acceptance
- Chapter 70 curated pipeline: 23/23 translated, 23/23 fit, visual QA 0 damage — see integration_report.md.
- Live Gemini auto-translation: 3/3 bubbles — see integration_report.md.
- Installed RC smoke test: launch + chapter import (85 pages) — see release_report.md.

## Notes
- Clippy fixes applied (not suppressed) in `chapter.rs`, `cleaner.rs`, `page_analysis.rs`,
  `render.rs`, `translation.rs` and the `chapter69_pipeline` example (9 lib + 11 example lints).
- `cargo clippy --all-targets` also covers the example driver; that is why the example was cleaned too.
