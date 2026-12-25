# Отчёт о разработке v1.4.4 (follow-up к опубликованному v1.4.3)

Дата: 2026-12-12. Единая рабочая ветка `feature/v1.4.2-functional-quality`,
затем `main`.

## 0. Почему 1.4.4

Пока шёл этот проход, параллельная линия уже опубликовала **v1.4.3**
(`origin/main` = `d920394`, аннотированный тег `v1.4.3` → `7b02bcc` →
`d920394`, GitHub Release с DEB/AppImage в 18:57). Переписывать опубликованный
тег и релиз запрещено, поэтому наши дополнительные исправления выпущены как
**1.4.4**. Теги `v1.4.3` и старше не изменялись.

Ветка была слита с `origin/main` (merge `762ae87`); код v1.4.3 сохранён:

- multi-region OCR («Распознать выбранные регионы», перемещение/размер);
- авто-выбор `chi_sim`/`chi_tra` (`chi_auto`) и OCR-benchmark;
- glossary-protected offline-перевод;
- PR #9 (Escape после вставки не оставляет dirty);
- экспортные тесты и acceptance v1.4.3.

Поверх этого добавлены исправления 1.4.4.

## 1. Git

- Исходный `main`/`origin/main` этого прохода: `3b7f35c` (v1.4.2).
- Параллельная линия: `3b7f35c` → `d920394` (v1.4.3, опубликован).
- Рабочая ветка: `feature/v1.4.2-functional-quality`.
- Merge опубликованного v1.4.3: `762ae87`.
- Версия 1.4.4 в `package.json`, `Cargo.toml`, `Cargo.lock`,
  `tauri.conf.json`.
- Теги `v1.4.2`, `v1.4.3` и их релизы не перезаписывались.

## 2. Новые дефекты 1.4.4

Полные записи — `docs/KNOWN_ISSUES_AND_FIXES.md`, раздел «1.4.4».

| ID | Компонент | Severity | Проблема | Root cause | Исправление | Проверка | Статус |
| --- | --- | --- | --- | --- | --- | --- | --- |
| 1.4.4-01 | dirty flag | S2 | commit без правок делал документ грязным | безусловный `setDirty(true)` | `dirtyAfterEdit(changed, …)` | 3 unit-теста | FIXED_VERIFIED |
| 1.4.4-02 | OCR | S1 | валидный вертикальный CJK отбрасывался как шум | `text_quality_ratio` делил токены на глифы | CJK-глифы считаются единицами текста | unit + vertical fixture | FIXED_VERIFIED |
| 1.4.4-03 | OCR page | S2 | page OCR не использовал `_vert`; явный вертикальный язык шёл через PSM 11 | не было вертикального прохода | PSM 5 для `*_vert`, сравнение с горизонтальным | 2 ignored-теста | FIXED_VERIFIED |
| 1.4.4-04 | OCR | S2 | полное вертикальное чтение проигрывало частичному | confidence 0 у одного глифа | prior ×1.1 для вертикали в высокой области | unit + real fixture | FIXED_VERIFIED |
| 1.4.4-05 | Offline MT | S1 | длинный абзац обрезался моделью | весь абзац одним запросом | chunking по предложениям (400 симв.) | unit + real 584-симв. перевод | FIXED_VERIFIED |
| 1.4.4-06 | Offline MT tests | S3 | real-тесты гонялись за `ZPS_DATA_DIR` | не все брали lock | lock во всех env-тестах | serial/parallel прогон | FIXED_VERIFIED |
| 1.4.4-07 | UI | S3 | текст в select «Переводчика» обрезан | `h-7` + `py-1.5` в WebKitGTK | `py-0` | GUI до/после | FIXED_VERIFIED |
| 1.4.4-08 | OCR UI | S2 | нет batch multi-region | — | реализовано в v1.4.3, унаследовано | acceptance v1.4.3 | SUPERSEDED |
| 1.4.4-09 | Offline MT | S3 | отмена не прерывает backend-поток | нет cancel-токена | — | — | PARTIAL |
| 1.4.4-10 | Windows | S2 | GUI/NSIS не проверялись | нет Windows-среды | — | — | BLOCKED |

## 3. OCR

Движок: Tesseract 5.5.0. Установлены `chi_sim`, `chi_tra`, `eng`, `jpn`,
`kor`, `rus` и вертикальные `chi_sim_vert`, `chi_tra_vert`, `jpn_vert`,
`kor_vert` (tessdata_fast, официальный репозиторий).

Новое поверх v1.4.3:

1. **Вертикальный page OCR.** Для явного `*_vert` — PSM 5. Для
   горизонтального CJK с малым объёмом текста/низкой уверенностью —
   дополнительный `_vert` PSM 5, который заменяет результат только при лучшем
   score.
2. **Исправлен `text_quality_ratio`.** Раньше числитель считал токены, а
   знаменатель — CJK-глифы: корректное `中国文字` получало quality 0.25 и
   отбрасывалось при confidence < 60. Теперь каждый CJK-глиф — единица текста.
3. **Вертикальный prior.** `attempt_score` даёт вертикальному проходу ×1.1 в
   высокой области: полное `中国文字` больше не проигрывает частичному
   `中\n文\n字`.

Реальные результаты (merged-код):

- `ocr_region_reads_vertical_japanese` — PASS (`こんにちは`);
- `ocr_region_reads_vertical_chinese` — PASS (`中国文字`);
- `page_ocr_detects_vertical_japanese` — PASS;
- `page_ocr_reads_explicit_vertical_language` — PASS;
- `real_chapter_page_ocr_reads_credits_page` — PASS;
- `real_chapter_page_ocr_reads_title_page` — PASS (`包子漫画`, 2 региона, 4.3 с);
  декоративный `画` всё ещё иногда читается как `另/书` (PARTIAL);
- `real_chapter_ocr` (82 стр.) — 0 ошибок, 102 с (smoke, не точность).

## 4. Перевод

- Offline: CTranslate2 + Argos, без ключа и сети; модели `zh_en 1.9` и
  `en_ru 1.9` установлены в `/tmp/mts-models`.
- **Glossary (v1.4.3, унаследовано):** `林风` → `Линь Фэн`; реальный тест
  `offline_mt_real_glossary_preserves_names` PASS.
- **Длинный диалог (v1.4.3):** 5 абзацев сохранены;
  `offline_mt_real_long_dialogue_keeps_paragraphs` PASS.
- **Новое 1.4.4:** длинный абзац режется по предложениям (400 симв.) и не
  обрезается. `offline_mt_real_translates_long_paragraph`: 584 символа
  русского, PASS.
- `offline_mt_real_preserves_paragraphs` — PASS.
- `offline_mt_real_translates_zh_to_ru_via_english` — PASS
  (`Добрый день, это комический разговор.`).
- LibreTranslate без ключа сразу объясняет бесплатный офлайн-путь.
- GUI: «Перевести Китайский → Русский» без ключа, модели «2 уст.».

Ограничения: pivot уступает прямому переводу; «Отменить» не прерывает
backend-поток (1.4.4-09).

## 5. GUI (Xvfb 1600×1000, WebKitGTK)

Скриншоты — `docs/acceptance-v1.4.4/` (сняты на финальной сборке 1.4.4).

- Запуск главы 69: 82 страницы, `800 × 41240 px`, «Сохранено».
- OCR титула: `GC) 包子漫画`, inline-редактор.
- Escape после вставки: объект удалён, «Сохранено».
- Commit текста → «Не сохранено»; `Ctrl+Z` → «Сохранено».
- Офлайн-перевод без ключа.
- Select «Переводчика» показывает полный текст (исправление 1.4.4-07).
- Split View: оригинал/результат, синхронный зум.
- Фигура: инструмент остаётся «Прямоугольник» после создания.

## 6. Тесты

| Проверка | Результат |
| --- | --- |
| `npm test` | **316 PASS** (43 файла) |
| `npx tsc --noEmit` | PASS |
| `npm run build` | PASS |
| `npm audit --audit-level=high` | 0 |
| `cargo fmt --check` | PASS |
| `cargo clippy --locked --all-targets` | 0 warnings |
| `cargo test --locked` | **211 PASS**, 29 ignored |
| Вертикальный OCR (4 ignored) | PASS |
| Реальный offline MT (6 ignored) | PASS (glossary, длинный диалог, 584 симв.) |
| `verify_release.py --config-only` | 15/15 |
| GUI | OCR, Escape, commit/Undo, offline MT, Split View, фигура — PASS |

Не проводилось / заблокировано:

- Windows GUI/NSIS — нет Windows-среды (BLOCKED).
- `unshare -n` — `Operation not permitted`; offline-путь не создаёт HTTP-клиент.
- IME-ввод CJK через xdotool не автоматизируется.
- Batch multi-region — реализован в v1.4.3 (унаследовано), отдельно не
  перепроверялся в 1.4.4.

## 7. Артефакты 1.4.4

Будут добавлены после сборки: DEB, AppImage, SHA256SUMS. См.
`docs/ACCEPTANCE_TEST_V1.4.4.md` и `releases/1.4.4/`.

Артефакты:

- DEB: `releases/1.4.4/zato-pereveli-studio_1.4.4_amd64.deb`,
  4 476 292 Б, SHA256 `fde00e808a506f61e46046b90741ee2271e00a9b50d3eefdfcbcd2bea4162f2a`.
- AppImage: `releases/1.4.4/zato-pereveli-studio_1.4.4_amd64.AppImage`,
  97 212 920 Б, SHA256 `439437e902ce846676583514b9e63b5915bca292abd825e5977a5e76db69a068`.
  В git не кладётся (`.gitignore: releases/*/*.AppImage`), заливается в Release.
- `releases/1.4.4/SHA256SUMS.txt` проверен `sha256sum -c`.
- DEB распакован, `ldd` без отсутствующих библиотек, запущен под Xvfb с главой 69
  (82 стр.), версия `v1.4.4`.
- AppImage запущен под Xvfb (`APPIMAGE_EXTRACT_AND_RUN=1`) с главой 69,
  версия `v1.4.4`, 82 стр.
- GUI-скриншоты финальной сборки: `docs/acceptance-v1.4.4/`.

## 8. Публикация

- Релизный коммит `main`: `fe39751` (push `d920394..fe39751`); docs — `4816fb0`, `2e229a5`.
- Тег `v1.4.4` → `635a87e` → `fe39751`.
- GitHub Release: https://github.com/Pavel1778/translate-manga/releases/tag/v1.4.4
- Ассеты скачаны и проверены `sha256sum -c` → оба OK.
- CI на `main`: run `49020087829`, success (3m51s).

## 9. Финальные реальные проверки на `main`

- `real_chapter_ocr` (82 стр.): 188 регионов, 18 пустых, 0 ошибок,
  44,9 с.
- `real_chapter_export_all_formats`: jpg-parts / jpg-long / png / zip / cbz /
  folder, 82 стр., 155,8 с, RSS ≤ 183 МБ.
- `real_project_save_and_open`: 800×41240, save 24,2 с / open 12,6 с.
- Вертикальный OCR (4 ignored) и offline MT (6 ignored) — PASS.
