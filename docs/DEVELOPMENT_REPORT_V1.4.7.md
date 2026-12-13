# Отчёт о разработке v1.4.7

Дата: 2026-12-13. База: опубликованный v1.4.5 (`519a685`) + verification commit
`3e0f8cb`. Ветка: `feature/v1.4.7-ocr-platform-quality`.

## A. Git

- Repository: `https://github.com/Pavel1778/translate-manga`
- Исходный HEAD/`origin/main`: `3e0f8cb` (v1.4.5 + verification coverage)
- Проверка коллизии: `v1.4.7` не была занята; releases v1.4.0–v1.4.5 сохранены.
- Backup: `/tmp/backup-v1.4.7-pre.bundle` (`--all`), tag
  `backup/v1.4.7-base` → `3e0f8cb`.
- Ветка работы: `feature/v1.4.7-ocr-platform-quality`.
- Теги 1.4.5 и старше не перезаписывались; force push не использовался.

## B. OCR

Движок: Tesseract 5.5.0 LSTM, `chi_sim`/`chi_tra`/`chi_sim_vert`/`chi_tra_vert`,
`jpn`/`jpn_vert`, `kor`, `rus`, `eng`; preprocessing v1.4.2–v1.4.5 сохранён.

Исправлено:

1. **Punctuation scoring.** `weighted_score` считает только alphanumeric/CJK
   глифы и умножает на долю реальных глифов. `格 | 头 ，` больше не обгоняет
   чистое короткое чтение.
2. **Vertical script guard.** `chi_auto` не меняет скрипт, если sim/tra дают
   одинаковое число CJK-глифов и упрощённое чтение читаемо (conf ≥ 50, ≥2
   глифа). `中国文字` остаётся упрощённым; `中國文字` больше не выбирается.

Benchmark: `docs/acceptance-v1.4.7/OCR_BENCHMARK.md`.
CER: title 1.107 (sim) → 0.393 (auto); bubble 0.167; credits 0.000; vertical
JP 0.000; vertical CN 0.250 → **0.000**; outlined caption 0.500 (OPEN).

Внешние движки: RapidOCR и `tessdata_best` повторно не дали выигрыша на
проблемных случаях (v1.4.5 evidence), не интегрированы.

## C. Translation

- Argos direct `zh→ru`/`ja→ru` отсутствуют; pivot через English обязателен.
- Реальные 8 ignored-тестов PASS (174 с): zh→ru, ja→ru, абзацы, длинный
  диалог, глоссарий, backend-cancel.
- Качество: смысл/порядок/абзацы сохранены, но формулировки буквальные.
  `docs/acceptance-v1.4.7/TRANSLATION_BENCHMARK.md`.
- Direct-модели не добавлены: требуют конвертации CTranslate2 и сотен МБ.

## D. IME

Реальная композиция IBus 1.5.32 под Xvfb, WebKitGTK:

- Pinyin: `nihao` → **你好** (кандидаты, commit);
- Hangul: режим Hangul (`xdotool key Hangul`) → `gksrmf` → **한글**;
- Mozc: `Zenkaku_Hankaku` → `nihongo` → **日本語**;
- Escape отменяет preedit, Ctrl+Enter коммитит блок, Ctrl+Z удаляет;
- корейский требует CJK-шрифт; с Noto Sans CJK KR отображается корректно.

Evidence: `docs/acceptance-v1.4.7/IME.md`, `v147_ime_*.png`.
Windows/macOS IME — NOT TESTED.

## E. Windows

- `/dev/kvm` отсутствует, Windows desktop/VM недоступен.
- Добавлен `.github/workflows/windows-installer.yml`: NSIS build на
  `windows-latest`, проверка `.exe`, silent install/uninstall smoke, artifact.
- Workflow **PASS** (run 49106223225): NSIS 4 745 278 байт, silent install и
  uninstall прошли; артефакт `windows-nsis-installer`.
- **GUI acceptance: BLOCKED.** Windows Rust CI и NSIS install-smoke —
  единственные автоматические Windows-проверки; GUI не проверялся.
  Подробно — `docs/acceptance-v1.4.7/WINDOWS.md`.

## F. Linux

- DEB 1.4.7 установлен и запущен под Xvfb; ZIP-импорт 20 страниц.
- AppImage 1.4.7 запущен под Xvfb.
- GUI export: 20 JPEG + ZIP с 20 записями в порядке.
- Evidence: `v147_deb_launch.png`, `v147_appimage_launch.png`,
  `v147_gui_export_20_pages.png`, `v147_launch.png`.

## G. Security

- `zip 2.6.1` → **9.9.0** (устранены critical/high RUSTSEC path traversal,
  symlink, SUID, AES); `serde_json` → 1.0.157.
- `cargo audit`: **0 vulnerabilities**; 11 unmaintained/yanked warnings.
- `npm audit --audit-level=high`: 0.
- Secret scan/config: 15/15 PASS.
- Updater signing: BLOCKED.
- Подробно: `docs/acceptance-v1.4.7/SECURITY_AUDIT.md`.

## H. Data integrity

- 82-page project save/open: save 29.1 с, open 12.6 с, 800×41 240, 1 item,
  6 meta keys.
- Export 6 formats (82 pages): jpg-parts 48.9 с, jpg-long 47.2 с, png 28.5 с,
  zip 53.8 с, cbz 44.1 с, folder 27.7 с; Unicode archive names.
- Archive security tests: 25 PASS (traversal/symlink/bomb/duplicates).
- Undo/Redo OCR-рамок и dirty-state — регрессия v1.4.5.

## I. Performance

`docs/acceptance-v1.4.7/PERFORMANCE.md`:

| Pages | Import | PNG export | Peak RSS |
| ---: | ---: | ---: | ---: |
| 20 | 146 ms | 337 ms | 203 MB |
| 50 | 354 ms | 855 ms | 452 MB |
| 82 | 578 ms | 1 353 ms | 682 MB |
| 100 | 708 ms | 1 708 ms | 807 MB |

OCR 20 pages: 18.4 s, 921 ms/page, 39 regions, 3 empty, 0 failures.
Compared with v1.4.5 (19.2 s), v1.4.7 is slightly faster; scoring adds no extra
OCR passes.

## J. Tests

| Check | Result |
| --- | --- |
| `npm test -- --run` | **322 passed / 44 files** |
| `npx tsc --noEmit` | PASS |
| `npm run build` | PASS |
| `npm audit --audit-level=high` | 0 vulnerabilities |
| `cargo fmt --check` | PASS |
| `cargo clippy --all-targets -- -D warnings` | 0 warnings |
| `cargo test --locked` | **225 passed, 0 failed, 32 ignored** |
| `cargo audit` | **0 vulnerabilities**, 11 warnings |
| `verify_release.py --config-only` | **15/15 PASS** |
| real OCR 82 pages | PASS (188 regions, 18 empty, 0 failures) |
| real save/open 82 pages | PASS |
| real export 6 formats | PASS |
| real offline MT | **8 passed** |
| IME GUI | Linux Pinyin/Hangul/Mozc PASS |

## K. Release

- Версия: 1.4.7.
- DEB: `releases/1.4.7/zato-pereveli-studio_1.4.7_amd64.deb`
  (SHA256 `5801aa3f4774021aa8f9d1e0dae20e0e3fe2988dcae9d8ef07949c30806e055e`).
- AppImage: `releases/1.4.7/zato-pereveli-studio_1.4.7_amd64.AppImage`
  (SHA256 `d9c8fdd7e795e954aaa94a93243e752650ebdeb0562d9bd7809919324f53a938`).
- SHA256: `releases/1.4.7/SHA256SUMS.txt`.
- Tag/Release: tag `v1.4.7` на tagged HEAD, GitHub Release `v1.4.7` с DEB,
  AppImage, SHA256SUMS, KNOWN_LIMITATIONS и release notes.
- Linux CI `main` `ce271ba` run 49106224620 — success.
- Windows NSIS: CI run 49106223225 — success; artifact 4 745 278 bytes;
  silent install/uninstall smoke PASS. GUI не проверен (headless runner),
  поэтому NSIS не прикладывается к релизу как «проверенный Windows GUI».
  Подробно — `docs/acceptance-v1.4.7/WINDOWS.md`.
- Скачанные release assets проверяются по SHA256 после публикации.

## L. Handoff / открытые проблемы

- `抬头` / outlined decorative glyphs — OPEN; нужен специализированный CJK
  backend.
- Windows GUI/NSIS acceptance — BLOCKED (нет desktop/VM); NSIS build/smoke — CI.
- Windows/macOS IME — NOT_TESTED.
- Pivot-перевод — PARTIAL/OPEN (буквальный).
- Updater signing — BLOCKED.
- Unmaintained/yanked Rust crates — ACCEPTED (нет patched-релизов).
- Корейский/китайский требуют CJK-шрифт.
