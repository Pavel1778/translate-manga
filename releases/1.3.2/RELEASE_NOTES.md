# Release Notes — 1.3.2 (Linux)

Релиз поверх 1.3.1. Формат `.zpproj` не менялся: проекты 1.0.0–1.3.1
открываются напрямую. Полный реестр —
[docs/KNOWN_ISSUES_AND_FIXES.md](../../docs/KNOWN_ISSUES_AND_FIXES.md),
приёмка — [docs/ACCEPTANCE_TEST_V1.3.2.md](../../docs/ACCEPTANCE_TEST_V1.3.2.md),
готовность — [docs/RELEASE_READINESS_V1.3.2.md](../../docs/RELEASE_READINESS_V1.3.2.md).

## Новые возможности

### Импорт ZIP/CBZ
- «Файл → Импорт ZIP/CBZ…» (`Ctrl+Shift+I`), кнопка на стартовом экране и
  открытие архива аргументом командной строки.
- `.zip` и `.cbz` без учёта регистра; natural sorting `1, 2, 10, 109` с
  вложенными каталогами и Unicode-именами.
- Служебные/скрытые файлы (`__MACOSX`, `.DS_Store`, `Thumbs.db`, `.hidden/`)
  пропускаются; повреждённые изображения попадают в отчёт.

### Безопасность архивов
- Защита от Zip Slip, абсолютных путей, `../`, Windows-разделителей, буквы
  диска, символических ссылок, дубликатов, зарезервированных имён Windows и
  alternate data streams.
- Лимиты: 512 МБ архив, 64 МБ запись, 512 МБ суммарно, 4096 записей,
  1000 страниц; проверяются заявленный и фактический размеры.
- Распаковка только в приватный `zps-import-*` с правами `0700`, удаляется на
  успехе и ошибке.
- Zip-bomb защита для `.argosmodel`; staging удаляется на любой ошибке.

## Исправления

- `Home`/`End`/`PageUp`/`PageDown` синхронизируют `activePage` с видимой
  страницей: OCR/Crop/операции страницы больше не применяются к старой странице.
- AltGr/Alt больше не запускает команды редактора (`Ctrl+Alt+I`, `Ctrl+Alt+Z`).
- Clippy: 24 → 6 warnings (остались `too_many_arguments` в существующих API).
- Release CI: Linux-only сборка через `workflow_dispatch.linux_only`; Windows
  EXE и `latest.json` не обязательны без updater-секретов.

## Проверки

| Проверка | Результат |
| --- | --- |
| Frontend (`npm test`) | 287 PASS |
| TypeScript (`tsc --noEmit`) | PASS |
| Frontend build | PASS |
| Rust (`cargo test --locked`) | 177 PASS, 11 ignored |
| `cargo fmt --check` | PASS |
| `cargo clippy --all-targets` | 6 warnings |
| `npm audit --audit-level=high` | 0 vulnerabilities |
| `verify_release.py --config-only` | 15/15 PASS |
| OCR 82 страниц | PASS: 394 региона, 0 ошибок |
| OCR 5 языков | PASS |
| Экспорт 6 форматов | PASS |
| Сохранение/открытие 800×41240 | PASS |
| Offline pivot zh→ru | PASS |
| GUI ZIP-импорт | PASS |
| GUI навигация End/Home | PASS |
| GUI Split View | PASS |
| GUI export dialog | PARTIAL |

## Артефакты

| Файл | Платформа |
| --- | --- |
| `zato-pereveli-studio_1.3.2_amd64.deb` | Debian/Ubuntu x86-64 |
| `zato-pereveli-studio_1.3.2_amd64.AppImage` | Linux x86-64 (portable, ~93 МБ) |

Контрольные суммы — `SHA256SUMS.txt`. **Windows-установщик в этот релиз не
включён**: GUI на реальной Windows не проверялся. Updater не подписан:
production-секреты отсутствуют.
