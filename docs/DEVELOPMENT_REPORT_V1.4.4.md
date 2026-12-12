# Отчёт о разработке v1.4.3 (follow-up аудит v1.4.2)

Дата: 2026-12-12. Ветка `feature/v1.4.2-functional-quality` (единая рабочая
ветка), затем `main`.

## 0. Почему 1.4.3, а не повторный 1.4.2

В песочнице `origin/main` уже содержал опубликованный релиз **1.4.2**
(тег `v1.4.2` → `c4ca980` → `fa8e5ae`, GitHub Release с DEB/AppImage).
Переписывать опубликованный тег и релиз запрещено, поэтому
дополнительные исправления этого прохода выпущены как **1.4.3**.
Теги `v1.4.2` и старше не изменялись.

## 1. Git

- Репозиторий: `https://github.com/Pavel1778/translate-manga`
- Рабочая копия: `/workspace/project/eb049c7d6fdb46d496854954a0155e34/translate-manga`
- Исходный `main`/`origin/main`: `3b7f35c3b0c96b3f59417cca0d3a1c168c8c98b4`
  (`docs: record v1.4.2 release, tag and verified assets`)
- Рабочая ветка: `feature/v1.4.2-functional-quality`
- Тег `v1.4.1`: `4f42f85` → `07a16ed` — не изменялся.
- Тег `v1.4.2`: `c4ca980` → `fa8e5ae` — не изменялся.
- Рабочее дерево на старте: чистое, stash пуст, backup/bundle не требовались.

## 2. Интеграция PR #9

PR #9 (`agent-2/v1.4.1: clear dirty flag on cancelled text insert`) открыт,
но не влит. В PR пять коммитов:

| Commit | Содержимое |
| --- | --- |
| `026ad7e` | **код-фикс**: пересчёт dirty после отмены свежей вставки |
| `893a158` | docs: аудит и GUI-скриншоты агента №2 |
| `b929a3c`, `ebf4381`, `54291a8` | docs: SHA и handoff |

В задании «fix commit» указан `893a158`, но это документационный коммит.
Реальный фикс — `026ad7e`. Он cherry-picked в рабочую ветку как
`0332990` (с `-x`, ссылка на исходный commit сохранена).

Проверено:

- `026ad7e` применяется к актуальному `main` без конфликтов;
- в `main` до интеграции был только фикс Undo (`39385e0`), отмена вставки
  dirty не пересчитывала;
- docs-коммиты PR #9 не переносились (их содержание уже отражено в
  `docs/AGENT2_AUDIT_V1.4.1.md`);
- regression test `src/lib/dirty.test.ts` проходит.

Дополнительно найден и исправлен родственный дефект: **commit без изменений**
(открыть блок, нажать «Готово», ничего не изменив) выставлял `dirty=true`.
Добавлен `dirtyAfterEdit()` и 3 теста.

## 3. Реестр дефектов (продолжение)

Полные записи — в `docs/KNOWN_ISSUES_AND_FIXES.md`, раздел «1.4.3».

| ID | Компонент | Severity | Проблема | Root cause | Исправление | Проверка | Статус |
| --- | --- | --- | --- | --- | --- | --- | --- |
| 1.4.3-01 | dirty flag | S2 | Escape после вставки оставлял dirty=true | откат не пересчитывал флаг | `isDirtyAfterHistory` после rollback | unit + GUI | FIXED_VERIFIED |
| 1.4.3-02 | dirty flag | S2 | commit без правок делал документ грязным | безусловный `setDirty(true)` | `dirtyAfterEdit(changed, …)` | 3 unit-теста | FIXED_VERIFIED |
| 1.4.3-03 | OCR | S1 | валидный вертикальный CJK отбрасывался как шум | `text_quality_ratio` делил токены на глифы | CJK-глифы считаются единицами текста | unit + vertical fixture | FIXED_VERIFIED |
| 1.4.3-04 | OCR page | S2 | page OCR не использовал `_vert`; явный вертикальный язык шёл через PSM 11 | не было вертикального прохода | PSM 5 для `*_vert`, сравнение с горизонтальным по score | 2 ignored-теста + GUI | FIXED_VERIFIED |
| 1.4.3-05 | OCR | S2 | полный вертикальный проход проигрывал частичному горизонтальному | confidence 0 у одного глифа | prior ×1.1 для вертикали в высокой области | unit + real fixture | FIXED_VERIFIED |
| 1.4.3-06 | Offline MT | S1 | длинный текст обрезался моделью | весь абзац уходил одним запросом | chunking по предложениям (400 симв.), абзацы отдельно | unit + real 584-символьный перевод | FIXED_VERIFIED |
| 1.4.3-07 | Offline MT tests | S3 | параллельные real-тесты гонялись за `ZPS_DATA_DIR` | не все тесты брали `MODEL_ENV_LOCK` | lock добавлен | serial + parallel run | FIXED_VERIFIED |
| 1.4.3-08 | UI | S3 | текст в select «Переводчика» обрезан по вертикали | `h-7` + `py-1.5` в WebKit | `py-0` | GUI до/после | FIXED_VERIFIED |
| 1.4.3-09 | OCR UI | S2 | нет batch multi-region (список областей → OCR всех) | архитектура single-region | — | — | OPEN |
| 1.4.3-10 | Offline MT | S3 | кнопка «Отменить» не останавливает backend-поток | нет cancel-токена | — | — | PARTIAL |
| 1.4.3-11 | Windows | S2 | GUI/NSIS не проверялись | нет Windows-среды | — | — | BLOCKED |

## 4. OCR

Движок: Tesseract 5.5.0 (LSTM). В песочнице установлены `chi_sim`, `chi_tra`,
`eng`, `jpn`, `kor`, `rus`, а также вертикальные `chi_sim_vert`,
`chi_tra_vert`, `jpn_vert`, `kor_vert` (tessdata_fast, официальный репозиторий).

Изменения:

1. **Вертикальный page OCR.** Если язык явно вертикальный (`jpn_vert` и т.п.),
   page OCR использует PSM 5, а не 11. Если язык горизонтальный, но страница
   дала мало текста/низкую уверенность, выполняется дополнительный проход
   `_vert` PSM 5 и принимается только при лучшем score.
2. **Исправлен `text_quality_ratio`.** Раньше числитель считал токены, а
   знаменатель — CJK-глифы, поэтому корректное `中国文字` получало quality 0.25
   и отбрасывалось при confidence < 60. Теперь каждый CJK-глиф — единица
   текста.
3. **Вертикальный prior.** Для высокой области вертикальный проход получает
   ×1.1: полное чтение `中国文字` (один глиф с confidence 0) больше не проигрывает
   частичному `中\n文\n字`.

Реальные результаты (эта песочница):

- `real_chapter_region_ocr_reads_bubble` — PASS (стр. 010, `没什么 / 多谢你了`);
- `real_chapter_region_ocr_reads_credits` — PASS (стр. 003,
  `根据爱奇艺阅读…`, `爱奇艺漫画…`, `原著: 八寻`);
- `real_chapter_page_ocr_reads_credits_page` — PASS;
- `real_chapter_page_ocr_reads_title_page` — PASS (`包子漫画`; 2 региона, 3.9 с);
  декоративный глиф `画` по-прежнему иногда читается как `另/书`;
- `ocr_region_reads_vertical_japanese` — PASS (`こんにちは`);
- `ocr_region_reads_vertical_chinese` — PASS (`中国文字`);
- `page_ocr_detects_vertical_japanese` — PASS (новый);
- `page_ocr_reads_explicit_vertical_language` — PASS (новый);
- `inverted_chinese_fixture_is_read` — PASS.

Полный `real_chapter_ocr` (82 стр., `recognize_page`, один проход): 82/82,
185 регионов, 19 пустых страниц, 0 ошибок, 102 с. Это smoke-тест геометрии и
устойчивости, а не оценка точности.

Ограничения: декоративные/outlined/stylized глифы Tesseract всё ещё путает;
внешний OCR-движок не добавлен; batch multi-region не реализован.

## 5. Перевод

- Offline: CTranslate2 + Argos, без ключа и без сети.
- Реально установлены `zh_en 1.9` и `en_ru 1.9` в `/tmp/mts-models`; тесты
  запускались с `ZPS_MT_MODELS=/tmp/mts-mt`.
- `offline_mt_real_translates_zh_to_ru_via_english`: `你好世界，这是漫画对话` →
  `Добрый день, это комический разговор.` (через английский).
- `offline_mt_real_preserves_paragraphs`:
  `Здравствуйте, весь мир.\n\nЭто комический разговор.` — абзац сохранён.
- Новый `offline_mt_real_translates_long_paragraph`: 584 символа русского без
  обрезки (≈67 с на CPU, pivot). До исправления длинный абзац уходил одним
  запросом и мог быть обрезан.
- LibreTranslate без ключа: приложение сразу объясняет бесплатный офлайн-путь,
  HTTP 400 не показывается.
- GUI: «Перевести Китайский → Русский» → `ГК) Книги булочек.` для
  `GC) 包子漫画`; модели показаны как «2 уст.».

Ограничения: pivot уступает прямому переводу; кнопка «Отменить» в панели
игнорирует результат, но не прерывает backend-поток (1.4.3-10).

## 6. GUI (Xvfb 1600×1000, WebKitGTK)

Скриншоты — `docs/acceptance-v1.4.3/`.

- Запуск главы 69: 82 страницы, `800 × 41240 px`, «Сохранено» (v143_launch).
- OCR титула: рамка, `GC) 包子漫画`, 64 %, 245×80, 1504 мс (v143_ocr).
- «Вставить на страницу» → inline-редактор открыт; Escape → объект удалён,
  «Сохранено» (v143_escape_clean).
- Текст → commit (`Ctrl+Enter`) → «Не сохранено»; `Ctrl+Z` → «Сохранено»
  (проверено, скриншоты 05/06 в рабочем журнале).
- Офлайн-перевод из OCR-панели (v143_offline_translation).
- Исправление обрезанного текста в select (v143_translator_selects).
- Split View: оригинал/результат, синхронный зум 65 % (v143_split).
- Фигура: создаётся, выделяется, инструмент остаётся «Прямоугольник»
  (v143_shape_tool).

## 7. Тесты и проверки

| Проверка | Результат |
| --- | --- |
| `npm test` | **310 PASS** (42 файла) |
| `npx tsc --noEmit` | PASS |
| `npm run build` | PASS |
| `npm audit --audit-level=high` | 0 vulnerabilities |
| `cargo fmt --check` | PASS |
| `cargo clippy --locked --all-targets` | 0 warnings |
| `cargo test --locked` | **206 PASS**, 26 ignored |
| Реальный OCR (10 ignored) | 10 PASS |
| `real_chapter_ocr` (82 стр.) | PASS, 102 с |
| `real_chapter_export_all_formats` | PASS: jpg-parts/jpg-long/png/zip/cbz/folder, 82 стр. |
| `real_project_save_and_open` | PASS: 800×41240, save 24 с / open 12,6 с |
| Реальный offline MT | zh→ru, абзацы, 584 симв. — PASS |
| `verify_release.py --config-only` | 15/15 PASS |
| GUI | OCR, Escape, offline MT, Split View, shape tool — PASS |

Не проводилось / заблокировано:

- Windows GUI/NSIS — нет Windows-среды (BLOCKED).
- Network-namespace тест (`unshare -n`) — в песочнице `Operation not permitted`;
  offline-путь не создаёт HTTP-клиент, проверен реальным прогоном без сети на
  уровне кода (BLOCKED для строгого namespace-доказательства).
- IME/ввод CJK через xdotool — не автоматизируется; Unicode-путь покрыт
  unit/GUI-текстом и Rust-тестами.
- Batch multi-region OCR — не реализован (OPEN).

## 8. Ограничения релиза

- Linux-only артефакты; Windows GUI не проверялся.
- Декоративные шрифты ограничены Tesseract.
- Offline pivot-перевод уступает прямому.
- Отмена offline-перевода не прерывает backend.
- Updater не подписан.
- AppImage >100 МБ в git не кладётся.

## 9. Артефакты 1.4.3

- DEB: `releases/1.4.3/zato-pereveli-studio_1.4.3_amd64.deb`,
  4 468 696 Б, SHA256 `7b94d3d9e5980166a732dec163eb3289d1987ef5cbbbc8d2f73cf2c8e872172f`.
- AppImage: `releases/1.4.3/zato-pereveli-studio_1.4.3_amd64.AppImage`,
  97 200 632 Б, SHA256 `abda9532fffb5a149902e2a2923a6e1d6ab19c893906e27b066a58a5e0156d63`.
  В git не кладётся (`.gitignore: releases/*/*.AppImage`), заливается в Release.
- `releases/1.4.3/SHA256SUMS.txt` создан и проверен `sha256sum -c`.
- DEB распакован (`dpkg-deb -x`), `ldd` не нашёл отсутствующих библиотек,
  бинарник запущен под Xvfb с главой 69 (82 стр.) — версия `v1.4.3`.
- AppImage запущен под Xvfb (`APPIMAGE_EXTRACT_AND_RUN=1`, FUSE нет) с главой
  69 — версия `v1.4.3`, 82 стр.
- Скриншоты запуска: `docs/acceptance-v1.4.3/v143_appimage.jpg`,
  `v143_deb.jpg`.
