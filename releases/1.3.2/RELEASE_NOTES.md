# Release Notes — 1.3.2 (Linux RC)

Release Candidate поверх 1.3.1. Формат `.zpproj` не менялся: проекты
1.0.0–1.3.1 открываются напрямую. Полный реестр —
[docs/KNOWN_ISSUES_AND_FIXES.md](../../docs/KNOWN_ISSUES_AND_FIXES.md),
приёмка — [docs/ACCEPTANCE_TEST_V1.3.2.md](../../docs/ACCEPTANCE_TEST_V1.3.2.md),
готовность — [docs/RELEASE_READINESS_V1.3.2.md](../../docs/RELEASE_READINESS_V1.3.2.md).

## Новые возможности

### Импорт ZIP/CBZ
- «Файл → Импорт ZIP/CBZ…» (`Ctrl+Shift+I`) и кнопка на стартовом экране.
- `.zip` и `.cbz` без учёта регистра; естественная сортировка `1, 2, 10, 109`
  с учётом вложенных каталогов.
- Служебные файлы (`__MACOSX`, `.DS_Store`, `Thumbs.db`) и неподдерживаемые
  форматы пропускаются; повреждённые изображения попадают в отчёт.
- Архив можно передать аргументом командной строки — приложение откроет его
  как главу.

### Безопасность архивов
- Защита от Zip Slip, абсолютных путей, `../`, Windows-разделителей,
  буквы диска, символических ссылок, дубликатов имён и зарезервированных имён
  Windows.
- Лимиты: 512 МБ на архив, 64 МБ на файл, 512 МБ суммарно, 4096 записей,
  1000 страниц. Заявленный и фактический размеры проверяются.
- Распаковка только в приватный `zps-import-*`, удаляемый на успехе и ошибке.
- Zip-bomb защита для `.argosmodel` (модели офлайн-перевода).

### Горячие клавиши
- `Ctrl+Shift+D` — Split View, `Ctrl+D` — Duplicate.
- `Ctrl+Shift+G` — Ungroup, `Ctrl+G` — Group.
- `Ctrl+Shift+I` — импорт ZIP/CBZ, `Ctrl+I` — курсив.
- Regression-тесты для Shift/без Shift и русской раскладки.

## Исправления и долг
- Clippy: 24 → 6 warnings (остались `too_many_arguments` в существующих API).
- Release CI: Linux-only сборка через `workflow_dispatch.linux_only`; Windows
  EXE и `latest.json` не обязательны без updater-секретов.

## Проверки
| Проверка | Результат |
| --- | --- |
| Frontend (`npm test`) | 281 PASS |
| TypeScript (`tsc --noEmit`) | PASS |
| Frontend build | PASS |
| Rust (`cargo test --locked`) | 175 PASS, 11 ignored |
| `cargo fmt --check` | PASS |
| `cargo clippy --all-targets` | 6 warnings |
| `npm audit --audit-level=high` | 0 vulnerabilities |
| `verify_release.py --config-only` | 15/15 PASS |
| GUI (Xvfb, ZIP-импорт, DEB и AppImage) | PASS |

## Артефакты
| Файл | Платформа |
| --- | --- |
| `zato-pereveli-studio_1.3.2_amd64.deb` | Debian/Ubuntu x86-64 |
| `zato-pereveli-studio_1.3.2_amd64.AppImage` | Linux x86-64 (portable, 92,7 МБ) |

Контрольные суммы — `SHA256SUMS.txt`. Windows-установщик в этот RC **не
включён**: GUI на реальной Windows не проверялся.
