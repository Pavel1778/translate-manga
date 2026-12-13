# Отчёт о разработке v1.4.8

Дата: 2026-12-13. База: опубликованный v1.4.7 (`57e2142`).
Ветка: `feature/v1.4.8-ocr-quality`.

## A. Git

- Repository: `https://github.com/Pavel1778/translate-manga`
- Исходный HEAD / `main` / `origin/main`: `57e2142` (v1.4.7)
- Коллизия: v1.4.8 не была занята; теги v1.4.6/v1.4.7 не изменялись.
- Backup: `/tmp/backup-v1.4.8-pre.bundle` (`--all`), tag
  `backup/v1.4.8-base` → `57e2142`.
- Коммиты: `7d7efc1` (OCR caption fix) + документация/артефакты.
- Финальный HEAD и tag `v1.4.8`: tagged HEAD (см. финальный отчёт).
- Рабочее дерево: чистое.

## B. Исправленный дефект

### `抬头` / обводочная вертикальная подпись

Инструментированы все варианты и PSM. Реальная причина:

- `chi_sim_vert` PSM 5 на original: `7\n抬头`, где `7` имеет confidence **0**;
- 2× upscaled `chi_sim_vert`: `襄记\n把六`, score 1.65 — выигрывал;
- horizontal: `格 | 头 ，` (score 0.65), `始 說` (0.73).

Исправление (не порог confidence одного движка):

1. При сборке TSV zero-confidence однобуквенные **не-CJK** слова удаляются,
   если в блоке есть CJK-текст. `7` исчезает; одиночный реальный `国`
   сохраняется.
2. Для узких высоких колонок (≤120×320) запускается только вертикальная модель
   и только варианты original/contrast. Binarize/upscale не могут придумать
   лишние глифы. Горизонтальный проход остаётся fallback, если вертикальная
   модель не установлена.

Результат app pipeline: **`抬头`**, conf 23.7, CER **0.000**.
GUI (реальная рамка на стр. 004): **`抬\n头`**, conf **57 %**, 1515 мс.

## C. OCR benchmark — v1.4.7 vs v1.4.8

`docs/acceptance-v1.4.8/OCR_BENCHMARK.md` (11 случаев).

| Case | v1.4.7 | v1.4.8 |
| --- | ---: | ---: |
| Outlined `抬头` | 0.500 (`格/头`) | **0.000 (`抬头`)** |
| Traditional title | 0.393 | 0.393 |
| Simplified bubble | 0.167 | 0.167 |
| Credits | 0.000 | 0.000 |
| Vertical Chinese | 0.000 | 0.000 |
| Vertical Japanese | 0.000 | 0.000 |
| Chinese horizontal | — | 0.000 |
| Japanese horizontal | — | 0.000 |
| Korean | — | 0.000 |
| Russian | — | 0.158 |
| English | — | 0.038 |

Русский CER 0.158 — Latin/Cyrillic путаница в `OCR`; английский 0.038 —
отсутствующая финальная точка. Новых регрессий нет.

## D. Регрессии

- `ocr_region_reads` — 4 PASS: vertical JP/CN, auto Simplified vertical, `抬头`.
- `real_chapter_region_ocr` — 3 PASS: title (chi_tra conf 93.3), bubble, credits.
- `real_chapter_page_ocr` — 2 PASS.
- `inverted_chinese_fixture_is_read` — PASS.
- OCR Undo/Redo, dirty-state, сохранение рамок, batch OCR, export — код не
  изменялся; покрыты suite v1.4.7.

## E. Тесты

| Проверка | Результат |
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

## F. Производительность

| Pages | Import | PNG export | Peak RSS |
| ---: | ---: | ---: | ---: |
| 20 | 146 ms | 340 ms | 207 MB |
| 50 | 357 ms | 848 ms | 451 MB |
| 82 | 704 ms | 1 355 ms | 667 MB |
| 100 | 717 ms | 1 662 ms | 804 MB |

OCR 20 pages: **18.7 s**, 935 ms/page, 39 regions, 3 empty, 0 failures.
Изменение выбора кандидатов не влияет на import/export; отличия от v1.4.7 —
в пределах вариации среды.

## G. Новые зависимости

Нет. Используются Tesseract 5.5.0 и существующие модели; тяжёлые OCR-backend
не добавлялись.

## H. Release

- Версия: 1.4.8.
- DEB: `releases/1.4.8/zato-pereveli-studio_1.4.8_amd64.deb`
  SHA256 `0f7a6a85f74751edff89f7dc49dd21a5fd3700e6c9cb58ee0b5c1df4336399a1`.
- AppImage: `releases/1.4.8/zato-pereveli-studio_1.4.8_amd64.AppImage`
  SHA256 `b0083703eed81666b85e8f6f0b9e00c2df0820516a638c5aa54879a0f924f2ae`.
- SHA256SUMS: `releases/1.4.8/SHA256SUMS.txt`.
- GUI: `v148_caption_gui.png` — `抬头`, conf 57 %; `v148_launch.png`,
  `v148_deb_launch.png`, `v148_appimage_launch.png`.
- Tag/Release/HEAD: tag `v1.4.8` на tagged HEAD, GitHub Release с DEB,
  AppImage, SHA256SUMS, KNOWN_LIMITATIONS, release notes.

## I. Оставшиеся проблемы

- **Windows GUI:** BLOCKED (нет desktop/VM); NSIS build/install-smoke — CI.
- **Windows/macOS IME:** NOT TESTED.
- **Updater signing:** BLOCKED.
- **Pivot-перевод:** буквальный.
- **Произвольные декоративные шрифты:** model-limited; исправлен конкретный
  класс узких вертикальных подписей.
- **Unmaintained/yanked Rust crates:** ACCEPTED (нет patched-релизов).

**Статус: RELEASED — WITH LIMITATIONS.**
