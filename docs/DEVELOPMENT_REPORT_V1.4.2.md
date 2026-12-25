# Отчёт о разработке v1.4.2

Дата: 2026-12-12. Ветка `feature/v1.4.2-functional-quality`.
База: `ef08d5e83c6353550dc7e1bcd35ee5a6883de2f0` (v1.4.1).

## 1. Исходное состояние

`main`/`origin/main` = `ef08d5e`; тег `v1.4.1` → `4f42f85` → `07a16ed`.
Рабочее дерево чистое, операций merge/rebase не было. v1.4.1 и предыдущие
релизы не перезаписывались.

## 2. Аудит: что проверено

- OCR pipeline (`src-tauri/src/ocr.rs`), OCR UI (`OcrToolPanel`, `OcrPanel`),
  App-оркестрация.
- Offline MT (`offline_mt.rs`), интерфейс моделей (`OfflineModels`),
  LibreTranslate/DeepL (`mt.rs`), AI-провайдеры.
- Вставка текста, inline editor, история, dirty flag, слои, Split View,
  ZIP/CBZ, экспорт, сохранение.
- Реальные страницы `Глава_69.zip`: 82 страницы WebP; выбраны 001 (титул),
  003 (credits), 010 (бабл).

## 3. Найденные и исправленные дефекты

| ID | Компонент | Severity | Проблема | Root cause | Исправление | Проверка | Статус |
| --- | --- | --- | --- | --- | --- | --- | --- |
| 1.4.2-01 | OCR | S2 | нет preprocessing | сырой RGB в Tesseract | contrast/binary/invert/upscale + выбор по score | unit + inverted fixture + real pages | FIXED_VERIFIED |
| 1.4.2-02 | OCR page | S2 | один шумный регион | первый CJK-проход без оценки; нет фильтра | PSM 3/4/6/11, `chars×conf³`, фильтр мусора | real title/credits, 20 стр./14 с | FIXED_VERIFIED |
| 1.4.2-03 | LibreTranslate | S2 | HTTP 400 без ключа | запрос уходил на публичный endpoint | понятное сообщение до запроса | unit | FIXED_VERIFIED |
| 1.4.2-04 | Offline MT | S1 | ja_en не ставился | `Path::is_dir` вместо ZIP-флага; нет config/txt | ZIP dir skip, default config, txt vocab | real archive + ja→ru | FIXED_VERIFIED |
| 1.4.2-05 | Offline MT | S2 | терялись абзацы | весь текст одним блоком | перевод по `\n\n` | real zh→ru | FIXED_VERIFIED |
| 1.4.2-06 | OCR UI | S2 | ручной OCR не сохранялся | не было действия | «В регионы» + upsert | unit + GUI toast | FIXED_VERIFIED |
| 1.4.2-07 | OCR UI | S3 | повторный OCR затирал правки | нет подтверждения | confirm | unit | FIXED_VERIFIED |
| 1.4.2-08 | OCR | S2 | декоративные шрифты | ограничение Tesseract | preprocessing/PSM улучшили, но не решили | real title (画→另) | PARTIAL |
| 1.4.2-09 | OCR | S3 | внешний движок | не интегрирован | — | — | NOT_TESTED |

## 4. OCR

- Движок: Tesseract 5.5.0, LSTM; установлены chi_sim, chi_sim_vert,
  chi_tra_vert, eng, jpn, jpn_vert, kor, kor_vert, rus.
- Preprocessing: percentile contrast stretch, Otsu binarization, inversion for
  dark backgrounds, 2× Lanczos upscale for small regions. Варианты
  сравниваются по `chars × (confidence/100 + 0.2)`.
- Page OCR: на странице с высокой средней confidence используется PSM 11; на
  шумной — PSM 11/6/4/3 и счёт `chars × confidence³`; затем фильтр регионов
  `<45%` и мусорных по word-quality.
- Реальные результаты:
  - страница 010, бабл: `没什么， / 多谢你了。` — PASS;
  - страница 003: `根据爱奇艺阅读APP畅销榜top1同名小说改编`,
    `爱奇艺漫画 爱奇艺文学联合出品`, `原著: 八寻` — PASS;
  - страница 001: `包子漫画` найден; `本漫另由包子漫书...` — модель путает
    `画`→`另/书` (PARTIAL);
  - вертикальный JP `こんにちは`, CN `中国文字` — PASS;
  - инвертированный китайский fixture — PASS;
  - 20 реальных страниц: 14 с суммарно, 0 падений; 3 страницы без текста.
- Ограничение: декоративные/стилизованные глифы Tesseract всё ещё путает.
  PaddleOCR/ONNX не интегрированы (тяжёлая зависимость, отдельная доставка).

## 5. Перевод

- Offline: CTranslate2 + Argos. Бесплатно, без ключа, без сети.
- Установка моделей: one-click `zh→en + en→ru`; прогресс, отмена, список
  установленных пар.
- Исправлена установка старых пакетов (`ja_en 1.1`): ZIP-каталоги, отсутствие
  `config.json`, `shared_vocabulary.txt`.
- Абзацы сохраняются.
- Реальные проверки:
  - `zh→en`: `Hello.`;
  - `zh→ru`: `Добрый день, это комический разговор.`;
  - `ja→ru`: `Здравствуй, мир. Это комический разговор.`;
  - абзацы: `Здравствуйте, весь мир.\n\nЭто комический разговор.`;
  - network namespace (`unshare -n`): zh→ru PASS — сеть не нужна.
- LibreTranslate: без ключа и на публичном endpoint теперь сразу объясняет
  бесплатный офлайн-путь; DeepL/ключи остаются опциональными.
- Ограничение: качество pivot zh→en→ru ниже прямого перевода; длинные
  контексты не эталонированы.

## 6. GUI (Xvfb 1600×1000)

- Запуск v1.4.2 с ZIP: 3 страницы.
- OCR: `你好世界 / 这是漫画对话`, 95 %, 330×175.
- «В регионы»: тост «OCR-регион добавлен»; регион сохраняется в meta; повторное
  распознавание того же прямоугольника обновляет его.
- Офлайн-перевод: `Здравствуйте, мир. Это комический разговор.`
- Вставка: inline-редактор открыт и остаётся; commit/Undo/Escape — из 1.4.1,
  код не менялся.
- «Модели для офлайн-перевода»: «Китайский → русский готов: zh→en + en→ru
  установлены».
- Split View: PASS.
- Экспорт: диалог открывается; реальные файлы — Rust-тесты (PARTIAL).

Скриншоты: `docs/acceptance-v1.4.2/`.

## 7. Тесты

| Набор | Результат |
| --- | --- |
| Frontend | **306 PASS** (42 файла) |
| Rust Linux | **201 PASS**, 23 ignored |
| Windows Rust CI | см. ACCEPTANCE_TEST_V1.4.2 |
| `cargo fmt --check` | PASS |
| Clippy `--all-targets` | 0 warnings |
| TypeScript / build | PASS |
| `npm audit` | 0 vulnerabilities |
| `verify_release.py --config-only` | 15/15 |

Реально пройденные ignored-тесты: вертикальный JP/CN, бабл/credits/титул,
inverted fixture, zh→ru, ja→ru, абзацы, установка реального ja_en, offline в
network namespace.

## 8. Ограничения

- Windows GUI/NSIS не проверялся (Rust CI — отдельно).
- Декоративные шрифты: ограничение модели Tesseract.
- Внешний OCR-движок не добавлен.
- GUI-экспорт до файлов не автоматизирован.
- Updater не подписан.
- Качество pivot на длинных текстах не измерено.


## 9. Git и публикация

- Ветка `feature/v1.4.2-functional-quality` → PR #10 (merged).
- `main` = `fa8e5ae`; аннотированный тег `v1.4.2` → `c4ca980` → `fa8e5ae`.
- GitHub Release: https://github.com/Pavel1778/translate-manga/releases/tag/v1.4.2
- CI: 48991074377 (6e5a20a) и 48991686962 (fa8e5ae) — success; Windows
  200 PASS, 23 ignored.
- Ассеты: DEB 6 254 704 Б (`2e29fcec…`), AppImage 97 200 632 Б
  (`3b3d5685…`), SHA256SUMS, KNOWN_LIMITATIONS.
- Скачанные из релиза файлы проверены `sha256sum -c` → оба OK.
- Release-workflow по тегу отменён до публикации, чтобы не прикладывать
  непроверенный Windows EXE/NSIS; Linux-релиз опубликован вручную.
