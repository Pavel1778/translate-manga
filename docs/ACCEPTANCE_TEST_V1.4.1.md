# Приёмочные проверки v1.4.1

Дата: 2026-12-12. Ветка `feature/v1.4.1-integration`, база `04c6b08`.

## Сводка

| Проверка | Результат |
| --- | --- |
| Frontend tests | **298 PASS**, 40 файлов |
| Rust tests Linux | **193 PASS**, 15 ignored |
| `cargo fmt --check` | PASS |
| Clippy `--all-targets` | **0 warnings** |
| TypeScript `tsc --noEmit` | PASS |
| Production build | PASS |
| `npm audit --audit-level=high` | 0 vulnerabilities |
| `verify_release.py --config-only` | 15/15 PASS |
| Вертикальный японский OCR | PASS |
| Вертикальный китайский OCR | PASS |
| Offline pivot zh→ru | PASS |
| Gemini | PASS (`gemini-3.5-flash-lite`) |
| OpenRouter | **BLOCKED** — 402 Insufficient credits |
| GUI: ZIP-импорт | PASS |
| GUI: OCR-панель по `O` | PASS |
| GUI: OCR → перевод → вставка | PASS |
| GUI: inline-редактор | PASS |
| GUI: commit / Undo / Escape | PASS |
| GUI: dirty-флаг после Undo | PASS |
| GUI: Split View | PASS |
| GUI: фигура | PASS |
| GUI: диалог экспорта | PARTIAL (открывается) |
| Windows Rust CI | **PASS** — 192 PASS, 15 ignored (runs 48975875245, 48978281098) |
| Windows GUI/NSIS | BLOCKED |
| Updater signing | BLOCKED |
| Linux DEB | **PASS** — собран, `dpkg -i`, запущен, ZIP |
| Linux AppImage | **PASS** — собран, запущен, ZIP |
| SHA256 | **PASS** — `sha256sum -c` |

## Детали

### OCR-панель

Инструмент OCR (`O`) открывает правую панель OCR; ранее нарисованное
выделение сохраняется. Скриншот: `acceptance-v1.4.1/ocr-panel-on-tool-select.jpg`.

### Вставка и inline-редактор

OCR → «Вставить на страницу» и переводчик → «Вставить на страницу» открывают
textarea поверх холста. Редактор не закрывается сам. Commit `Ctrl+Enter`
создаёт ровно одну запись истории; `Escape` удаляет свежий объект и не
оставляет запись. Скриншоты: `inline-editor-stays-open.jpg`,
`translation-insert-editor.jpg`.

### Dirty-флаг

До Undo — «Не сохранено», после `Ctrl+Z` к сохранённому состоянию —
«Сохранено» (`dirty-before-undo.jpg`, `dirty-after-undo.jpg`).

### Офлайн-перевод

Модели Argos `zh→en` и `en→ru`; результат
`Здравствуйте, мир. Это комический разговор.` без маркера `▁`.
Скриншот: `offline-translation.jpg`.

### Вертикальный CJK

- `ocr_region_reads_vertical_japanese` — `こんにちは`;
- `ocr_region_reads_vertical_chinese` — `中国文字`.

### Провайдеры

- Gemini: реальный запрос, русский ответ, PASS.
- OpenRouter: ключ принят, аккаунт вернул 402 Insufficient credits;
  перевод не подтверждён, статус BLOCKED.

### Windows

CI `windows-latest` (run 48975875245): **192 PASS, 15 ignored**. Установщик
NSIS и GUI не запускались.


## Артефакты 1.4.1

| Файл | Размер | SHA256 |
| --- | ---: | --- |
| `zato-pereveli-studio_1.4.1_amd64.deb` | 6 244 182 | `7aa81cb3…dfb295` |
| `zato-pereveli-studio_1.4.1_amd64.AppImage` | 87 312 888 | `b9322dd7…ae7a29` |

`sha256sum -c SHA256SUMS.txt` → оба `OK`. Скриншоты установленного DEB и
AppImage: `acceptance-v1.4.1/deb-zip-import.jpg`,
`acceptance-v1.4.1/appimage-zip-import.jpg`.
