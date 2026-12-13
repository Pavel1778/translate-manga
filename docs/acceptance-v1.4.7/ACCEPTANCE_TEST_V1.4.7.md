# Acceptance test — v1.4.7

Linux container, Xvfb 1600×1000, release build, Tesseract 5.5.0, IBus 1.5.32.

## OCR

- Benchmark: `docs/acceptance-v1.4.7/OCR_BENCHMARK.md`.
- Traditional title `本漫畫…免費` preserved (chi_tra, conf 93.3).
- Simplified bubble/credits unchanged (CER 0.167 / 0.000).
- Vertical Chinese `中国文字`: auto no longer rewrites it as `中國文字`
  (CER 0.250 → 0.000).
- Punctuation no longer inflates scoring (`weighted_score_does_not_reward_punctuation_clutter`).
- Outlined `抬头`: still OPEN; documented in the benchmark.

## GUI (Linux)

- `v147_launch.png` — ZIP import, 20 pages, v1.4.7.
- `v147_gui_export_20_pages.png` — export modal, 20 pages, ZIP path.
- Actual files: 20 JPEG `001…020` (FF D8) + `gui-chapter.zip` with 20 ordered
  JPEG entries.
- `v147_deb_launch.png`, `v147_appimage_launch.png` — installed DEB and AppImage.

## IME (real composition, not clipboard)

Details and procedures: `docs/acceptance-v1.4.7/IME.md`.

- Pinyin: `nihao` → **你好** (`v147_ime_pinyin_*.png`).
- Hangul: `gksrmf` + Hangul key → **한글** (`v147_ime_hangul_*.png`).
- Mozc: `nihongo` + Zenkaku → **日本語** (`v147_ime_mozc_*.png`).
- Escape cancels preedit (`v147_ime_escape_cancel.png`); Ctrl+Enter commits the
  block (`v147_ime_block_commit.png`); Ctrl+Z removes it (`v147_ime_undo.png`).
- Windows/macOS IME: NOT TESTED.

## Translation

- `docs/acceptance-v1.4.7/TRANSLATION_BENCHMARK.md`.
- 8 ignored tests PASS: zh→ru, ja→ru, paragraphs, long dialogue, glossary,
  backend cancellation.
- Pivot is literal; no direct Argos zh→ru/ja→ru models exist.

## Security

- `docs/acceptance-v1.4.7/SECURITY_AUDIT.md`.
- `zip 2.6.1` → 9.9.0, `serde_json` → 1.0.157.
- `cargo audit`: 0 vulnerabilities; 11 unmaintained/yanked warnings.
- `npm audit --audit-level=high`: 0.
- Secret scan/config: 15/15 PASS.

## Data integrity

- 82-page project save/open: 24.9 s / 12.4 s, 800×41 240, 82 pages, 1 item,
  6 meta keys.
- Export all 6 formats from the real 82-page chapter, Unicode archive names,
  real JPEG/PNG files.
- Undo/Redo and dirty-state covered by existing v1.4.5 suites and GUI evidence.

## Stress

`docs/acceptance-v1.4.7/PERFORMANCE.md`: 20/50/82/100 pages, import
146/422/693/685 ms, export 338/843/1415/1660 ms, RSS 200/441/674/790 MB.

## Blocked / not tested

- **Windows GUI/NSIS**: no Windows desktop/VM (`/dev/kvm` absent). Added
  `.github/workflows/windows-installer.yml` (NSIS build + silent
  install/uninstall smoke + artifact). GUI acceptance remains BLOCKED.
- **Updater signing**: no keys — BLOCKED.
- **Windows/macOS IME**: NOT TESTED.
- **Outlined decorative glyphs**: OPEN.
- **Literary pivot quality**: PARTIAL.
