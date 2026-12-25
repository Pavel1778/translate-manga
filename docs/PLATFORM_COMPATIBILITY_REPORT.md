# Platform compatibility report

Date: 2026-12-13 · Stage 3 · version 1.4.9

Environment: Linux sandbox only. No Windows/macOS GUI, no wine, no makensis, no
MSVC target, no KVM desktop. This report records what was actually checked and
what remains blocked — it does not claim cross-platform GUI acceptance.

## Linux (verified)

| Level | Result |
| --- | --- |
| Compilation | `cargo check`/`cargo test` PASS |
| Packaging config | `deb`, `appimage`, `nsis` targets in `tauri.conf.json` |
| Runtime smoke | Release binary launched under Xvfb; opened chapters, multi-doc tabs, export, cancel |
| GUI acceptance | Multi-document, export atomic/cancel, OCR/translation (Stage 2) — PASS |
| Keyring | gnome-keyring secret-service works; key persists across restart |
| IME | previously validated (IBus Pinyin/Hangul/Mozc) in v1.4.7 — not re-run this stage |
| File dialogs | GTK folder/file choosers used for open/save/export |

## Windows (NOT TESTED — blocked)

- Compilation: not run (no Windows target/toolchain here).
- Installer (NSIS): not run (no makensis / Windows runner).
- Installer smoke: not run.
- Real GUI acceptance: **NOT TESTED**.

Static facts checked:
- `.github/workflows/windows-installer.yml` builds NSIS on `windows-latest`,
  asserts the artifact, and does a silent install/uninstall smoke test.
- `scripts/windows-smoke-test.ps1` checks PE machine type, WebView2, double
  launch and uninstall leftovers.
- `tauri.conf.json`: `bundle.targets` includes `nsis`; NSIS languages
  `["Russian"]`, `installMode: currentUser`, `compression: lzma`; version 1.4.9;
  identifier `me.zato.perevereli.studio`.

## macOS (NOT TESTED — blocked)

- No macOS runner. Build config and keychain path present in code; not verified.
- Not claimed as supported GUI acceptance.

## Updater (E3)

- Signing requires a production key/minisign secret that is not available here.
- Prepared requirement list: a signing keypair, `tauri.conf.json`
  `plugins.updater.pubkey`, the private key stored as a CI secret, and a
  signed `latest.json`. No fake keys or certificates were created.

## Cross-compilation note

`cargo build --target x86_64-pc-windows-msvc` and AppImage FUSE packaging are not
performed here; cross-compilation is never reported as GUI acceptance.
