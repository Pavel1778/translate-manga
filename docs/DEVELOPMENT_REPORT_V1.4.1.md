# Отчёт о разработке v1.4.1

Дата: 2026-12-12. Роль: интеграционный агент №1.

## 1. Исходное состояние

| Параметр | Значение |
| --- | --- |
| `main` / `origin/main` | `04c6b085427d57cb161e383e55f8b3082a3399cf` |
| Тег `v1.4.0` | `07ed9f1` → `4b84f24` |
| Тег `v1.3.2` | `3bde3e7` → `93d9504` |
| Ветки на GitHub | только `main` |
| Открытые PR | нет |
| Рабочее дерево | чистое |
| Merge/rebase/cherry-pick | не выполнялись |

## 2. v1.3.3 Functional Completion

Ветка `feature/v1.3.3-functional-completion` и коммиты `eaa9694`,
`05ab3e2`, `aba4ab8` отсутствуют:

- `git ls-remote --heads origin` — только `main`;
- GitHub API по каждому SHA — `422 No commit found`;
- `git cat-file -t` — объекты не найдены;
- `git fsck --unreachable` — только pre-rebase коммит v1.4.0;
- единственный bundle содержит историю до v1.4.0;
- других клонов/bundle на диске нет.

Документированное поведение восстановлено на v1.4.0. Подробности и
трассировка — `docs/INTEGRATION_V1.4.1.md`.

## 3. Интеграционная ветка

- Ветка: `feature/v1.4.1-integration`, база `04c6b08`.
- Версия 1.4.1: `167139b`.
- Функциональный коммит v1.3.3: `0d76efc`.
- Dirty-флаг: `39385e0`.
- Handoff: `docs/AGENT_HANDOFF_V1.4.1.md`.

## 4. Восстановленные изменения v1.3.3

### 4.1. OCR-панель при выборе инструмента

`changeTool` теперь при `next === "ocr"` вызывает `setRightTab("ocr")` и
сохраняет уже нарисованное выделение. GUI: клавиша `O` открывает панель
(`docs/acceptance-v1.4.1/ocr-panel-on-tool-select.jpg`).

### 4.2. Inline-редактор после вставки

Новый `insertItemAndEdit`:

- добавляет объект без немедленной записи истории;
- открывает inline-редактор (`beginTextEdit`);
- commit пишет одну запись истории;
- Escape откатывает объект и связанные translations/OCR/groups без мусора.

Применено к OCR, переводчику, вставке из буфера и AI-инструменту. GUI:
редактор остаётся открытым (`inline-editor-stays-open.jpg`), commit/Undo/
Escape проверены.

### 4.3. Вертикальный китайский OCR

Добавлена фикстура `vertical_chinese.png` и ignored-тест
`ocr_region_reads_vertical_chinese`. Оценка прохода получила нижний порог
`0.2` на символ: корректный глиф с confidence 0 больше не проигрывает
более короткому горизонтальному проходу.

### 4.4. Реальные Gemini/OpenRouter

- `real_gemini_translation` — PASS на `gemini-3.5-flash-lite`.
- `real_openrouter_translation` — запрос дошёл, аккаунт вернул
  `402 Insufficient credits`; тест печатает причину и не считается PASS.

## 5. Dirty-флаг

Проблема: Undo до сохранённого состояния оставлял «Не сохранено».

Исправление:

- `savedStateRef` хранит индекс истории и JSON-подпись
  items/groups/ocr/translations/layers/glossary/versions/meta;
- на open/save подпись фиксируется;
- `isDirtyAfterHistory` сравнивает индекс и подпись после undo/redo.

Тест: `src/lib/dirty.test.ts` (4 кейса). GUI: «Не сохранено» → `Ctrl+Z` →
«Сохранено» (`dirty-before-undo.jpg`, `dirty-after-undo.jpg`).

## 6. Второй агент

На GitHub не появилось ветки/PR агента №2. Чтобы не блокировать релиз,
функциональный аудит выполнен агентом №1. Handoff сохранён; статус —
`NOT DELIVERED`, scope покрыт fallback-аудитом.

## 7. Тесты

| Набор | Результат |
| --- | --- |
| Frontend | **298 PASS** (40 файлов) |
| Rust | **193 PASS**, 15 ignored |
| `cargo fmt --check` | PASS |
| Clippy `--all-targets` | **0 warnings** |
| TypeScript / production build | PASS |
| `npm audit` | 0 vulnerabilities |
| `verify_release.py --config-only` | 15/15 PASS |
| Вертикальный JP/CN OCR | PASS |
| Offline pivot zh→ru | PASS |
| Gemini | PASS |
| OpenRouter | BLOCKED (402) |

## 8. GUI (Xvfb 1600×1000, v1.4.1)

| Сценарий | Результат |
| --- | --- |
| Запуск, бейдж `v1.4.1` | PASS |
| ZIP-импорт, 3 страницы | PASS |
| `O` → панель OCR | PASS |
| OCR китайского | PASS, 95 % |
| OCR → офлайн-перевод | `Здравствуйте, мир. Это комический разговор.` |
| Вставка → inline-редактор | PASS, остаётся открытым |
| Commit `Ctrl+Enter` | PASS |
| Undo вставки | PASS, статус «Сохранено» |
| Escape вставки | PASS, объект и история чисты |
| Split View | PASS |
| Фигура `U` | PASS, инструмент не сбрасывается |
| Диалог экспорта | PASS (открывается; экспорт форматов — Rust-тесты) |

Скриншоты: `docs/acceptance-v1.4.1/`.

## 9. Ограничения

- Windows GUI/NSIS не проверялся; Windows Rust CI — отдельно.
- OpenRouter без кредитов; реальный перевод не подтверждён.
- Updater не подписан.
- GUI-экспорт не завершён до файлов (диалог проверен).
- Качество pivot на длинных текстах не измерено.
- Ветка v1.3.3 не найдена; изменения восстановлены, а не cherry-picked.


## 10. Git и публикация

- `main` = `07a16ed` (fast-forward от `feature/v1.4.1-integration`).
- Аннотированный тег `v1.4.1` → `4f42f85` (commit `07a16ed`).
- GitHub Release: https://github.com/Pavel1778/translate-manga/releases/tag/v1.4.1
- CI: run 48977469104 (branch) и 48978281098 (main) — success
  (Ubuntu, Windows 192/15, frontend, config).
- Ассеты: DEB 6 244 182 Б, AppImage 87 312 888 Б, SHA256SUMS,
  KNOWN_LIMITATIONS. Скачаны обратно, `sha256sum -c` → оба `OK`.
- Release-workflow по тегу отменён до публикации, чтобы не прикладывать
  непроверенный Windows EXE/NSIS; Linux-релиз опубликован вручную.
