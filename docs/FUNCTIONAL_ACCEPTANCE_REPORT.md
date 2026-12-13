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
