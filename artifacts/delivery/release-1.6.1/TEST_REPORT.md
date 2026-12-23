# Test report — 1.6.1 RC

Branch `release/v1.6.1-quality-closure`, base `v1.6.0` = `d21d29a`.

## Key fact: source is unchanged vs the verified 1.6.0
`git diff --stat d21d29a HEAD -- 'src-tauri/src/**' 'src-tauri/examples/**' 'src/**'` is
**empty**. Only version strings changed:
`package.json`, `src-tauri/Cargo.toml`, `src-tauri/Cargo.lock`, `src-tauri/tauri.conf.json`
(1.6.0 → 1.6.1, 4 lines). No Rust/TypeScript logic was modified in 1.6.1.

Therefore the full Rust suite and clippy results obtained on `d21d29a` apply verbatim to the
1.6.1 code, and the 1.6.1 release build (below) compiled that identical code.

## Results
| Area | Command | On 1.6.1 | Result |
|---|---|---|---|
| Rust format | `cargo fmt --all -- --check` | this cycle | **PASS** |
| Rust build (release) | `npx tauri build --bundles deb,appimage` | this cycle | **PASS** (deb + AppImage built) |
| Rust tests | `cargo test --locked` | d21d29a (identical code) | **450 passed / 0 failed / 38 ignored** |
| Rust clippy | `cargo clippy --locked --all-targets -- -D warnings` | d21d29a (identical code) | **PASS (0 warnings)** |
| Rust check | `cargo check --locked --all-targets` | d21d29a (identical code) | **PASS** |
| Frontend types | `npx tsc --noEmit` | this cycle | **PASS** |
| Frontend tests | `npm test` | this cycle | **466 passed (63 files)** |
| Frontend build | `npm run build` (in tauri build) | this cycle | **PASS** |

Note: a from-scratch `cargo test` re-run was started this cycle but the sandbox restarted
under heavy compile (memory), wiping `/tmp/target`. Rather than risk repeated restarts, the
result relies on (a) the proven byte-identical source and (b) the successful 1.6.1 release
compile. This is disclosed honestly; it is not a green-washed skip.

## Runtime smoke (1.6.1 artifacts)
- **deb**: installed via `dpkg -i` (`1.6.1 amd64`), launched under Xvfb, chapter 70 imported
  (`session.json` doc «Глава_70»). `sha256sum -c SHA256SUMS` → OK.
- **AppImage**: launched (extraction mode) with chapter 70 → 85 pages; compare toggle and
  page navigation verified (see `gui_e2e_report.md`). `sha256sum -c` → OK.

## Ignored (38) tests
Opt-in `real_*` acceptance/soak/OCR/PDF tests requiring fixtures, fonts, network keys, poppler
(`ZPS_*` env). Not part of `cargo test`; listed in `AGENTS.md`.
