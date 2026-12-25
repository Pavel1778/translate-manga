# Release report — 1.6.0 (Release Candidate)

## Artifact
- Package: `zato-pereveli-studio_1.6.0_amd64.deb`
- Path (repo): `releases/1.6.0/zato-pereveli-studio_1.6.0_amd64.deb`
- Path (delivery): `artifacts/delivery/application/release-candidate/zato-pereveli-studio_1.6.0_amd64.deb`
- Size: 14 423 318 bytes (13.76 MiB)
- SHA256: `dec5591f0d763529895f654c60b81c368d331b73ace9aa0756ac9c0b44e08888`
- Platform: Linux x86_64 (Debian/Ubuntu family, Tauri v2 / WebKitGTK 4.1)
- Dependencies (deb): libwebkit2gtk-4.1-0, libgtk-3-0t64, libayatana-appindicator3-1, librsvg2-2

## Installation
```bash
sudo dpkg -i zato-pereveli-studio_1.6.0_amd64.deb
# if dependencies are missing:
sudo apt-get -f install
```

## Run
```bash
zato-pereveli-studio                # start screen (open chapter / project)
zato-pereveli-studio /path/to/chapter_folder   # open a chapter directly
```

## Smoke test (performed on the INSTALLED package, not debug build)
- Installed with `dpkg -i` — package registered as `zato-pereveli-studio 1.6.0 amd64`.
- Launched `/usr/bin/zato-pereveli-studio` under Xvfb (`1600x1000x24`, `ZPS_DATA_DIR=/tmp/...`).
- Start screen rendered (menu bar, tool rail, right panels, version `v1.6.0`). Screenshot:
  `artifacts/delivery/reports/smoke_start_screen.png`.
- Opened chapter 70 by path argument: status bar `Страница: 1 / 85 · 800×862`, strip `800 × 41041 px`,
  FPS 62, «Сохранено». Screenshot: `artifacts/delivery/reports/smoke_installed_chapter70.png`.
- Session state written to `$ZPS_DATA_DIR/session.json` (document `Глава_70`, kind `chapter`).
- Clean shutdown.

## Not verified in this environment (honest limits)
- AppImage build (needs `/dev/fuse`; not available here).
- Click-through of every GUI action (save project, OCR run, translate, export buttons) via automated
  input. These backend operations are covered by Rust integration tests and the headless pipeline run;
  the installed app was verified for launch + chapter import + rendering.
- Windows/macOS builds — NOT built or tested.
