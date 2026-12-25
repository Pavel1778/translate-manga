# Готовность к релизу v1.4.1

## Вердикт

**RELEASED — WITH LIMITATIONS.**

Опубликован: https://github.com/Pavel1778/translate-manga/releases/tag/v1.4.1
(тег `v1.4.1` → `4f42f85`; commit `07a16ed`). Теги `v1.4.0` и `v1.3.2` не
перезаписывались. Ограничения: Windows GUI/NSIS, OpenRouter 402, updater,
GUI-экспорт до файлов, качество pivot на длинных текстах.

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
| Windows Rust CI | PASS — 192 PASS, 15 ignored |
| Windows GUI/NSIS | BLOCKED |
| Updater signing | BLOCKED |
| Linux DEB/AppImage | PASS |
| SHA256 | PASS |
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


## Проверенные артефакты

| Файл | Размер | SHA256 |
| --- | ---: | --- |
| `zato-pereveli-studio_1.4.1_amd64.deb` | 6 244 182 | `7aa81cb3c79b576809e50cbdb596e5e7eead126c3e0773153a1a43a483dfb295` |
| `zato-pereveli-studio_1.4.1_amd64.AppImage` | 87 312 888 | `b9322dd7a10270067bc0231793a02dd19c3d6bddb0ead9d8d08cede86bae7a29` |

CI: run 48975875245 / 48977469104 / final main 48978281098 — success.
