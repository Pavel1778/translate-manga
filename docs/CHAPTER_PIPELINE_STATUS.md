# Состояние конвейера по всем главам (2026-12-24)

- Ветка: `exp/ppocr-boxes`. Артефакт инвентаря: `workspace/audits/CHAPTER_INVENTORY.json`.
- Этот документ — про **весь корпус**, а не про приёмку главы 69 (она в
  `docs/EXPERIMENT_PPOCR_BOXES.md`).

## Инвентарь 183 глав (16 291 страница)

| Статус | Глав | Что значит |
| --- | --- | --- |
| `rendered` | 12 | страницы и PDF собраны |
| `needs_translation` | 10 | рендер есть, но есть строки `quota_exhausted`/`rejected` |
| `not_rendered` | 161 | нет ни рендера, ни перевода |

Переводы по корпусу: `ok` 609, `quota_exhausted` 21, `rejected` 2,
`watermark` 7, `legacy_cache` 2 622 (старые кэши без диагностики).

OCR есть у 23 глав (69–90). У глав 91–254 OCR не было — запущен проход
(см. «Что идёт сейчас»).

## Три блокера перевода (проверены по одному запросу каждый)

| Провайдер | Проверка | Результат |
| --- | --- | --- |
| Gemini (free tier) | `generateContent`, модель `gemini-flash-lite-latest` | `429 RESOURCE_EXHAUSTED`, `Retry-After` отсутствует |
| OpenRouter | `/api/v1/key` + `chat/completions` | ключ сообщает лимит 100 и остаток 99.8, но перевод отвечает `402 Insufficient credits: this account never purchased credits` |
| Argos (офлайн, zh→en→ru) | `argostranslate` + модели установлены | падение в `stanza`/`torch.load`: чекпоинт старого формата, torch 2.6 требует `weights_only=False`; обходить загрузку моделей не стал |

Ни один не является ограничением нашего кода: это внешние лимиты аккаунтов и
несовместимость библиотек. Поэтому переводить сейчас нечем — и подменять это
симуляцией или офлайн-машинным переводом без пометки нельзя.

## Что готово к моменту, когда провайдер заработает

1. **Провайдер-независимый клиент.** `scripts/translation.py`:
   `Translator(provider="gemini"|"openrouter")`, у OpenRouter свой транспорт
   (`OpenRouterTransport`) и нормализация ответа в общий формат. Классификация
   ошибок, `Retry-After`, jitter, ограничение параллелизма и прогресс по чанкам —
   общие для обоих.
2. **Путь отрисовки для новых реплик.** `draw_russian()` в эксперименте: клин →
   контрастный цвет → текст в боксе → проверка `no_fit`. Тест проверяет, что
   чернила остаются внутри бокса и цвет выбирается по тёмному/светлому фону.
3. **Пакетный прогон.** `scripts/experiments/chapter_batch.py`:
   - `--inventory` — пересчёт инвентаря (офлайн);
   - `--ocr 91-110` — распознавание страниц без API;
   - `--translate all` — один пробный запрос; при 429 выходит без цикла;
   - `--render all` — рендер глав, у которых есть переводы;
   - `--audit all` — двухдвижковый аудит по готовым страницам.
4. **Идемпотентность.** Повторный запуск не перезапрашивает успешные строки, не
   перерисовывает готовое, прогресс сохраняется после каждого чанка.

## Что идёт сейчас

`chapter_batch.py --ocr 91-110` — распознавание 20 глав (≈1 800 страниц). Это
единственная часть работы, которая не требует провайдера, и она сокращает
будущий прогон. Результат — `workspace/ocr/chapter-09X.json`…`chapter-110.json`.

## Команды на момент, когда провайдер даст доступ

```bash
# 1. добить 21 временную неудачу главы 69 (175 успешных не трогаются)
PYTHONPATH=/tmp/libs /usr/local/bin/python3 scripts/retry_translations.py --chapter 69

# 2. перевести все главы, где есть OCR, и отрисовать их
ZPS_TRANSLATOR=openrouter OPENROUTER_MODEL=qwen/qwen3-32b \
  PYTHONPATH=/tmp/libs /usr/local/bin/python3 scripts/experiments/chapter_batch.py --translate all
PYTHONPATH=/tmp/libs /usr/local/bin/python3 scripts/experiments/chapter_batch.py --render all

# 3. пересчитать инвентарь и аудит
PYTHONPATH=/tmp/libs /usr/local/bin/python3 scripts/experiments/chapter_batch.py --inventory --audit all
```

## Чего в этом документе нет

- Обещания, что офлайн-перевод «сойдёт»: качество zh→en→ru на обрывках OCR
  неприемлемо для приёмки, поэтому путь не включён.
- Приёмочных цифр по главам 71–90: их переводы получены старым клиентом
  (`legacy_cache`), часть строк пустая, статусы честные (`needs_translation`).
