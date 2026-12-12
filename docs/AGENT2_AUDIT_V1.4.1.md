# Agent 2 — функциональный аудит v1.4.1

Дата: 2026-12-12. Роль: независимый агент №2.

## База

- Integration branch: `feature/v1.4.1-integration`.
- Exact base SHA: `07a16ed467c8fc0cccda0a48e7464b562726a65c`
  (`release: add v1.4.1 Linux artifacts, checksums and CI evidence`).
- Своя ветка: `agent-2/v1.4.1-functional`.
- `feature/v1.4.1-integration` появилась на GitHub уже после первого аудита;
  ветка создана от её точного HEAD.
- `main`, теги `v1.3.2`/`v1.4.0`/`v1.4.1` и релизы не изменялись.

## Что проверено

| Сценарий | Результат |
| --- | --- |
| Dirty: изменение → Undo → «Сохранено» | PASS (интеграционная реализация + GUI) |
| Dirty: Redo → «Не сохранено» | PASS |
| Dirty: Save → Undo → «Не сохранено» | PASS |
| Dirty: Escape новой вставки | **FAIL → FIXED** |
| OCR panel по `O` | PASS |
| OCR CJK без пробелов | PASS (`本漫画由包子漫画收集整理…`) |
| OCR → вставка → inline-редактор | PASS (редактор остаётся открытым) |
| OCR вставка → Escape → нет объекта, dirty=false | PASS после фикса |
| Export GUI до файлов | PASS: `001.jpg`, `gui-chapter.zip` |
| ZIP/CBZ security | PASS (193 Rust tests) |
| Vertical JP/CN OCR | PASS |
| Gemini real | PASS |
| OpenRouter | BLOCKED (402/429) |
| Split View sync | PASS (unit) |
| Windows GUI/NSIS | BLOCKED |
| Updater | BLOCKED |

## Найденный дефект и исправление

**1.4.1-09. Отмена новой текстовой вставки оставляла dirty=true.**

- `insertItemAndEdit` ставит `setDirty(true)` до открытия inline-редактора.
- `finishTextEdit(cancel=true)` восстанавливал items/translations/OCR/groups,
  но не пересчитывал dirty.
- После `Escape` объект исчезал, история была чистой, но статус оставался
  «Не сохранено».
- Исправление: в cancel-ветке `finishTextEdit` вызывается
  `isDirtyAfterHistory(savedStateRef.current, historyRef.current.index,
  documentSignature())`.
- Regression-тест: `dirty.test.ts` — «cancelled fresh insert restores the
  saved snapshot».
- GUI: `docs/acceptance-v1.4.1/agent2-cancelled-insert-clean.jpg`,
  `agent2-ocr-insert-escape-clean.jpg`.

## Тесты на ветке

| Проверка | Результат |
| --- | --- |
| Frontend | 299 PASS (40 файлов) |
| Rust | 193 PASS, 15 ignored |
| `tsc --noEmit` / build | PASS |
| `cargo fmt --check` | PASS |
| Clippy | 0 warnings |
| `npm audit` | 0 vulnerabilities |

## GUI evidence

- `agent2-saved-baseline.jpg` — сохранённый проект, «Сохранено».
- `agent2-cancelled-insert-clean.jpg` — после Escape нет объекта, «Сохранено».
- `agent2-ocr-insert-editor.jpg` — OCR-текст в inline-редакторе.
- `agent2-ocr-insert-escape-clean.jpg` — Escape, объекта нет, «Сохранено».
- `agent2-ocr-cjk.jpg` — OCR CJK без лишних пробелов.
- `agent2-export-files.jpg` — экспорт GUI создал JPEG+ZIP.

## Ограничения

- Ручной multi-region OCR не реализован; page OCR даёт несколько регионов.
- Rich-text по словам/IME не реализованы.
- Ollama/OpenAI не проверены; OpenRouter — 402/429.
- Windows GUI/NSIS и updater — BLOCKED.
- Релиз v1.4.1 уже опубликован до этого фикса; исправление предназначено для
  следующего интеграционного прохода/релиза. Тег и ассеты v1.4.1 не менялись.

## Передача

- Branch: `agent-2/v1.4.1-functional`.
- Base SHA: `07a16ed467c8fc0cccda0a48e7464b562726a65c`.
- Fix commit: `893a158f4d3b95fbf45d216827129742d8719c34`; final PR head — см. PR #9.
- PR: https://github.com/Pavel1778/translate-manga/pull/9
  (base `feature/v1.4.1-integration`).
- Fallback PR #8 закрыт как superseded; работа перенесена на точный HEAD
  интеграционной ветки.
- CI PR #9: frontend, Rust Linux, Rust Windows, release-config — PASS.
