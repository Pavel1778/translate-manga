# Отчёт о разработке v1.4.0

Дата: 2026-12-11. База: `main` = `d617429` (v1.3.2 уже опубликован).
Целевая версия этого прохода — **1.4.0**, потому что тег `v1.3.2` существует
и не перезаписывается.

## 1. Восстановление и исходное состояние

Sandbox новый, рабочая директория создана заново. Проверено непосредственно:

- `/workspace/project/translate-manga` — Git-репозиторий, remote
  `https://github.com/Pavel1778/translate-manga.git`;
- `HEAD` / `origin/main` = `d617429` (`docs: record v1.3.2 release…`);
- тег `v1.3.2` → `93d9504`; теги `v1.0.0 … v1.3.2` на месте;
- веток, кроме `main`, нет (локальных и удалённых); уникальных коммитов вне
  `main` не обнаружено;
- незакоммиченных изменений, stash, merge/rebase/cherry-pick нет;
- `git bundle --all` сохранён в `/workspace/project/.backups/`
  (`original_HEAD.txt`, `original_tags.txt`, bundle 277 МБ).

Восстанавливать ветку `feature/v1.3.2-development` не потребовалось: её работа
уже влита в `main` (`fd9d77f`), а релиз 1.3.2 опубликован.

## 2. Базовая проверка до изменений

| Проверка | Результат |
| --- | --- |
| `npm ci` | PASS |
| `npm test` | 287 PASS, 39 файлов |
| `npm run build` (`tsc --noEmit && vite build`) | PASS |
| `cargo fmt --check` | PASS |
| `cargo test --locked` | 189 PASS, 1 FAILED (собственный новый тест, исправлен), 12 ignored |
| `cargo clippy --all-targets` | 6 warnings (`too_many_arguments`) |
| `npm audit` | 0 vulnerabilities |

Примечание: до установки `cmake`/`clang` сборка `ct2rs` падала; зависимости
установлены в песочницу (`pkg-config`, GTK/WebKitGTK, `cmake`, `clang`,
`tesseract-ocr` + `chi_sim/jpn/kor/rus/eng` + вертикальные пакеты, `xvfb`,
`xdotool`, ImageMagick).

## 3. Улучшения OCR

### 3.1. Пробелы между CJK-глифами

- **Проблема:** Tesseract отдаёт по одному глифу на «слово»; `parse_tsv`
  склеивал слова через пробел, поэтому в панель и перевод уходило
  `"你 好 世 界"`.
- **Первопричина:** безусловный `join(" ")` в `ocr.rs::parse_tsv`.
- **Исправление:** `join_line_words` — пробел только между
  space-delimited символами; CJK-глифы и CJK-пунктуация склеиваются.
  Смешанный текст сохраняет разделитель (`"漫画 Studio"`).
- **Тесты:** `cjk_glyphs_are_joined_without_spaces`,
  `latin_words_keep_their_spaces`,
  `cjk_punctuation_and_mixed_script_are_joined_correctly`.
- **GUI:** распознано `"你好世界 / 这是漫画对话"` без пробелов
  (`docs/acceptance-v1.3.2/v1.4.0-ocr-cjk-no-spaces.jpg`).

### 3.2. Вертикальный CJK

- **Проблема:** вертикальный японский/китайский читался горизонтальными
  моделями частично (`ん に ち は`, потеря `こ`).
- **Исправление:** для высокой области (`h > 1.25·w`) и языка CJK
  добавляется проход `jpn_vert`/`chi_sim_vert`/`chi_tra_vert`/`kor_vert`
  с PSM 5. Проходы сравниваются по числу непустых символов с весом
  уверенности (пробелы/переводы строк не считаются). Колонки читаются
  справа налево и склеиваются без пробелов.
- **Языки в UI:** добавлены `jpn_vert`, `chi_sim_vert`, `chi_tra_vert`,
  `kor_vert`; недоступный пакет помечается «нет пакета».
- **Тест:** `vertical_models_are_mapped_only_for_cjk`,
  `weighted_score_prefers_confident_text`; реальный ignored-тест
  `ocr_region_reads_vertical_japanese` — PASS.
- **GUI:** `jpn+eng` + PSM 5 → `こんにちは`, 160×510, 454 мс
  (`v1.4.0-vertical-ocr.jpg`).

## 4. Улучшения перевода

### 4.1. Целевой язык AI-перевода

- **Проблема:** оба вызова `ai_translate_batch`/`ai_translate_selection`
  передавали жёстко `"русский"`; выбрать другой язык было нельзя.
- **Исправление:** `AI_TARGET_LANGUAGES` (14 языков) в `lib/mt.ts`;
  `AppSettings.targetLanguage` (версия настроек 4) с миграцией; выбор в
  «Настройках ИИ»; значение читается через ref, чтобы не устаревать в
  замыканиях чата.
- **Тесты:** `targetLanguage` миграция/round-trip (4), `aiTargetPrompt`
  (3).
- **GUI:** выбор «Английский», сохранение и восстановление после перезапуска
  (`v1.4.0-settings-target-language.jpg`,
  `v1.4.0-target-language-persisted.jpg`).

### 4.2. Повтор запросов

- **Проблема:** LibreTranslate/DeepL падали на первом же 429/5xx/таймауте.
- **Исправление:** `translate_chunk` — до 3 попыток с задержкой 250/500 мс;
  повторяются 429, 5xx, таймауты и сетевые ошибки. Неверный ключ (403) и
  битый JSON не повторяются.
- **Тесты:** `libretranslate_retries_a_transient_server_error` (500 → 200,
  ровно 2 запроса), `libretranslate_reports_http_error` (3×429, ровно 3
  запроса), `permanent_errors_are_not_retried` (403, 1 запрос).

### 4.3. Форматирование при нарезке

- **Проблема:** куски одного абзаца склеивались через `"\n\n"`, из-за чего
  один бабл превращался в два абзаца.
- **Исправление:** `chunk_text_with_breaks` хранит, был ли разрыв абзацным;
  `join_translations` восстанавливает `\n\n` только там, где он был, ставит
  пробел внутри абзаца для латиницы и не ставит пробел между CJK.
- **Тесты:** 5 unit-тестов на нарезку/склейку.

### 4.4. Pivot и SentencePiece

- **Проблема:** офлайн-перевод возвращал `▁Hello.` — маркер начала слова
  SentencePiece попадал в текст.
- **Исправление:** `clean_sentencepiece` заменяет `▁` пробелом, убирает
  пробелы вокруг CJK и схлопывает дубли.
- **Проверка:** реальные модели Argos `zh→en` и `en→ru` (291 МБ, установлены
  в `/tmp/mt-models`): `zh→en` = `Hello.`, `zh→ru` через английский pivot =
  `Добрый день, это комический разговор.`; маркер отсутствует.
- **Тест:** `sentencepiece_markers_are_stripped`,
  `spaces_around_cjk_are_removed`, `latin_spaces_are_preserved` + усиленный
  ignored-тест.

## 5. Clippy

6 предупреждений `too_many_arguments` (`cleaner::inpaint_rect`,
`pages::blit_region`, `pages::split_page_line`, `render::draw_text_run`,
Tauri-команды `inpaint_rect` и `ai_translate_selection`) закрыты
`#[allow(clippy::too_many_arguments)]`: сигнатуры заданы геометрией и IPC,
разбиение на структуры затронуло бы десятки вызовов без пользы.
`cargo clippy --all-targets` → **0 warnings**.

## 6. Версия в интерфейсе

Бейдж версии был жёстко `v1.3.2`. Теперь `MenuBar` читает `getVersion()` из
Tauri; в собранном приложении отображается `v1.4.0`.

## 7. Тесты

| Набор | Результат |
| --- | --- |
| Frontend | **294 PASS** (39 файлов) |
| Rust | **193 PASS**, 12 ignored |
| `cargo fmt --check` | PASS |
| Clippy | **0 warnings** |
| TypeScript / production build | PASS |
| `npm audit` | 0 vulnerabilities |
| Disk Guard | **26 PASS** |

Реально пройденные ignored-тесты:

- `ocr_region_reads_vertical_japanese` — `jpn_vert` + PSM 5 → `こんにちは`;
- `offline_mt_real_translates_zh_to_ru_via_english` — реальные модели Argos.

## 8. GUI (Xvfb 1600×1000, debug-сборка 1.4.0)

| Сценарий | Результат |
| --- | --- |
| Запуск с ZIP-аргументом | 3 страницы, `900×720`, бейдж `v1.4.0` |
| `End` / `Home` | страница 3/3 и возврат, статус синхронизирован |
| OCR китайского | `你好世界 / 这是漫画对话`, 95%, 295 мс |
| Вертикальный OCR | `こんにちは`, 93%, 454 мс |
| Офлайн-перевод | `Здравствуйте, мир. Это комический разговор.` |
| Вставка текста на страницу | текстовый блок создан |
| `Ctrl+Z` | вставка отменена |
| Настройки → целевой язык | выбор и сохранение после перезапуска |
| Split View (`Ctrl+Shift+D`) | оригинал/результат, 260% |
| Фигура (`U`) | создана, инструмент остался «Прямоугольник» |
| Crop (`C`) | инструмент активен (рамка проверена ранее) |

Скриншоты: `docs/acceptance-v1.3.2/v1.4.0-*.jpg`.

## 9. Ограничения

- Windows GUI/NSIS не проверялся: нет Windows VM; CI собирает и тестирует
  Rust на `windows-latest`, но установщик не запускался.
- AI LLM-провайдеры не проверены реальным ключом; проверены коды, повторы,
  таймауты и локальные HTTP-стенды.
- Качество pivot на длинных текстах не измерено; проверены реальные короткие
  фразы и отсутствие маркера.
- Updater не подписан: нет production-секретов.
- Экспорт в GUI не завершён (диалог открывается); экспорт покрыт Rust-тестами.
- Вертикальные языковые пакеты Tesseract нужно устанавливать отдельно.

## 10. Git и публикация

- `main` = `4b84f24` (поверх `origin/main` `78f8c80`; rebase без конфликтов).
- Аннотированный тег `v1.4.0` → `07ed9f1` (commit `4b84f24`).
- GitHub Release: https://github.com/Pavel1778/translate-manga/releases/tag/v1.4.0
- Приложены: DEB (6 242 996 Б), AppImage (87 312 888 Б), `SHA256SUMS.txt`,
  `KNOWN_LIMITATIONS.md`.
- Опубликованные файлы скачаны обратно, `sha256sum -c` → оба `OK`.
- Тег `v1.3.2` и его релиз не изменялись.
