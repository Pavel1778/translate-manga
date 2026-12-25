# Functional acceptance report — 2026-12-13

## 1. HEAD и Git state

- Ветка: `main`.
- Исходный HEAD: `632c34e`.
- Итоговый HEAD: локальный коммит functional acceptance (см. `git log -1`).
- Рабочее дерево после коммита чистое.
- Push, PR, tag, release не выполнялись.
- `v1.4.9` (`2b8aa8f`) не изменён; версия `1.4.9`.

## 2. Реально проверенные сценарии

- Запуск приложения и открытие главы.
- OCR selection → recognition → «В регионы» → Original satellite.
- AI GUI: Gemini provider, model, keyring key, реальный чат-запрос.
- Реальный Gemini batch translation (Rust ignored test).
- Export GUI: страница PNG; глава ZIP; глава по страницам CBZ.
- Export error: непустая папка, защита от перезаписи.
- Dirty/open guard (ранее), текст/фигуры/Split View/workspace/dirty close
  (ранее в этой же ветке).

## 3. AI GUI acceptance

- Провайдер Gemini (`gemini-3.1-flash-lite`) загружен из `ai-settings.json`.
- API-ключ сохранён в Linux secret-service keyring (`gnome-keyring` в
  `dbus-run-session`), приложение увидело его; ключ не выводился в UI/логи.
- Реальный GUI-чат вернул «Привет, мир!» на запрос
  «Переведи на русский: Hello world» (`final-ai-chat-response2.png`).
- Реальный `real_gemini_translation` PASS: batch-перевод вернул русский текст.
- Agent mode для Gemini был доступен и давал ошибку; исправлено (AUDIT-06):
  чекбокс отключён с объяснением, агент автоматически выключается.
- AI chapter-translation GUI через OCR-панель не завершён: после OCR-региона
  не удалось дойти до OcrPanel в headless-сессии — **PARTIAL**.
- OpenRouter — 402/blocked; Anthropic GUI не проверялся.

## 4. GUI export acceptance

| Сценарий | Результат |
| --- | --- |
| Текущая страница → PNG | PASS: `001.png`, 800×1200, 22 991 Б |
| Вся глава → JPEG + ZIP | PASS: `001.jpg` 800×3600, ZIP с одним файлом |
| Глава по страницам → CBZ | PASS: `001.jpg`–`003.jpg` 800×1200, порядок сохранён |
| Непустая папка | PASS: toast, экспорт не выполнен, файлы не перезаписаны |

Скриншоты: `final-export-page-png.png`, `final-export-zip.png`,
`final-export-cbz.png`, `final-export-error.png`.

Не перепрогонялись: JPEG long как отдельный формат, диапазон страниц,
PSD, масштаб/качество, отмена, ошибка записи на диск — **PARTIAL**.

## 5. Batch export acceptance

- Выбор «Глава по страницам» + CBZ — PASS, 3 страницы без пропусков/дубликатов.
- ZIP полной главы — PASS.
- Прогресс/отмена/ошибка одной страницы/диапазон — не проверялись; **PARTIAL**.

## 6. Windows/NSIS acceptance

- Windows GUI/NSIS в текущей Linux-песочнице недоступны.
- Существующий CI workflow Windows NSIS не запускался для текущего HEAD
  (push запрещён).
- Статус: **NOT TESTED**; Linux cross-build не выдаётся за Windows GUI.
- MacOS GUI/IME/keychain: **NOT TESTED**.

## 7. Найденные дефекты

- **AUDIT-06 (P2):** режим агента был доступен для Gemini и давал ошибку.
- **AUDIT-07 (P3):** `ExportResultModal` писал «JPEG» для PNG-экспорта.
- Ранее: AUDIT-01…05.

## 8. Исправления и коммиты

- AUDIT-06: `lib/agentMode.ts`, отключение чекбокса в `ChatPanel`, авто-сброс
  agentMode; тесты `agentMode.test.ts`, `ChatPanel.test.tsx`.
- AUDIT-07: формат-нейтральный текст ExportResultModal + тест.
- Коммит functional acceptance — см. `git log -1`.
- Предыдущие: `632c34e`, `fb5af8c`, `eb1aab4`.

## 9. Статистика реестра

| Статус | Было | Стало |
| --- | ---: | ---: |
| VERIFIED | 41 | **43** |
| FIXED | 81 | **82** |
| OPEN | 3 | **3** |
| PARTIAL | 22 | **23** |
| NOT TESTED | 7 | **5** |
| DEFERRED | 23 | **23** |
| WONTFIX | 3 | **3** |
| **Всего** | **180** | **182** |

Изменения: AUDIT-06/07; AI provider → PARTIAL (Gemini GUI/batch PASS,
OpenRouter blocked, chapter GUI не завершён); GUI export реальные файлы →
VERIFIED; защита от перезаписи → VERIFIED; keyring → VERIFIED; AI GUI спутника
→ PARTIAL.

## 10. Заблокированные и непроверенные сценарии

- AI chapter translation через OCR-панель в GUI — PARTIAL.
- OpenRouter — blocked (402), Anthropic — not tested.
- Windows GUI/NSIS, macOS GUI/IME/keychain — NOT TESTED.
- Export JPEG-long/range/PSD/scale/quality/cancel/disk-full — PARTIAL.
- Mixed-DPI/RSS profiling — PARTIAL/NOT TESTED.
- Vertical CJK ignored OCR tests в этом проходе не перезапускались.

## 11. Результаты тестов

| Проверка | Результат |
| --- | --- |
| `npx tsc --noEmit` | PASS |
| `npx vitest run` | 53 файла, **397 PASS** |
| `npm run build` | PASS |
| `cargo test --locked` | **236 PASS**, 32 ignored |
| `cargo clippy --all-targets --locked` | 0 warnings |
| `cargo fmt --check` | PASS |
| Real Gemini translation (ignored) | **PASS** |

## 12. Скриншоты и артефакты

- `docs/acceptance-multi-window/final-ai-chat-response2.png` — реальный Gemini.
- `final-ai-chat-tab.png`, `final-ai-chat-response.png` — agent-mode ошибка до fix.
- `final-ocr-fixed.png`, `final-ocr-region-satellite.png` — OCR workflow.
- `final-export-panel.png`, `final-export-page-png.png`,
  `final-export-zip.png`, `final-export-cbz.png`, `final-export-error.png`.
- Экспортированные файлы проверены: `/tmp/mw-export-page-png`,
  `/tmp/mw-export-zip`, `/tmp/mw-export-cbz` (не коммитятся).

## 13. Вердикт

**READY WITH OPEN ISSUES.**

AI provider/keyring/chat и реальный Gemini batch, OCR selection/region,
GUI export page/ZIP/CBZ и защита от перезаписи подтверждены фактически.
Windows/macOS GUI, AI chapter-translation GUI, часть export-форматов и
pivot/декоративные CJK остаются PARTIAL/NOT TESTED/DEFERRED. Критических
P0/P1 дефектов не обнаружено; оставшиеся ограничения зафиксированы в
`docs/MASTER_ISSUE_REGISTRY.md`.


---

# Functional acceptance — Stage 2 (2026-12-13)

Дополнение к отчёту выше. Вход `4ef0a93`; версия 1.4.9; push/tag/release не
выполнялись.

## A. AI chapter translation через OCR-панель (реальный GUI, Gemini)

Провайдер: Google Gemini, модель `gemini-3.1-flash-lite`, ключ в Linux
secret-service keyring (`gnome-keyring` + `dbus-run-session`). Ключ не выводился.

Фактически пройдено:

1. Открыт документ (3 страницы 800×1200).
2. Инструмент OCR → рамка по тексту → авто-OCR: `你好，世界` (91 %, 610×175).
3. Ручная правка исходника в панели (`!`), счётчик 5→6 симв.
4. «В регионы» → OCR-регион добавлен (dirty), рамка на холсте.
5. Второй регион: рамка по `欢迎来到漫画` → OCR → «В регионы» (Регионов: 2).
6. Перевод из OCR-панели (per-region «Перевести») → реальный Gemini:
   - `你好，世界!` → `Привет, мир!`
   - `次迎来到漫画` → `Добро пожаловать в мир манги`
   (2 записи, разные `regionId`, без дублей; исходник сохранён).
7. «В текст» → текстовый блок на странице; commit «Готово».
8. Ctrl+Z / Ctrl+Shift+Z — блок убирается/возвращается.
9. Сохранение проекта; `project.json`: 2 `ocr_regions`, 2 `translations`,
   `regionId`↔`itemId` на месте.
10. Закрытие и повторное открытие: через File → «Открыть проект», а также
    запуском приложения с путём `.zpproj`.
11. После переоткрытия текст `Привет, мир!`, оба перевода и привязка к
    регионам на месте; keyring-ключ распознан («Ключ сохранён в системном
    хранилище»).
12. Ошибка провайдера: модель `gemini-nonexistent-model-xyz` →
    статус «ошибка», сообщение «Модель или endpoint не найдены (404)», прошлый
    перевод сохранён. Возврат модели → повторный запрос → «переведено».
13. Смена целевого языка ru→en: регион 1 → `Hello, world!`; возврат ru →
    `Привет, мир!`.

Не проверены отдельно (AUDIT-09, PARTIAL): пустой текст, сетевой timeout
(отличать от 404), кнопка отмены перевода, смена Manga Profile.

## B. Export Matrix (GUI, файлы проверены)

| Scenario | Expected | Actual | GUI | Result |
| --- | --- | --- | --- | --- |
| Chapter + JPEG+ZIP | jpg + zip | `001.jpg` 800×3600 + `ch1.zip` (валиден, `001.jpg`) | да | PASS |
| Pages + CBZ | 3 стр. | `001..003.jpg` 800×1200 + `ch1.cbz` (порядок, валиден) | да | PASS |
| Page + PNG | 1 png | `001.png` 800×1200 | да | PASS |
| Chapter + JPEG-long | 1 файл | `ch1.jpg` 800×3600 | да | PASS |
| Range 2–3 + JPEG parts, scale 50 %, q60 | 2 файла 400×600 | `002.jpg`/`003.jpg` 400×600, порядок и содержимое верны | да | PASS |
| Pages + PSD | PSD по страницам | `001..003.psd` `8BPS` 800×1200 RGBA | да | PASS |
| Chapter + mobile | уменьш. ширина | `001.jpg` 720×3240 + zip | да | PASS |
| Chapter + folder-only | без архива | `001.jpg`, .zip нет | да | PASS |
| Non-empty dir | отказ | toast, файлы не перезаписаны | да | PASS |
| Disk-full (tmpfs 256K) | ошибка | «Ошибка экспорта: No space left on device (os error 28)» | да | PASS (усечённый файл остаётся — EXPORT-DF-01) |

Не проверено: отмена экспорта (нет кнопки, EXPORT-CANCEL-01), права-запрещённый
каталог (покрыт disk-full), очень большие главы (кроме прежних замеров).

## C. OCR quality (ignored, fixtures)

После установки `tesseract-ocr-*-vert`: `ocr_region_reads_vertical_japanese`,
`..._vertical_chinese`, `..._vertical_chinese_auto_stays_simplified`,
`page_ocr_detects_vertical_japanese`, `page_ocr_reads_explicit_vertical_language`
— PASS; outlined caption, multilingual, inverted — PASS. На синтетике OCR
прочитал `欢` как `次` (декоративный/контурный глиф) — модель-ограничение
(OPEN 1.4.6-10).

## D. Windows/NSIS

Не выполнялось. В песочнице нет Windows runner, wine, makensis и MSVC target.
`windows-installer.yml` (windows-latest, nsis, silent install/uninstall smoke)
существует и статически проверен. Windows GUI — NOT TESTED.

## E. Тесты

`tsc` PASS; `vitest` 400/400; `npm run build` PASS; `cargo test` 236 passed /
32 ignored; `clippy` 0; `fmt` PASS; `real_gemini_translation` PASS.

**Вердикт: READY WITH OPEN ISSUES.**
