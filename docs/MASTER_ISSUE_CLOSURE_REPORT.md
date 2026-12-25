# Master issue closure report — 2026-12-13

## 1. HEAD и Git state

- Ветка: `main`.
- Исходный HEAD: `fb5af8c`.
- Релизная база: `2b8aa8f` (v1.4.9), tag не изменялся.
- Итоговый HEAD: локальный коммит closure-этапа (см. `git log -1`).
- Рабочее дерево после коммита чистое; push/PR/tag/release не выполнялись.

## 2. Сколько пунктов было в реестре

179 пунктов на входе. Реестр: `docs/MASTER_ISSUE_REGISTRY.md`; исторический
источник `docs/KNOWN_ISSUES_AND_FIXES.md` сохранён.

## 3–10. Актуальные статусы

| Статус | Было | Стало |
| --- | ---: | ---: |
| VERIFIED | 40 | **41** |
| FIXED | 80 | **81** |
| OPEN | 3 | **3** |
| PARTIAL | 23 | **22** |
| NOT TESTED | 7 | **7** |
| DEFERRED | 23 | **23** |
| WONTFIX | 3 | **3** |
| **Всего** | **179** | **180** |

Новый пункт — AUDIT-05; MW-L06 (OCR GUI в спутнике) переведён из PARTIAL в
VERIFIED.

## 11. Какие P0/P1 закрыты

- **AUDIT-01 (P0):** New / Open chapter / Open ZIP / Open project больше не
  заменяют документ без Save/Discard/Cancel.
- **AUDIT-02 (P1):** savedStateRef инициализируется после фактической загрузки
  документа (`documentEpoch`), Undo после open/new не снимает dirty ошибочно.
- **AUDIT-03 (P0):** recovery остаётся dirty до реального сохранения; Undo не
  делает autosave «saved».
- **AUDIT-04 (P2):** ошибка save dialog показывается, flow остаётся открытым.
- **AUDIT-05 (P1):** первое OCR-выделение теперь сразу запускает OCR;
  `cropRectRef` устраняет stale closure в mouseup.
- D18 (inline text drafts) подтверждён: dirty выставляется до commit.

## 12. Какие P0/P1 остались

P0 — нет. P1 в статусе OPEN — нет.

Остались:
- **OPEN (P2/P3):** decorative/outlined CJK fonts (model-limited);
- **PARTIAL:** pivot quality, batch GUI, GUI export, alternate OCR, IME
  Windows/macOS, keyring/disk-error injection, geometry maximized caveat,
  snapshot payload;
- **NOT TESTED:** Windows GUI/NSIS, Windows/macOS IME, AI GUI с реальным
  ключом, mixed-DPI/RSS profiling;
- **DEFERRED:** updater signing, Multi-Document, PSD import, rich-text per
  word, custom hotkeys, arbitrary rotation, auto-restore окон.

## 13. Новые дефекты

- AUDIT-01 … AUDIT-05 (описаны выше и в `MASTER_ISSUE_REGISTRY.md`).
- Других новых P0/P1 в этом этапе не обнаружено.

## 14. Исправления и commit hashes

- `eb1aab4` — AUDIT-01/02/03, master registry и full audit report.
- `fb5af8c` — AUDIT-04 (save dialog error handling).
- Closure-коммит — AUDIT-05 (OCR selection), обновление реестра/отчётов,
  GUI evidence. Точный hash — `git log -1`.

## 15. Результаты тестов

| Проверка | Результат |
| --- | --- |
| `npx tsc --noEmit` | PASS |
| `npx vitest run` | 51 файл, **392 PASS** |
| `npm run build` | PASS |
| `cargo test --locked` | **236 PASS**, 32 ignored |
| `cargo clippy --all-targets --locked` | 0 warnings |
| `cargo fmt --check` | PASS |

Добавлены тесты `UnsavedChangesModal`; OCR selection проверен GUI-сценарием.

## 16. GUI acceptance

- Запуск/открытие главы, dirty/open guard — PASS.
- Текст, draft dirty, commit, спутник — PASS.
- Фигура, Split View, workspace/geometry, dirty close — PASS.
- OCR: выделение → «Распознать» (94 %) → «В регионы» → рамка в Original —
  PASS (`final-ocr-fixed.png`, `final-ocr-region-satellite.png`).
- Open-folder GTK chooser не завершён в headless (текущая папка не выбиралась);
  путь использует тот же `guardDirty` — PARTIAL для этого диалога.
- AI GUI — NOT TESTED (нет ключа/модели).
- Windows/macOS GUI — NOT TESTED.

## 17. OCR status

- Selection/recognition/region/Original snapshot: **VERIFIED**.
- AI translation из OCR-панели: **NOT TESTED** (нет модели).
- Save/reopen OCR: покрыто существующими тестами, отдельный GUI не
  перепрогонялся.
- Vertical CJK/preprocessing: код/фикстуры есть; ignored OCR-тесты не
  перезапускались.

## 18. AI status

- Провайдеры, keyring/redaction, retry, batch, target language, contextLevel,
  профили/инструкции — код и тесты PASS.
- Реальный AI GUI — NOT TESTED; Gemini ранее PASS, OpenRouter 402/blocked.

## 19. Export status

- Rust-тесты экспорта PNG/JPEG/ZIP/CBZ и защита от перезаписи проходят.
- Полный GUI export и batch GUI не перепрогонялись — PARTIAL.

## 20. Windows/macOS status

- Windows Rust CI ранее PASS; NSIS build/install smoke в CI, GUI не проверялся.
- macOS build/GUI/IME/keychain — NOT TESTED.
- Linux GUI — проверен в этой сессии.

## 21. Security/updater

- Секретов в diff нет; API-ключи через keyring; redaction есть.
- ZIP/CBZ traversal/zip-bomb/limits, project.json/export/workspace limits
  сохранены.
- Updater signing — DEFERRED (нет production-ключа); фиктивная подпись не
  создавалась.

## 22. Multi-Document architecture

Не реализован. Для будущего этапа нужны: `DocumentRegistry` в Rust,
`docId` в AppState/WindowInfo/workspace/snapshot, per-document frontend store,
history/tiles по docId, миграция старых проектов. Текущая single-writer модель
и read-only спутники сохранены.

## 23. Оставшиеся ограничения

OPEN: decorative/outlined CJK fonts.  
PARTIAL: pivot, batch/GUI export, alternate OCR, IME Windows/macOS,
keyring/disk-error injection, maximized geometry, snapshot size.  
NOT TESTED: Windows/macOS GUI/IME, AI GUI, mixed-DPI/RSS.  
DEFERRED: updater signing, Multi-Document, PSD import, rich-text per word,
custom hotkeys, arbitrary rotation, auto-restore windows.  
WONTFIX: advanced AI image editing, read-only satellites, separate settings
window.

## 24. Следующий этап

1. Desktop GUI AI acceptance с реальным ключом/моделью.
2. GUI export/batch export acceptance.
3. Windows GUI/NSIS + updater signing.
4. Multi-Document architecture.
5. Закрытие PARTIAL/DEFERRED backlog из `MASTER_ISSUE_REGISTRY.md`.

## Вердикт

**READY WITH OPEN ISSUES.**

Критические P0/P1 сохранения данных закрыты, OCR selection workflow исправлен и
проверен, основные редакторские и Multi-Window сценарии работают, тесты зелёные.
Оставшиеся пункты — model-limited OCR-шрифты, pivot quality, платформенные
NOT TESTED и deferred-архитектура; они зафиксированы и не блокируют дальнейшую
работу, но должны быть закрыты до следующего релизного кандидата.

## Functional acceptance addendum (2026-12-13)

- После AI/export acceptance реестр: **182** пункта; VERIFIED **43**, FIXED **82**,
  OPEN **3**, PARTIAL **23**, NOT TESTED **5**, DEFERRED **23**, WONTFIX **3**.
- AI: реальный Gemini chat GUI и `real_gemini_translation` PASS; keyring
  secret-service VERIFIED. AI chapter-translation GUI — PARTIAL.
- Export GUI: page PNG, chapter ZIP, pages CBZ, non-empty guard — PASS;
  JPEG-long/range/PSD/cancel — PARTIAL.
- Новые исправления: AUDIT-06 (agent mode для Gemini) и AUDIT-07
  (ExportResultModal писал JPEG для PNG). Подробности —
  `docs/FUNCTIONAL_ACCEPTANCE_REPORT.md`.
- Windows/macOS GUI и NSIS — NOT TESTED (нет окружения).


## Final functional closure — Stage 2 (2026-12-13)

- Ветка `main`; вход `4ef0a93`; локальные коммиты этого этапа — см.
  `git log`. Push/PR/tag/release не выполнялись; `v1.4.9` не изменён.
- Реестр: **187** пунктов (182 + 5 новых). VERIFIED **47**, FIXED **83**,
  OPEN **4**, PARTIAL **21**, NOT TESTED **5**, DEFERRED **24**, WONTFIX **3**.

### Переведено в VERIFIED

- **1.4.0-10 / MW-L07 (AI-перевод):** полный GUI-сценарий AI chapter
  translation через OCR-панель с реальным Gemini (`gemini-3.1-flash-lite`):
  2 OCR-региона, редактирование исходника, batch-перевод, вставка текста,
  Undo/Redo, save → reopen (File→Open и запуск с `.zpproj`), привязка
  регион↔перевод сохранена, keyring переживает перезапуск, ошибка провайдера
  (404) показана с сохранением прошлого перевода, восстановление после правки
  модели, смена целевого языка (ru→en→ru). `real_gemini_translation` PASS.
- **1.4.0-12 (экспорт из GUI):** PNG, JPEG parts, JPEG-long, ZIP, CBZ, mobile,
  folder-only, PSD; области page/pages/chapter/range; масштаб 50 % + качество 60;
  защита непустой папки; disk-full показывает ENOSPC. Файлы проверены
  (`identify`, `zipfile.testzip`, заголовок PSD `8BPS`).
- **1.3.2-05 (вертикальный CJK):** после установки `_vert` пакетов 5 ignored
  vertical-тестов и outlined-caption PASS; multilingual и inverted fixtures PASS.
- **MD-PLAN-01:** `docs/MULTI_DOCUMENT_ARCHITECTURE_PLAN.md` подготовлен.

### Новые пункты

- **AUDIT-08 (P2, FIXED):** запуск с путём `.zpproj` импортировал проект как
  папку с картинками. `resolveStartupAction` + `openProjectAt`; GUI-проверено;
  тесты `startupPath.test.ts` (+3).
- **AUDIT-09 (P3, PARTIAL):** AI-перевод — не проверены отдельно пустой текст,
  timeout, кнопка отмены перевода, смена Manga Profile.
- **EXPORT-DF-01 (P3, OPEN):** при ENOSPC остаётся усечённый файл (нужна
  атомарная запись); ошибка пользователю показывается.
- **EXPORT-CANCEL-01 (P3, DEFERRED):** у экспорта нет отмены.

### По-прежнему открыто / ограничено

- Windows/macOS GUI и NSIS — NOT TESTED (в этой Linux-песочнице нет runner,
  wine, makensis, MSVC target). CI `windows-installer.yml` существует и
  статически проверен.
- Декоративные/контурные CJK — OPEN (OCR прочитал `欢` как `次` на синтетике).
- Pivot quality, mixed-DPI, RSS-профилирование — PARTIAL/DEFERRED.
- Updater signing — DEFERRED.
- Multi-Document — план готов, реализация DEFERRED (MW-L01).

### Тесты этого цикла

`tsc` PASS; `vitest` 400/400 (54 файла); `npm run build` PASS;
`cargo test` 236 passed / 32 ignored / 0 failed; `clippy` 0; `fmt` PASS;
`real_gemini_translation` PASS; vertical/outlined/multilingual/inverted OCR PASS.

**Вердикт: READY WITH OPEN ISSUES.** Полный AI-OCR и экспортный матрикс
проверены в GUI; платформенные (Windows/macOS) и model-limited пункты остаются.
