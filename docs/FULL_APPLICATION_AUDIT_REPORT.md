# Full application audit — 2026-12-13

## 1. Ветка и HEAD

- Ветка: `main` (локальная интегрированная).
- HEAD до исправлений: `597fe1d9bcebf458bc74e437e3fdf530974aafc1`.
- Релизная база: `2b8aa8f` (v1.4.9), tag не изменялся.
- Итоговый HEAD: коммит `fix: resolve audited application defects and stabilize editor workflows`
  (точный hash — `git log -1`).

## 2. Состояние Git

- Рабочее дерево на момент начала аудита было чистым.
- `main` содержит Multi-Window merge `597fe1d`, `e6a29e4`, `adb30dc`, `eb6f93c`.
- Новые изменения: `src/App.tsx`, `src/components/Modals.tsx`,
  `src/components/Modals.test.tsx`, `docs/MASTER_ISSUE_REGISTRY.md`,
  `docs/FULL_APPLICATION_AUDIT_REPORT.md`, скриншот `final-unsaved-open.png`.
- Нет секретов, `.env`, ключей, токенов, `node_modules`, `dist`, `target`,
  DEB/AppImage или пользовательских документов в diff.
- `v1.4.9` tag object `51646f4e…`, commit `2b8aa8f` — не изменялись.
- Push/PR/tag/release не выполнялись.

## 3. Источники реестра

- `docs/KNOWN_ISSUES_AND_FIXES.md` — 140 заголовков проблем/аудитов;
- `AGENTS.md`, `README.md`, `CHANGELOG.md`;
- `docs/MULTI_WINDOW_UX.md`, `MULTI_WINDOW_STABILIZATION_REPORT.md`,
  `MULTI_WINDOW_FINAL_AUDIT.md`;
- `docs/RELEASE_1.4.9_AUDIT.md`, release/acceptance отчёты 1.3.0–1.4.9;
- `TODO/FIXME/HACK` (в `src`/`src-tauri/src` не найдено), ignored Rust tests;
- история Git и текущие тесты.

Старые документы не удалялись. Сводный файл: `docs/MASTER_ISSUE_REGISTRY.md`.

## 4. Количество исторических пунктов

В реестре **180** пунктов: 140 из KNOWN_ISSUES, 3 по v1.4.9, 18 Multi-Window
D1–D18, 5 новых AUDIT-01…05, 17 ограничений/design-исключений.

## 5. Проверено пунктов

- Проверено в этом аудите (VERIFIED): **41**.
- Исторических исправлений с текущим suite (FIXED): **81**.
- Частично (PARTIAL): **22**.
- Не проверено из-за среды/ключа (NOT TESTED): **7**.
- Отложено (DEFERRED): **23**.
- Открыто (OPEN): **3** (все — decorative/outlined CJK fonts).
- Осознанно не делаем (WONTFIX): **3**.

## 6. Исправлено в этом аудите

**AUDIT-01 — P0: открытие другой главы/проекта/нового документа не проверяло dirty.**
`openChapterAt`, `openProject` и `newProject` заменяли документ без Save/Discard/Cancel-диалога; несохранённые изменения терялись.
Исправление: `guardDirty` + новый `UnsavedChangesModal` для New/Open folder/ZIP/Open project. «Сохранить и продолжить» ждёт `saveProject`, ошибка сохранения оставляет диалог, «Не сохранять» только после явного выбора.

**AUDIT-02 — P1: savedStateRef не обновлялся при open/new с тем же path.**
После открытия/создания документа dirty мог вычисляться относительно старой сигнатуры; Undo после открытия мог ошибочно снять dirty.
Исправление: `documentEpoch` + эффект инициализации saved-сигнатуры после фактической загрузки состояния.

**AUDIT-03 — P0: recovery мог стать «saved» после Undo.**
Ссылка saved-state заполнялась для восстановленного autosave, поэтому отмена правки могла показать «Сохранено», хотя на диске другое состояние.
Исправление: `savedOnLoadRef=false` для recovery; saved-ссылка остаётся null до реального сохранения.

**AUDIT-04 — P2: ошибка открытия диалога сохранения не показывалась.**
Если `saveDialog` отклонялся, `saveProject` мог оставить close/open flow без результата. Теперь ошибка ловится, показывается toast и возвращается `false`; модал остаётся открытым.

**AUDIT-05 — P1: первое OCR-выделение не запускало OCR.**
`handleMouseUp` читал устаревший `cropRect` из замыкания до React-рендера, поэтому первый drag не вызывал `onOcrSelect`. Исправление: `cropRectRef` хранит последний прямоугольник; GUI подтвердил OCR 94 %, добавление региона и рамку в Original.

D18 (inline text drafts dirty) из предыдущего аудита подтверждён: `createTextAt`, `updateTextDraft`, `toggleTextFormat` синхронно выставляют dirty.

## 7. Тесты

Один финальный цикл после исправлений:

| Проверка | Результат |
| --- | --- |
| `npx tsc --noEmit` | PASS |
| `npx vitest run` | 51 файл, **392 PASS** |
| `npm run build` | PASS |
| `cargo test --locked` | **236 PASS**, 32 ignored |
| `cargo clippy --all-targets --locked` | 0 warnings |
| `cargo fmt --check` | PASS |

Добавлены `UnsavedChangesModal` тесты (save/discard/cancel, busy).

## 8. GUI smoke

Xvfb + openbox, чистая XDG/ZPS data:

- запуск и открытие главы — PASS;
- текст, draft close prompt, commit, спутник — PASS (`final-text-*`);
- фигура и спутник — PASS (`final-shape-satellite.png`);
- Split View сверху/снизу — PASS (`final-split-vertical.png`);
- workspace/geometry — PASS (`final-panel.png`, `final-ws-saved.png`);
- dirty close Cancel/Discard — PASS (`final-close-prompt.png`);
- **AUDIT-01 GUI:** `Ctrl+N` при dirty показал `UnsavedChangesModal`
  (`final-unsaved-open.png`); Cancel оставил документ открытым.
- Open-folder chooser в headless не удалось завершить (GTK chooser не дал
  выбрать текущую папку), но этот путь использует тот же `guardDirty`;
  статус PARTIAL по GUI-проверке диалога.

## 9. OCR

- OCR-выделение, распознавание, «В регионы» и отображение рамки в Original
  проверены в GUI после AUDIT-05: «Page» распознан с уверенностью 94 %.
- AI-перевод из OCR-панели не проверялся (нет ключа/модели).
- Сохранение/повторное открытие OCR-региона покрыто существующими
  Rust/frontend тестами; отдельный GUI save/reopen OCR не перепрогонялся.
- Вертикальный CJK/preprocessing/`chi_auto` код и fixtures присутствуют;
  ignored OCR-тесты в этом проходе не перезапускались.

## 10. AI translation

- Настройки провайдеров, ключи, retry, ошибки, batch, target language,
  `contextLevel`, инструкции профиля и `translation_messages` проверены кодом и
  тестами; профили v1.4.9 применяются.
- Реальный AI GUI — **NOT TESTED**: нет ключа/модели в текущей сессии.
- Реальные Gemini/OpenRouter ранее: Gemini PASS, OpenRouter 402/blocked.

## 11. Multi-Window UX

После merge проверены/подтверждены: single-writer, read-only satellites,
`WindowSnapshot.seq` и atomic accept, stale events, refresh по focus,
renderItems/pages/OCR/translations/versions/layers/meta, geometry, workspace
auto-offer/missing doc, dirty close/save failure, Split View, повторные окна.
Открытие спутника не запускает OCR/AI и не сбрасывает профили/context.
Multi-Document/CRDT/OT не реализованы.

## 12. Основные функции редактора

Проверены кодом/тестами/ранее подтверждёнными GUI-сценариями: открытие глав и
ZIP/CBZ, навигация, zoom/pan, текст и стили, фигуры/слои, Undo/Redo,
сохранение/загрузка проекта, OCR-регионы, переводы/версии, профили манги,
настройки, viewport. Dirty/open/recovery исправлены в этом аудите.

## 13. Безопасность и сохранение данных

- API-ключи хранятся через keyring, не в Git/логах; redaction есть.
- Архивные лимиты/traversal/zip-bomb защиты присутствуют.
- `project.json` ограничен 64 МБ; export scale clamp; workspace JSON лимит.
- Секретов и временных артефактов в diff нет.
- Открытие нового документа теперь не теряет изменения без выбора пользователя.

## 14. Оставшиеся ограничения

**OPEN (3):** decorative/outlined CJK fonts (model-limited `抬头` class fixed в
1.4.8, произвольные шрифты — нет).

**PARTIAL (22):** pivot quality, batch multi-region GUI, GUI export, IME
Windows/macOS, keyring/disk-error injection, alternate OCR, geometry maximized
caveat, snapshot payload size, etc.

**NOT TESTED (7):** Windows GUI/NSIS, Windows/macOS IME, реальный AI GUI,
mixed-DPI/RSS profiling.

**DEFERRED (23):** updater signing, Windows GUI, macOS build, Multi-Document,
PSD import, rich-text per word, custom hotkeys, arbitrary rotation, auto-restore
windows и др.

**WONTFIX (3):** advanced AI image editing, read-only satellites, separate
settings window.

## 15. Следующий этап

1. Desktop GUI acceptance OCR/AI (с реальным ключом/моделью).
2. Windows GUI/NSIS + updater signing.
3. Multi-Document architecture (registry документов, docId в snapshot/window).
4. Backlog PARTIAL/DEFERRED из `MASTER_ISSUE_REGISTRY.md`.

## 16. Вердикт

**READY WITH OPEN ISSUES.**

Критических P0-дефектов потери данных после исправлений AUDIT-01/02/03 не
осталось; основные workflow и Multi-Window работают, тесты зелёные. Открытые
пункты — известные model-limited OCR-шрифты, pivot quality и платформенные
NOT TESTED, зафиксированные в реестре; они не блокируют интеграцию, но должны
быть закрыты до следующего релизного кандидата.

## Functional acceptance addendum (2026-12-13)

После AI/OCR/export acceptance реестр содержит **182** пункта: VERIFIED **43**,
FIXED **82**, OPEN **3**, PARTIAL **23**, NOT TESTED **5**, DEFERRED **23**,
WONTFIX **3**. Реальный Gemini chat GUI и `real_gemini_translation` PASS;
OCR selection/region GUI PASS; GUI export page PNG, chapter ZIP, pages CBZ и
non-empty guard PASS. Windows/macOS GUI, AI chapter-translation GUI и часть
export-форматов остаются PARTIAL/NOT TESTED. Подробности —
`docs/FUNCTIONAL_ACCEPTANCE_REPORT.md`.
