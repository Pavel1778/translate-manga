# Готовность v1.4.1

## Вердикт

**READY FOR INTEGRATION.**

Ветка `feature/v1.4.1-functional-completion` содержит v1.4.0 + перенесённые
изменения v1.3.3 + исправление dirty-флага. Автоматические проверки и реальные
OCR/AI тесты пройдены. Релиз не создавался.

## Что готово

| Направление | Статус | Доказательство |
| --- | --- | --- |
| v1.4.0 сохранён | PASS | base `04c6b08`; vertical CJK, target language, retry, clippy 0 |
| v1.3.3 сохранён | PASS | cherry-picks `aba4ab8`, `05ab3e2` |
| Dirty flag | FIXED_VERIFIED | `dirtyState.test.ts` + GUI |
| ZIP/CBZ security | PASS | 193 Rust tests |
| OCR horizontal/vertical | PASS | 82 стр. + `jpn_vert` |
| Page OCR multi-region | PASS | 28 регионов (v1.4.0 GUI) |
| AI Gemini | PASS | реальный запрос |
| Pivot | PASS | Argos zh→ru |
| Save/open/export | PASS | реальные 82 стр. |
| Split View sync | PASS | `SplitView.test.tsx` |
| Linux build | PASS | `npm run build`, debug app |
| Clippy | PASS | 0 warnings |

## Не готово

| Направление | Статус |
| --- | --- |
| Manual multi-region OCR | PARTIAL |
| Rich-text по словам / IME | PARTIAL / NOT TESTED |
| AI Ollama/OpenAI | NOT TESTED |
| AI OpenRouter | BLOCKED (402/429) |
| Windows GUI/NSIS | BLOCKED |
| Updater signing | BLOCKED |
| Интеграционная ветка | ОТСУТСТВУЕТ; нужен retarget PR |

## Release Gate

Релиз v1.4.1 не выпускается этим агентом. Для выпуска Integration Owner должен:

1. Создать/опубликовать `feature/v1.4.1-integration`.
2. Перенацелить PR или влить fallback-ветку.
3. Повторить полный набор проверок на интеграционном HEAD.
4. Проверить Windows GUI/NSIS и updater отдельно.
5. Только после этого создавать тег/релиз v1.4.1.
