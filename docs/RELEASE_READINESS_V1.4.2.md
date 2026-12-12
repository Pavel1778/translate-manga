# Готовность к релизу v1.4.2

## Вердикт

**RELEASED — WITH LIMITATIONS.**

Опубликован: https://github.com/Pavel1778/translate-manga/releases/tag/v1.4.2
(тег `v1.4.2` → `c4ca980` → commit `fa8e5ae`). Теги 1.4.1 и старше не
перезаписывались. CI fa8e5ae — success (Linux/Windows/frontend/config).

## Release Gate

| Условие | Статус |
| --- | --- |
| v1.4.1 и предыдущие теги сохранены | PASS |
| Frontend tests | PASS — 306 |
| Rust tests Linux | PASS — 201 + 23 ignored |
| TypeScript / build | PASS |
| `cargo fmt --check` | PASS |
| Clippy | PASS — 0 |
| `npm audit` | PASS — 0 |
| Release config 15/15 | PASS |
| OCR preprocessing | PASS |
| Page OCR real pages | PASS (title PARTIAL) |
| Vertical CJK / inverted | PASS |
| Multi-region OCR | PASS |
| Offline zh→ru / ja→ru | PASS |
| Offline без сети | PASS |
| Старый ja_en пакет | PASS |
| LibreTranslate keyless message | PASS |
| GUI основные сценарии | PASS |
| GUI export to files | PARTIAL |
| Windows Rust CI | PASS — 200 PASS, 23 ignored (run 48991074377) |
| Windows GUI/NSIS | BLOCKED |
| Updater signing | BLOCKED |
| Linux DEB/AppImage | ожидает сборки |
| SHA256 | ожидает сборки |
| Секреты | PASS (scan + verify_release) |

## Артефакты

| Файл | Размер | SHA256 |
| --- | ---: | --- |
| `zato-pereveli-studio_1.4.2_amd64.deb` | 6 254 704 | `2e29fcecb23649474b3e4028d63e9088d9ec5c129038ff21ae89da7ffc32ed2c` |
| `zato-pereveli-studio_1.4.2_amd64.AppImage` | 97 200 632 | `3b3d5685dfdbbf82fcaffcdcbc18c547d898560333128e4d2459fd66bdc53e88` |

DEB/AppImage запущены под Xvfb с ZIP; `sha256sum -c` → OK. PR #10.

## Ограничения

- Декоративные шрифты Tesseract всё ещё путает (画→书/另).
- Внешний OCR-движок не интегрирован.
- Windows GUI/NSIS не проверялся.
- Updater не подписан.
- GUI-экспорт до файлов не автоматизирован.
- Качество pivot на длинных текстах не измерено.
