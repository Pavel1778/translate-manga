# Windows packaging evidence — v1.4.7

Real Windows runner (`windows-latest`), not a Linux cross-build.

Workflow: `.github/workflows/windows-installer.yml`
Run: https://github.com/Pavel1778/translate-manga/actions/runs/49106223225
Commit: `ce271ba` (v1.4.7 code)

## Steps that passed

1. `npm ci` + `npm run build`.
2. `npx tauri build --bundles nsis` with
   `RUSTFLAGS=-C target-feature=+crt-static` (matches ct2rs `/MT` and
   sentencepiece-sys; without it the link fails with LNK2038/LNK2005).
3. Installer artifact verification: `.exe` exists and is larger than 1 MB.
4. Silent install: `installer.exe /S`.
5. Installed executable found under
   `%LOCALAPPDATA%\Programs\zato-pereveli-studio\`.
6. Silent uninstall via `uninstall.exe /S`.
7. Artifact uploaded: `windows-nsis-installer`, **4 745 278 bytes**.

## What this proves

- The NSIS installer builds on a real Windows runner.
- Silent install places the application files and the uninstaller runs.

## What this does NOT prove

- No interactive Windows desktop GUI was available (`windows-latest` is
  headless, no `/dev/kvm`/VM here): OCR, translation, save/open, export and IME
  in the Windows GUI are **NOT TESTED**.
- Installer signing/updater is not configured.
- The NSIS artifact is kept as a CI artifact and is not attached to the GitHub
  release as a "verified Windows GUI" build.

**Status: NSIS build + install/uninstall smoke PASS; Windows GUI BLOCKED.**
