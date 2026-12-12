# Готовность к релизу v1.4.2

## Вердикт

**READY — NOT PUBLISHED** на момент подготовки. Обновляется после релиза.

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
| Windows Rust CI | ожидает push |
| Windows GUI/NSIS | BLOCKED |
| Updater signing | BLOCKED |
| Linux DEB/AppImage | ожидает сборки |
| SHA256 | ожидает сборки |
| Секреты | PASS (scan + verify_release) |

## Артефакты

`releases/1.4.2/`: DEB, AppImage, `SHA256SUMS.txt`, `RELEASE_NOTES.md`,
`KNOWN_LIMITATIONS.md`.

## Ограничения

- Декоративные шрифты Tesseract всё ещё путает (画→书/另).
- Внешний OCR-движок не интегрирован.
- Windows GUI/NSIS не проверялся.
- Updater не подписан.
- GUI-экспорт до файлов не автоматизирован.
- Качество pivot на длинных текстах не измерено.
