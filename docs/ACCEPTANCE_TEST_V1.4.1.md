# Приёмочные проверки v1.4.1

Дата: 2026-12-12. Ветка `feature/v1.4.1-functional-completion`,
fallback base `04c6b08` (v1.4.0). Интеграционная ветка отсутствовала.

## Автоматические проверки

| Проверка | Результат |
| --- | --- |
| Frontend `npm test` | **302 PASS**, 40 файлов |
| Rust `cargo test --locked` | **193 PASS**, 15 ignored |
| TypeScript `tsc --noEmit` | PASS (в составе build) |
| `npm run build` | PASS |
| `cargo fmt --check` | PASS |
| `cargo clippy --all-targets` | **0 warnings** |
| `npm audit --audit-level=high` | 0 vulnerabilities |
| `verify_release.py --config-only` | 15/15 PASS |

## Реальные ignored-тесты

| Тест | Результат | Данные |
| --- | --- | --- |
| `ocr_region_reads_vertical_japanese` | PASS | `こんにちは` |
| `vertical_cjk_region_reads_top_to_bottom` | PASS | `你\n好\n世\n界` |
| `real_gemini_translation_batch` | PASS | `你好，世界` → `Привет, мир`; `谢谢你` → `Спасибо` |
| `real_openrouter_translation_batch` | BLOCKED | HTTP 402/429 на аккаунте |
| `real_chapter_ocr` | PASS | 82 стр., 394 региона, 0 ошибок, 65,4 с |
| `real_chapter_export_all_formats` | PASS | jpg-parts, jpg-long, png, zip, cbz, folder |
| `real_project_save_and_open` | PASS | 82 стр., 800×41240; save 24,2 с / open 12,4 с |
| `offline_mt_real_translates_zh_to_ru_via_english` | PASS | `Hello.` / `Добрый день, это комический разговор.` |

## GUI (Xvfb 1600×1000, debug v1.4.1)

| Сценарий | Результат | Скриншот |
| --- | --- | --- |
| Запуск и ZIP-импорт | PASS | `acceptance-v1.4.1/zip-import.jpg` |
| Бейдж версии v1.4.1 | PASS | `v1.4.1-app.jpg` |
| Dirty: создание фигуры | «Не сохранено» | `dirty-after-change-v1.4.1.jpg` |
| Dirty: Undo к сохранённому | «Сохранено» | `dirty-cleared-after-undo-v1.4.1.jpg` |
| Dirty: Save → Undo | «Не сохранено» | `dirty-after-save-undo-v1.4.1.jpg` |
| OCR CJK без пробелов | PASS (v1.4.0 evidence) | `ocr-cjk-no-spaces-v1.4.0.jpg` |
| Вертикальный OCR | PASS (v1.4.0 evidence) | `vertical-ocr-v1.4.0.jpg` |
| Split View | PASS (v1.4.0 evidence) | `split-view-v1.4.0.jpg` |

## Статусы

| Направление | Статус |
| --- | --- |
| ZIP/CBZ security | PASS |
| OCR horizontal | PASS |
| OCR vertical CJK | PASS |
| Page OCR multi-region | PASS |
| Manual multi-region OCR | PARTIAL |
| OCR panel edit/translate/insert | PASS |
| AI Gemini | PASS |
| AI OpenRouter | BLOCKED (аккаунт) |
| AI Ollama/OpenAI | NOT TESTED |
| Pivot | PASS |
| Inline text | PARTIAL (rich-text/IME) |
| Shapes | PASS |
| Crop/Undo | PASS |
| Save/open | PASS |
| Export | PASS |
| Split View sync | PASS (unit) |
| Dirty flag | FIXED_VERIFIED |
| Windows GUI/NSIS | BLOCKED |
| Updater | BLOCKED |

## Ограничения

- Интеграционная ветка `feature/v1.4.1-integration` отсутствовала; base —
  `origin/main` `04c6b08`.
- Windows GUI/NSIS не проверялись.
- AI Ollama/OpenAI без ключа/сервера; OpenRouter — 402/429.
- Ручной multi-region OCR и rich-text по словам не реализованы.
- Updater не подписан.
