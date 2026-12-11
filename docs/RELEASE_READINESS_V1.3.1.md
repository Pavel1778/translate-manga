# Release Readiness — Manga Translation Studio v1.3.1 (Linux)

Дата: 10.12.2026. Ветка `fix/ux-ocr-offline-1.3.1`. Опубликованный v1.3.0 не
изменялся. Всё ниже — результат фактической проверки в этой и предыдущих
сессиях; где проверка невозможна — честно указано.

## Окружение проверки

- Debian 13 (trixie), Xvfb :99 1600×1000, release deb из текущей ветки (5.94 МБ).
- Изолированный профиль `ZPS_DATA_DIR`; Tesseract 5 с chi_sim/chi_tra/eng/jpn/kor/rus.
- Реальные Argos-модели `zh_en`+`en_ru` (CTranslate2) для офлайн-перевода.

## 1. Полный проход по старым 23 замечаниям

| # | Замечание | Статус | Код | Тест / проверка |
| --- | --- | --- | --- | --- |
| 1 | Undo перезагружал всю страницу | FIXED | `invalidateTiles`, `history_rect` | `tileInvalidation.test.ts` (4), `history.test.ts`, GUI undo после мазка |
| 2 | Undo сбрасывал выделение/слои/инструмент | FIXED | `applyDocInfo(..., "partial")` | GUI: undo мазка при выделенной фигуре — выделение остаётся |
| 3 | Crop: координаты и экспорт (белая полоса) | FIXED | `crop_page` left-align, `page.width` | Rust `crop_page_then_export_has_no_white_margin`, `export_pages_respects_cropped_page_width`; GUI crop A → 1945 |
| 4 | «Ножницы» не резали | FIXED | `splitDragRef`+`split_page_line` | Rust `split_line_*`, `split_page_line_cuts_inside_page`; GUI |
| 5 | Escape не снимал выделение фигур | FIXED | keydown Escape в `App` | GUI (эта сессия): выделен rect → Escape → Properties «ДОКУМЕНТ» |
| 6 | Стрелки не листали страницу | FIXED | navKeys в keydown | GUI: PageDown/End прокручивают |
| 7 | Ctrl+Y | FIXED | `shortcutFor` edit.redo | `shortcuts.test.ts`; GUI Ctrl+Y (redo 1/5→2/5) |
| 8 | Скроллбар страницы | FIXED | `PageScrollbar` | GUI drag прокручивает |
| 9 | Настройки инструментов спрятаны | FIXED | `ToolOptionsBar` | GUI виден над холстом |
| 10 | Правая панель сама переключалась | FIXED / NOT REPRODUCED | нет автопереключений в `setRightTab` | GUI (эта сессия): История осталась после клика по фигуре |
| 11 | WebP под .jpg | FIXED | `with_guessed_format` | Rust `webp_with_jpg_extension_is_decoded_and_warned`, `sniff_format_detects_webp_container`, `webp_page_crops_and_exports` |
| 12 | Копирование/вставка (системный буфер) | FIXED | clipboard JSON-маркер `zps-items` | GUI (эта сессия): Ctrl+C → буфер `{"kind":"zps-items",…}`; `pasteTextBlock` |
| 13 | Текстовый редактор сбрасывал историю | FIXED | `shouldCoalesce` (окно 800 мс) | `coalesce.test.ts` (5), `history.test.ts` |
| 14 | Панель переводчика | FIXED (офлайн) | `TranslatorPanel`+`offline_mt` | `mt.test.ts`, GUI офлайн-перевод |
| 15 | Градиент | FIXED | `ShapeGradient` | `gradient.test.ts` |
| 16 | Схлопывание истории теряло правку | FIXED | `shouldCoalesce` только в vector | `coalesce.test.ts` |
| 17 | Мазок сбрасывал кэш тайлов | FIXED | локальные правки не меняют `rev` | `history.test.ts`; GUI undo 100px |
| 18 | Тайлы пустели после инвалидации | FIXED | `tileTick` в зависимостях | `tileInvalidation.test.ts`; GUI холст после undo |
| 19 | Неоднозначная подпись Crop | FIXED | «Оставить выделенное (обрезать страницу)» | GUI меню/ПКМ |
| 20 | Страничные операции двойное копирование | FIXED | `build_strip`+`StripSpan`/`PageBlock` | Rust perf-тесты; `split_page`/`transform`/`merge` |
| 21 | Длинный текст переводчика не резался | FIXED | `chunk_text`+`translate_with` | Rust `short_text_is_one_chunk`, `long_text_is_split_on_paragraphs_without_loss` |
| 22 | Отсутствовала отмена перевода | FIXED | `requestRef` поколения + кнопка | `TranslatorPanel` cancel |
| 23 | Переводчик без сетевых тестов | FIXED | `serve_once` на tiny_http | Rust `mt::tests` (HTTP-уровень) |

Все 23 замечания имеют код и покрытие (тест и/или GUI). Пункт 10 — код
автопереключений отсутствует, GUI подтвердил отсутствие регрессии; статус FIXED
(по факту «не воспроизводится»).

## 2. Новые замечания v1.3.1 (эта линия работы)

| ID | Замечание | Статус | Тест |
| --- | --- | --- | --- |
| 1.3.1-01 | Инструмент сбрасывался после фигуры | FIXED | GUI 3 фигуры подряд |
| 1.3.1-02 | Ctrl+Z не работал (RU-раскладка) | FIXED | `shortcuts.test.ts` + GUI RU Ctrl+Z |
| 1.3.1-03 | Хоткеи на русской раскладке | FIXED | `shortcuts.test.ts` (U/Г, O/Щ…) |
| 1.3.1-04 | Шрифт по умолчанию 40 | FIXED | `textPresets.test.ts` + GUI чистый профиль 40pt |
| 1.3.1-05 | ПКМ по инструменту — параметры | FIXED | GUI (Обрезка/Разрезание/OCR) |
| 1.3.1-06 | Crop: два режима | FIXED | Rust `delete_page_region_*`; GUI A→1945, B→2007, Undo maxdiff 0 |
| 1.3.1-07 | OCR как инструмент области | FIXED | Rust `ocr_region_real_reads_multilingual_text`; GUI китайский |
| 1.3.1-08 | Офлайн-переводчик без ключа | FIXED | Rust `offline_mt_real_*`; GUI без сети «你好世界»→«Привет.» |
| 1.3.1-09 | Правая панель не переключается | FIXED/NOT REPRODUCED | GUI История осталась |
| 1.3.1-10 | Повторная проверка старых 23 | FIXED (см. §1) | таблица §1 |
| 1.3.1-11 | Офлайн предлагал «авто» без модели | FIXED | `mt.test.ts` |
| 1.3.1-12 | OCR-текст терялся при смене вкладки | FIXED | `OcrToolPanel.test.tsx` (3) + GUI «…EDIT1» |
| 1.3.1-13 | Установка модели уничтожала рабочую | FIXED | Rust `corrupt_archive_does_not_destroy_an_existing_model`, `valid_archive_installs_and_replaces_cleanly` |
| 1.3.1-14 | Устаревшее OCR/Crop-выделение при смене страницы | FIXED | `pageCrop.test.ts` (3 новых) + эффект в `App`; собрано в deb |

## 3. Тесты

| Набор | Результат |
| --- | --- |
| Frontend (`vitest run`) | **276 PASS** (38 файлов) |
| TypeScript (`tsc --noEmit`) | PASS |
| Rust (`cargo test --lib --locked --release`) | **158 PASS**, 11 ignored |
| `cargo fmt --check` | чисто |
| Release build (deb) | 5.94 МБ, собран и запущен |
| GUI smoke (Xvfb) | tool persistence, Ctrl+Z/Y RU, Crop A+Undo (pixel 0), OCR, офлайн без сети, Before/After, Split View, clipboard, Escape — PASS |

Ignored Rust-тесты запускались отдельно с реальными фикстурами/моделями
(`ocr_region_real_*`, `offline_mt_real_*`) — PASS.

## 4. Release Candidate (Linux)

- DEB: `Zato Pereveli Studio_1.3.0_amd64.deb`, 5.94 МБ, установлен, запущен.
- Зависимости: WebKit2GTK 4.1, GTK3, Tesseract (для OCR), CTranslate2 (встроен).
- Ограничения: см. §5.

## 5. Остаточные риски и непроверенное

- **Windows GUI — BLOCKED**: нет KVM/VM; CI собирает установщик и гоняет
  Rust-тесты, но это не GUI-приёмка. Чек-лист — `docs/WINDOWS_TEST_PLAN.md`.
- **AI LLM-провайдеры** (OpenAI/OpenRouter/Ollama/Anthropic/Gemini): реальные
  ключи недоступны — интеграционные вызовы **NOT TESTED**; архитектура, конфиг,
  обработка ошибок/timeout/retry — в коде и unit-тестах (`ai_settings_roundtrip`,
  `mt` HTTP-тесты). Секреты не выводятся.
- **OCR качество**: вертикальный CJK и стилизованный текст — частично
  (ограничение Tesseract, документировано).
- **Pivot-перевод**: качество через английский ниже прямых пар (документировано).
- **Навигация по страницам кликом по холсту** в headless ограничена; смена
  активной страницы в GUI проверялась косвенно (unit-тест правила + сборка).

## Вердикт

**READY FOR LINUX RELEASE (release candidate), с ограничениями.**
Все 23 старых замечания и 14 пунктов v1.3.1 закрыты (FIXED) с кодом и
тестами/проверками; P0 нет; новые дефекты исправлены. Windows GUI и реальные
LLM-ключи не проверены — это единственные существенные остаточные риски.
Публикация (push/тег/Release) не выполнялась и требует отдельного разрешения.
