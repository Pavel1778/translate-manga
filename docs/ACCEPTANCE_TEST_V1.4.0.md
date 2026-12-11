# Приёмочные проверки v1.4.0

Дата: 2026-12-11. Сборка: debug 1.4.0 + release-артефакты Linux.
База: `main` после `d617429`; тег `v1.3.2` не перезаписывался.

## Сводка

| Проверка | Результат | Доказательство |
| --- | --- | --- |
| Frontend unit/integration | **294 PASS**, 39 файлов | `npm test` |
| Rust unit tests | **193 PASS**, 12 ignored | `cargo test --locked` |
| `cargo fmt --check` | PASS | команда |
| `cargo clippy --all-targets` | **0 warnings** | команда |
| TypeScript `tsc --noEmit` | PASS | `npm run build` |
| Production build | PASS | `vite build` |
| `npm audit` | 0 vulnerabilities | `npm audit` |
| Реальный вертикальный OCR | PASS | `ocr_region_reads_vertical_japanese` |
| Реальный офлайн-pivot | PASS | `offline_mt_real_translates_zh_to_ru_via_english` |
| Disk Guard | **26 PASS** | `python3 -m unittest` |
| GUI: ZIP-импорт | PASS | `v1.4.0-zip-import.jpg` |
| GUI: End/Home | PASS | `v1.4.0-end-page3.jpg` |
| GUI: OCR CJK без пробелов | PASS | `v1.4.0-ocr-cjk-no-spaces.jpg` |
| GUI: вертикальный OCR | PASS | `v1.4.0-vertical-ocr.jpg` |
| GUI: офлайн-перевод | PASS | `v1.4.0-offline-translation.jpg` |
| GUI: целевой язык + перезапуск | PASS | `v1.4.0-target-language-persisted.jpg` |
| GUI: Split View | PASS | `v1.4.0-split-view.jpg` |
| GUI: фигура, инструмент не сбрасывается | PASS | `v1.4.0-shape-tool-stays.jpg` |
| GUI: Undo вставки текста | PASS | ручная проверка |
| Linux DEB | PASS | `releases/1.4.0/*.deb`, `dpkg -i`, запуск |
| Linux AppImage | PASS | `releases/1.4.0/*.AppImage`, запуск |
| SHA256SUMS | PASS | `sha256sum -c` |
| Windows Rust build/tests | PASS (CI) | `windows-latest`: 192 PASS, 12 ignored, run [48888245306](https://github.com/Pavel1778/translate-manga/actions/runs/48888245306) |
| Windows GUI/NSIS | BLOCKED | нет Windows VM |
| AI LLM-провайдеры | NOT TESTED | нет ключа |
| Updater signing | PARTIAL | нет production-секретов |
| Экспорт в GUI | PARTIAL | диалог открывается; формат покрыт Rust-тестами |

## Детали ключевых сценариев

### OCR китайского

1. Открыт ZIP с тремя страницами.
2. Инструмент OCR (`O`), рамка вокруг двух строк.
3. Результат: `你好世界` / `这是漫画对话`, уверенность 95 %, 330×175, 295 мс.
4. Пробелы между глифами отсутствуют (раньше было `你 好 世 界`).

### Вертикальный японский

1. Страница 200×620 с вертикальным `こんにちは`.
2. Язык `jpn+eng`; рамка 160×510.
3. Автоматически выбран `jpn_vert` + PSM 5.
4. Результат `こんにちは`, уверенность 93 %, 454 мс.

### Офлайн-перевод

1. OCR-текст передан в панель «Переводчик».
2. Провайдер «Офлайн», модели `zh→en` и `en→ru` (2 установлено).
3. Результат: `Здравствуйте, мир. Это комический разговор.`
4. Маркер SentencePiece `▁` отсутствует.

### Целевой язык

1. «Настройки ИИ» → «Язык перевода» → «Английский».
2. «Сохранить», приложение перезапущено.
3. После перезапуска выбран «Английский».

### Split View

1. `Ctrl+Shift+D`.
2. Две панели: «Оригинал» и «Результат», 260 %, независимые viewport.

## Не проверено

- Windows GUI, NSIS, файловые пути Windows — нет VM.
- Реальный LLM-перевод (Ollama/OpenAI/Anthropic/Gemini) — нет ключа.
- Полный экспорт из GUI (диалог выбора пути) — не автоматизирован.
- Подпись updater — нет ключей.
- Длительная стабильность (часы) — не измерялась.

## Проверка опубликованных файлов

```text
gh release download v1.4.0
sha256sum -c SHA256SUMS.txt
zato-pereveli-studio_1.4.0_amd64.deb: OK
zato-pereveli-studio_1.4.0_amd64.AppImage: OK
```

Релиз: https://github.com/Pavel1778/translate-manga/releases/tag/v1.4.0
