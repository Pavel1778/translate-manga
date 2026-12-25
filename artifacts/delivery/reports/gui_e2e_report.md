# GUI E2E report — v1.6.1

Commit: `58ca178` (+ release-artifact commit). Platform: Linux, Xvfb 1600×1000×24,
Tauri v2 / WebKitGTK. Artifacts below are from the **1.6.1** build.

## Method
- Ran the **built artifacts**: the `.deb` (installed) and the `.AppImage` (extraction mode),
  not the dev server.
- Automated with `xdotool` (real clicks/keys) + `import` screenshots + ImageMagick
  `compare -metric AE` to prove a change actually happened (not just DOM presence).
- Backend behaviour (persistence/recovery, export) is asserted by the Rust integration
  tests; GUI is exercised by scripted interaction and screenshots.

## Scenarios verified (runtime)

| # | Scenario | Method | Evidence | Result |
|---|---|---|---|---|
| 1 | App launch (start screen) | AppImage launch | `smoke_start_screen.png` (1.6.0) / start screen on 1.6.1 | PASS |
| 2 | Import chapter 70 | launch with path arg | status bar `Страница: 1/85 · 800×862`, `appimage_chapter70.png` | PASS (85 pages) |
| 3 | Compare Original/Result ("До/После") | xdotool click (1172,71) | divider + tooltip, AE diff 37 599 px, `gui_compare_mode.png` | PASS |
| 4 | Page navigation (scroll) | xdotool `Page_Down` ×3 | AE diff 719 920 px | PASS |
| 5 | Jump to last page | xdotool `End` | status bar `85/85`, `gui_page85.png` | PASS |
| 6 | Workspace persistence | read `session.json` | `compareMode:true, page:84, pageY:40660` reflect the run | PASS |
| 7 | Project save/load | Rust `tests/selftest.rs::project_save_load_roundtrip_preserves_content` | test PASS | PASS (backend) |
| 8 | Autosave + recovery | `tests/selftest.rs::per_document_autosave_and_recovery_roundtrip` | test PASS | PASS (backend) |
| 9 | Export correctness | `tests/selftest.rs::export_matrix_writes_valid_files` + chapter runs | test PASS + `proba/final`, `translate-all` PDF/PNG | PASS (backend) |
| 10 | Import robustness (bad ZIP / traversal) | code audit + unit path tests | `archive.rs::safe_relative_path` rejects `..`/abs/drive/symlink | PASS (code) |

## Defects found
- None blocking in v1.6.0→1.6.1 (no source logic changed this cycle; version/metadata only).
- Known limitation (unchanged): automatic OCR ceiling on stylised/partial bubbles
  (chapter 69: 4 restored regions). Not a GUI defect.

## Not automated (honest)
- Full button-by-button WebDriver suite (tauri-driver + WebKitWebDriver) was **not** set up.
  OCR/translate/save/export button flows are covered by backend integration tests and the
  headless pipeline runs; the GUI was verified by launch + import + compare + navigation +
  persisted session. This is a *partial* GUI E2E, not exhaustive.

## Repro
```bash
APPIMAGE_EXTRACT_AND_RUN=1 DISPLAY=:99 ZPS_DATA_DIR=/tmp/x \
  zato-pereveli-studio_1.6.1_amd64.AppImage proba/original/Глава_70
DISPLAY=:99 xdotool key End            # → page 85
DISPLAY=:99 xdotool mousemove 1172 71 click 1   # toggle До/После
```
