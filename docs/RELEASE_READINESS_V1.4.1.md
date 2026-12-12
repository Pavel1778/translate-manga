# Готовность к релизу v1.4.1

## Вердикт

**READY — NOT PUBLISHED** на момент подготовки. Обновляется после GitHub Release.

## Release Gate

| Условие | Статус |
| --- | --- |
| v1.4.0 и v1.3.2 сохранены | PASS |
| Ветка интеграции создана | PASS — `feature/v1.4.1-integration` |
| Восстановлены изменения v1.3.3 | PASS (reconstructed) |
| Dirty-флаг | PASS |
| Frontend tests | PASS — 298 |
| Rust tests | PASS — 193 + 15 ignored |
| TypeScript / build | PASS |
| `cargo fmt --check` | PASS |
| Clippy | PASS — 0 |
| `npm audit` | PASS — 0 |
| Vertical CJK OCR | PASS |
| Offline pivot | PASS |
| Gemini | PASS |
| OpenRouter | BLOCKED — 402 |
| GUI основные сценарии | PASS |
| GUI export files | PARTIAL |
| Windows Rust CI | ожидает push |
| Windows GUI/NSIS | BLOCKED |
| Updater signing | BLOCKED |
| Linux DEB/AppImage | ожидает сборки |
| SHA256 | ожидает сборки |
| Секреты | PASS |

## Артефакты

`releases/1.4.1/`:

- `zato-pereveli-studio_1.4.1_amd64.deb`
- `zato-pereveli-studio_1.4.1_amd64.AppImage`
- `SHA256SUMS.txt`
- `RELEASE_NOTES.md`
- `KNOWN_LIMITATIONS.md`

## Ограничения

- Windows GUI и NSIS не запускались.
- OpenRouter: 402 Insufficient credits.
- Updater не подписан.
- GUI-экспорт проверен до диалога; форматы — Rust-тестами.
- Ветка v1.3.3 отсутствует; изменения восстановлены по документации.
- Агент №2 не опубликовал ветку/PR; аудит выполнен агентом №1.
