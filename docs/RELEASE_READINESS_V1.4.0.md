# Готовность к релизу v1.4.0

## Вердикт

**READY — NOT PUBLISHED** на момент подготовки документов.

Тег `v1.3.2` уже существует и не перезаписывается; следующий корректный
релиз — **1.4.0** (новые возможности: вертикальный OCR и целевой язык).
Публикация выполняется только после зелёных проверок и проверки артефактов.

## Release Gate

| Условие | Статус |
| --- | --- |
| Ветки/уникальные коммиты сохранены | PASS (только `main`, backup bundle) |
| Frontend tests | PASS — 294 |
| Rust tests | PASS — 193, 12 ignored |
| TypeScript / production build | PASS |
| `cargo fmt --check` | PASS |
| Clippy | PASS — 0 warnings |
| `npm audit` | PASS — 0 |
| Реальный вертикальный OCR | PASS |
| Реальный офлайн-pivot | PASS |
| GUI основные сценарии | PASS (см. acceptance) |
| Linux DEB | PASS |
| Linux AppImage | PASS |
| SHA256SUMS | PASS |
| Секреты не найдены | PASS |
| Документация обновлена | PASS |
| Windows GUI/NSIS | BLOCKED |
| AI LLM с ключом | NOT TESTED |
| Updater signing | BLOCKED (нет ключей) |

## Артефакты

`releases/1.4.0/`:

- `zato-pereveli-studio_1.4.0_amd64.deb`
- `zato-pereveli-studio_1.4.0_amd64.AppImage` (в git не кладётся, лимит 100 МБ)
- `SHA256SUMS.txt`
- `RELEASE_NOTES.md`
- `KNOWN_LIMITATIONS.md`

## Условия для `RELEASED — VERIFIED`

1. Проверить Windows NSIS на реальной Windows VM.
2. Прогнать AI LLM-провайдеров с реальным ключом.
3. Измерить качество pivot на длинных текстах.
4. Настроить production updater-секреты и проверить `latest.json`.
5. Автоматизировать полный GUI-регресс, включая экспорт.

## Ограничения

- Windows GUI и установщик не проверялись.
- AI-провайдеры требуют ключа; проверены только HTTP-стенды и коды ошибок.
- Updater не подписан.
- Экспорт из GUI не завершён автоматизацией.
- Вертикальные языковые пакеты Tesseract устанавливаются отдельно.
- Disk Guard в этой песочнице работает как sandbox-only daemon; постоянная
  служба возможна только на хосте с systemd/cron.

## Проверенные артефакты

| Файл | Размер | SHA256 |
| --- | --- | --- |
| `zato-pereveli-studio_1.4.0_amd64.deb` | 6 242 996 | `30793e0d3821ccd92278d41a4ace35af9ca9c4bea6aef6b23f517e46b9d377e4` |
| `zato-pereveli-studio_1.4.0_amd64.AppImage` | 87 312 888 | `dfe8cc78bd9d9db9aefe67c2373a481e68795240174d5821dc40d4be83fba560` |

`sha256sum -c SHA256SUMS.txt` → оба `OK`. DEB установлен (`dpkg -i`) и
запущен под Xvfb с ZIP; AppImage запущен с `APPIMAGE_EXTRACT_AND_RUN=1` под
Xvfb с ZIP. Скриншоты: `docs/acceptance-v1.3.2/v1.4.0-deb-zip-import.jpg`,
`v1.4.0-appimage-zip-import.jpg`.
