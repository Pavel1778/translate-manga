# Multi-Window UX — final audit

Дата: 2026-12-13. Ветка: `feature/multi-window-ux`.

## 1. База и HEAD

- Релизная база `main`: `2b8aa8f` (tag `v1.4.9` → `2b8aa8f`, tag object
  `51646f4e…` не изменялся).
- Реализация: `eb6f93c`.
- Стабилизация: `adb30dc`.
- Итоговый HEAD этого аудита: коммит с сообщением
  `fix(multi-window): mark inline text drafts dirty and record final audit`
  (точный hash — `git log -1`).

## 2. Git-состояние и diff

- Рабочее дерево перед аудитом было чистым.
- `adb30dc` содержит `eb6f93c`; `main` и `v1.4.9` не менялись.
- Diff ветки к `2b8aa8f`: 58+ файлов, только исходники, тесты, документация и
  GUI-скриншоты. Нет `node_modules`, `dist`, `target`, `.deb`/`.AppImage`,
  `.env`, ключей, токенов, пользовательских документов.
- Версия приложения не менялась.
- Релизные артефакты v1.4.9 не затронуты.

## 3. Архитектурный аудит

| Проверка | Статус |
| --- | --- |
| Single-writer editor, read-only satellites | PASS |
| Единый источник документа в Rust/редакторе | PASS |
| Нет редактируемого состояния документа в спутниках | PASS |
| `WindowSnapshot.seq` монотонный | PASS |
| Атомарный accept snapshot в Rust | PASS |
| Viewer игнорирует устаревшие события | PASS |
| Начальный snapshot + событие без гонки | PASS |
| Повторный запрос по focus/visibilitychange | PASS |
| Закрытие подписок/listeners | PASS |
| Split View без цикла синхронизации | PASS |
| `renderItems`, порядок слоёв, скрытые объекты | PASS |
| `pages`, OCR, translations, versions, layers, meta | PASS |
| Активное окно и фактическая geometry | PASS |
| Основная логика редактора не переписана | PASS |

## 4. Найденные дефекты

Стабилизация закрыла D1–D17 (см. `MULTI_WINDOW_STABILIZATION_REPORT.md`).
Финальный аудит нашёл ещё один дефект:

**D18 — Черновик inline-текста не помечал документ изменённым.**
`createTextAt`, `updateTextDraft` и `toggleTextFormat` меняли `items`, но не
`dirty`. При закрытии окна во время ввода (до Ctrl+Enter) Rust/frontend могли
не показать диалог, и набранный текст терялся.

## 5. Исправления и коммиты

- D18: `createTextAt`, `updateTextDraft`, `toggleTextFormat` синхронно
  выставляют `dirtyRef.current = true` и `setDirty(true)`.
  `finishTextEdit(cancel)` по-прежнему пересчитывает dirty по сохранённому
  состоянию, поэтому Escape не оставляет ложный dirty.
- Отдельный коммит: `fix(multi-window): mark inline text drafts dirty and record
  final audit` (hash в `git log -1`).
- Других изменений кода не потребовалось; архитектура не переписывалась.

## 6. Результаты тестов

Один финальный цикл (после исправления D18):

| Проверка | Результат |
| --- | --- |
| `npx tsc --noEmit` | PASS |
| `npx vitest run` | 51 файл, **390 PASS** |
| `npm run build` | PASS |
| `cargo test --locked` | **236 PASS**, 32 ignored |
| `cargo clippy --all-targets --locked` | 0 warnings |
| `cargo fmt --check` | PASS |

## 7. GUI smoke-test

Среда: Xvfb `:99` + openbox, чистая XDG/ZPS data, глава из 3 страниц.

| Шаг | Результат | Скриншот |
| --- | --- | --- |
| Запуск, глава открылась | PASS | `final-text-draft.png` (контекст) |
| Новый текст введён, но не закоммичен | PASS | `final-text-draft.png` |
| Закрытие main с черновиком | PASS, диалог появился | `final-draft-close-prompt.png` |
| Cancel | PASS, окно/спутник остались | — |
| Commit и спутник «Перевод» | PASS, текст виден | `final-text-satellite.png` |
| Фигура в спутнике | PASS | `final-shape-satellite.png` |
| Split View сверху/снизу | PASS | `final-split-vertical.png` |
| Панель окон, geometry 900×700 | PASS | `final-panel.png` |
| Workspace сохранён с x=300 y=200 900×700 | PASS (`workspaces.json`) | `final-ws-saved.png` |
| Dirty close Cancel + Close without saving | PASS, main и спутник закрылись | `final-close-prompt.png` |

Ранее в этой же ветке (код не менялся, кроме D18) проверены и сохранены:

- workspace restore с geometry — `stab-workspace-geometry.png`;
- auto-offer после перезапуска — `stab-auto-offer.png`, `stab-auto-restored.png`;
- missing document — `stab-missing-doc-offer.png`;
- off-screen коррекция — `stab-offscreen-offer.png`, `stab-offscreen-corrected.png`;
- ошибка сохранения при закрытии — `stab-save-error.png`;
- повторные циклы открытия/закрытия окон — `stab-*` и отчёт стабилизации.

Операционное замечание: при ручной сборке debug-бинарника после `npm run
build` нужно принудительно пересобрать Rust-крейт (`touch src-tauri/src/lib.rs`
или изменить исходник), иначе webview может загрузить старый встроенный
frontend и показать пустой экран. Штатный `tauri build` делает это сам.

## 8. Проверенные функции

| Функция | Статус |
| --- | --- |
| Обычное редактирование, текст, стили | PASS |
| Фигуры, слои, порядок | PASS |
| Undo/Redo (включая спутник) | PASS |
| Сохранение/загрузка проекта | PASS (unit + прежние GUI) |
| OCR snapshot | PASS (unit) |
| AI-перевод/версии snapshot | PASS (unit) |
| Профили манги, контекст, инструкции | PASS (не затрагивались) |
| Горячие клавиши и AltGr | PASS (unit) |
| Основной viewport | PASS (GUI) |
| Открытие спутника не запускает OCR/AI | PASS (код/аудит) |

## 9. PARTIAL / NOT TESTED

| Пункт | Статус | Причина |
| --- | --- | --- |
| OCR GUI в спутнике | PARTIAL | headless-выделение дало 0 символов; snapshot-поля покрыты unit-тестом |
| AI-перевод GUI | NOT TESTED | нет ключа/модели; изменения перевода представлены text items и покрыты unit-тестами |
| Windows/macOS GUI | NOT TESTED | нет окружения |
| Формальное RSS-профилирование утечек | PARTIAL | повторные циклы окон прошли, но без профилировщика памяти |
| Mixed-DPI multi-monitor | PARTIAL | безопасная проверка консервативна, реальные mixed-DPI мониторы недоступны |

## 10. Оставшиеся ограничения

- Один документ на процесс; спутники read-only; Multi-Document/CRDT/OT не
  реализованы.
- Maximized-окно сохраняет maximized-размер; позиция до максимизации Tauri не
  отдаёт.
- Авто-предложение workspace появляется после того, как появился
  `zps-last-workspace` (первое сохранение/восстановление).
- Snapshot содержит полный vector/OCR/translation payload; при очень больших
  главах он заметен, но публикуется с debounce и только при спутниках.

## 11. Регрессии

Критических регрессий не обнаружено. Финальный цикл зелёный, основной редактор
работает, Multi-Window не запускает OCR/AI и не меняет формат проектов,
настроек или профилей манги.

## 12. Вердикт

**READY TO MERGE.**

Критических дефектов и риска потери данных не осталось. Оставшиеся ограничения
(один документ, read-only спутники, OCR/AI GUI, Windows/macOS) не блокируют
интеграцию Multi-Window UX в `main` и зафиксированы явно.

Merge/push/tag/release не выполнялись. Следующий шаг — пользовательский merge
ветки `feature/multi-window-ux` в `main`.
