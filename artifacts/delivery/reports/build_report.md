# Build report — Manga Translation Studio 1.6.0

## Environment
- OS: Linux (Debian 13, container, x86_64)
- Rust: rustc/cargo 1.100.1 (stable), `CARGO_TARGET_DIR=/tmp/target`
- Node: v24.22.3, npm (lockfile `package-lock.json`)
- Tauri v2 + React 19 + TypeScript + Konva
- Native deps: webkit2gtk-4.1, gtk-3, librsvg2, libayatana-appindicator3, libssl,
  `cmake` (for `sentencepiece-sys`/`ct2rs` offline-MT), tesseract 5.5 (chi_sim/jpn/kor/eng)

## Commands and results
| Step | Command | Result |
|---|---|---|
| Rust format | `cargo fmt --all -- --check` | PASS |
| Rust check (all targets) | `cargo check --locked --all-targets` | PASS (example: 4 dead-code warnings only) |
| Rust clippy | `cargo clippy --locked --all-targets -- -D warnings` | PASS (9 lib + 11 example style lints fixed, not suppressed) |
| Rust tests | `cargo test --locked` | see test_report.md |
| Frontend deps | `npm ci` | PASS |
| Frontend types | `npx tsc --noEmit` | PASS |
| Frontend tests | `npm test` | 466 passed (63 files) |
| Frontend build | `npm run build` (tsc + vite) | PASS, `dist/` produced |
| Release bundle | `npx tauri build --bundles deb` | PASS — `zato-pereveli-studio_1.6.0_amd64.deb` (13.76 MiB) |

## Notes
- Release compile builds CTranslate2 (`ct2rs`) + sentencepiece natively; needs `cmake` and a C++ compiler.
- AppImage bundling needs `/dev/fuse` (absent in this container); deb bundling does not. The deb is the
  supported RC artifact for this environment. AppImage remains buildable via
  `scripts/package_appimage_container.sh` on a FUSE-capable host.
- The RC deb was built from the final source tree (post clippy fixes) and then installed and smoke-tested
  (see release_report.md).
