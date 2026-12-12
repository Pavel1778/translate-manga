# Отчёт о разработке v1.4.1

Дата: 2026-12-12. Ветка `feature/v1.4.1-functional-completion`.
Fallback base: `origin/main` = `04c6b08` (v1.4.0). Ветка
`feature/v1.4.1-integration` отсутствовала на GitHub — см.
`docs/BRANCH_INTEGRATION_V1.4.1.md`.

## 1. Что сохранено

### Из v1.4.0

- вертикальный CJK-OCR (`jpn_vert`, `chi_sim_vert`, `chi_tra_vert`, `kor_vert`,
  PSM 5) с автоопределением высоких областей;
- склейка CJK-глифов без пробелов;
- выбор целевого языка AI-перевода и миграция настроек;
- повторы запросов переводчика при 429/5xx/таймауте;
- сохранение абзацев при нарезке длинного текста;
- очистка SentencePiece-маркеров;
- Clippy 0 (обоснованные `#[allow(too_many_arguments)]`);
- Disk Guard.

### Из v1.3.3

- OCR tool сразу открывает правую OCR-панель, включая ошибки/пустой результат;
- `TextOverlay` не закрывается pointerdown-событием, которое создало текст;
- тесты Gemini/OpenRouter/vertical CJK и фикстура вертикального китайского.

## 2. Исправлено в v1.4.1

### 2.1. Dirty-флаг после Undo (1.4.0-14)

- **Проблема:** после изменения и `Ctrl+Z` обратно к сохранённому состоянию
  статус оставался «Не сохранено».
- **Исправление:** dirty вычисляется как сравнение текущего снимка с последним
  сохранённым (`src/lib/dirtyState.ts`): raster `rev`, items, groups, layers,
  OCR, translations, glossary, versions, meta.
- **Сохранение/open/new** вызывают `markSaved()`; снимок фиксируется после
  рендера. `undo`/`redo` вызывают `refreshDirty()`.
- **Тесты:** `dirtyState.test.ts` (7 кейсов).
- **GUI:** изменение → dirty; Undo → «Сохранено»; Redo → «Не сохранено»;
  сохранение → Undo → «Не сохранено».

### 2.2. Версия

`1.4.1` в `package.json`, `Cargo.toml`, `Cargo.lock`, `tauri.conf.json`;
`MenuBar` читает `getVersion()`.

## 3. Аудит сценариев

| Направление | Статус | Комментарий |
| --- | --- | --- |
| ZIP/CBZ + security | PASS | все v1.3.2 тесты в составе 193 Rust PASS |
| OCR single region | PASS | v1.4.0 GUI + unit |
| Page OCR multi-region | PASS | v1.4.0: 28 регионов |
| Manual multi-region OCR | PARTIAL | инструмент выделяет одну область; page OCR даёт много |
| OCR panel edit/translate/insert | PASS | v1.3.3 GUI; offline перевод |
| Vertical CJK | PASS | `jpn_vert` тест + `你好世界` |
| AI Gemini | PASS | реальный запрос: `Привет, мир`, `Спасибо` |
| AI OpenRouter | BLOCKED | аккаунт: 402/429 |
| AI Ollama/OpenAI | NOT TESTED | Ollama не запущена; OpenAI-ключа нет |
| Pivot | PASS | реальные Argos zh→ru |
| Inline text | PARTIAL | WYSIWYG блок; rich-text по словам нет; IME не автоматизирован |
| Shapes | PASS | create/move/resize/undo; tool stays |
| Crop/Undo | PASS | v1.3.2/v1.4.0 GUI |
| Save/open | PASS | 82 стр. save/open |
| Export | PASS | 6 форматов, Rust; GUI export был проверен в v1.3.3 |
| Split View | PASS | sync zoom/pan уже реализованы и покрыты тестами |
| Dirty flag | FIXED_VERIFIED | GUI + unit |
| Windows build/tests | PASS (CI v1.4.0) | GUI/NSIS BLOCKED |
| Updater | BLOCKED | нет production-секретов |

## 4. Тесты

| Проверка | Результат |
| --- | --- |
| Frontend | **302 PASS**, 40 файлов |
| Rust | **193 PASS**, 15 ignored |
| TypeScript/build | PASS |
| `cargo fmt --check` | PASS |
| Clippy | **0 warnings** |
| `npm audit` | 0 vulnerabilities |
| `verify_release.py --config-only` | 15/15 PASS |

Реально пройденные ignored-тесты v1.4.1:

- `ocr_region_reads_vertical_japanese` — `こんにちは`;
- `vertical_cjk_region_reads_top_to_bottom` — `你\n好\n世\n界`;
- `real_gemini_translation_batch` — `Привет, мир` / `Спасибо`;
- `real_chapter_ocr` — 82 стр., 394 региона, 0 ошибок;
- `real_chapter_export_all_formats` — 6 форматов;
- `real_project_save_and_open` — 800×41240;
- `offline_mt_real_translates_zh_to_ru_via_english` — zh→ru.

## 5. GUI (Xvfb 1600×1000, v1.4.1)

| Сценарий | Результат |
| --- | --- |
| Запуск, ZIP-импорт, бейдж v1.4.1 | PASS |
| Dirty: изменение фигуры | «Не сохранено» |
| Dirty: Undo к сохранённому | «Сохранено» |
| Dirty: Redo | «Не сохранено» |
| Dirty: Save → Undo | «Не сохранено» |
| Split View / OCR / vertical | v1.4.0 evidence + tests |

Скриншоты: `docs/acceptance-v1.4.1/`.

## 6. Ограничения

- Windows GUI/NSIS не проверялись; CI v1.4.0 Windows Rust tests PASS.
- AI Ollama/OpenAI не проверены; Gemini PASS, OpenRouter BLOCKED.
- Ручной multi-region OCR не реализован: page OCR покрывает несколько
  регионов, ручной инструмент — одну.
- Rich-text по словам и IME не реализованы/не проверены.
- Updater signing BLOCKED.
- Интеграционная ветка отсутствовала; PR нужно перенацелить.

## 7. Git

- branch: `feature/v1.4.1-functional-completion`
- base: `04c6b08` (fallback, `origin/main`)
- commits: cherry-picks v1.3.3 + dirty-flag fix + docs
- `main`, теги `v1.3.2`/`v1.4.0` и их релизы не изменялись.
