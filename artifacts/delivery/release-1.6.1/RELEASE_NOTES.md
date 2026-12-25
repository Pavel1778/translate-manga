# Release notes — 1.6.1 (Quality & Distribution Closure)

**Статус:** Release Candidate (не опубликован без разрешения владельца).
**База:** v1.6.0 (`d21d29a`). **Ветка:** `release/v1.6.1-quality-closure`.

## Что нового относительно 1.6.0
Это выпуск **качества и распространения**, без переписывания перевода/OCR-алгоритмов.

- **translate-all/** — готовые переводы всех доступных глав:
  - Глава 69 (82 стр., автоматический OCR+Gemini, 24/28 реплик);
  - Глава 70 (85 стр., курируемый манифест, 23/23, visual QA 0 damage).
  В каждой: `pages/`, PDF, длинный PNG, `glossary.md`, `translations.json`, `ocr.json`, QA.
- **skill-translate/** — переносимый Agent Skill: агент по папке/ZIP главы делает
  OCR → фрагменты → глоссарий → перевод → QA → очистка → типы → PNG/PDF, с честными гейтами.
- **docs/security/SECURITY_CLOSURE_1_6_1.md** — проверка: реального GCP-ключа в этом
  репозитории нет; импорт ZIP защищён от path traversal (safe_relative_path, symlink reject,
  временный каталог с самоочисткой).
- **AppImage** собран (в extraction-mode, без FUSE): 99.65 MiB.
- Clippy/format/check/tests — зелёные на 1.6.1 (см. `TEST_REPORT.md`).

## Пакеты
| Формат | Размер | SHA256 |
|---|---|---|
| deb | 14 423 600 Б | `efdb46907bf45050200bd78897df0c62fe670a82255974494f88f98e535dde01` |
| AppImage | 104 487 416 Б | `58adf294fdb820c3a1663f44e253ca16a8053037d55aa605861000cce600f612` |

## Ограничения
- AppImage: FUSE-запуск не проверен (нет `/dev/fuse`); проверен `APPIMAGE_EXTRACT_AND_RUN=1`.
- GUI E2E — частичный (запуск, импорт, сравнение До/После, навигация, session.json;
  backend — интеграционными тестами). Полный WebDriver-обход кнопок не автоматизирован.
- Глава 69 — автоматический режим с известным пределом OCR (часть облачков в оригинале).
- Windows/macOS не собирались. Внешний security-аудит не выполнялся.
