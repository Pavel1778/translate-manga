# Готовность к релизу v1.4.0

## Вердикт

**RELEASED — WITH LIMITATIONS.**

Релиз опубликован: https://github.com/Pavel1778/translate-manga/releases/tag/v1.4.0
(тег `v1.4.0` → `07ed9f1`, коммит `main` → `4b84f24`). Тег `v1.3.2` и его
релиз не перезаписывались. Ограничения: Windows GUI/NSIS, AI LLM с ключом,
updater signing, качество pivot на длинных текстах, полный GUI-экспорт.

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
| Windows Rust build/tests (CI) | PASS — 192 PASS, 12 ignored |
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

## Почему релиз опубликован вручную

Пуш тега `v*` автоматически запускает `.github/workflows/release.yml`, который
собирает и Windows-артефакты. Как и в 1.3.2, запуск был отменён до шага
публикации (`cancelled`), чтобы не прикладывать непроверенный Windows EXE/NSIS
и не перезаписать проверенные Linux-ассеты. Linux-only релиз опубликован
вручную из проверенных файлов; Windows Rust-сборка отдельно подтверждена CI
(run 48888245306).
