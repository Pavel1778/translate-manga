# AGENTS.md — рабочая память проекта

## Что это

Manga Translation Studio («Зато Перевели Studio») — Tauri v2 + React 19 + TypeScript + Konva
десктоп-редактор соло-перевода манги/манхвы. Бэкенд — Rust, OCR — локальный Tesseract CLI,
перевод — AI-провайдеры (Ollama/OpenAI-совместимые/Anthropic/Gemini).

## Ветки и правила

- 1.2.0 собрана на каркасе `feat/pro-editor-v2-ui` в ветке
  `feat/pro-editor-1.2.0`; тег `v1.1.0` сохраняется как история.
- 1.2.1 — исправления аудита и слияние двух линий работы (ChapterPanel, PSD,
  история, вертикальный текст, слои, Split View + постраничная обрезка и
  ускорение страничных операций). Теги `v1.2.0` и старше не переписываются.
- В репозитории осталась одна ветка `main`; `translate-all` удалена
  2026-12-30 вместе с историческим корпусом (см. раздел про переписывание
  истории). Локальные страховочные refs: `refs/backup/main-1.2.0`,
  `refs/backup/crop-perf-1.2.1`, `refs/backup/fix-pro-editor-1.2.1`,
  `refs/backup/arena-design`.
- GitHub отклоняет файлы больше 100 МБ. AppImage не коммитить: он собирается
  локально (`npx tauri build --bundles appimage`) и заливается release asset.
- Force push и переписывание опубликованной истории — только по явному запросу
  владельца и после создания backup-бандла. `git reset --hard` не использовать.
- Локальные коммиты разрешены. Перед push проверяйте diff, тесты и secret scan.

## Команды

```bash
# frontend
npm ci
npm test                 # vitest, 424 теста (58 файлов)
npm run build            # tsc --noEmit && vite build
npx tsc --noEmit

# rust (toolchain ставится в ~/.cargo, PATH)
export PATH="/workspace/.toolchain/cargo/bin:$PATH"
export RUSTUP_HOME=/workspace/.toolchain/rustup
export CARGO_HOME=/workspace/.toolchain/cargo
cd src-tauri
CARGO_TARGET_DIR=/tmp/target cargo fmt --check
CARGO_TARGET_DIR=/tmp/target cargo check --locked
CARGO_TARGET_DIR=/tmp/target cargo test --locked   # 262 passed, 32 ignored

# системные зависимости Tauri (нужны в чистой песочнице)
sudo apt-get install -y pkg-config libglib2.0-dev libgtk-3-dev \
  libwebkit2gtk-4.1-dev libayatana-appindicator3-dev librsvg2-dev libssl-dev
```

`tauri::generate_context!()` требует существующий `dist/`. Если его нет,
выполните `npm run build` (или создайте `dist/index.html` заглушкой) перед
`cargo check` в чистой песочнице.

Целевой каталог cargo держите вне `/workspace` (там мало места): `CARGO_TARGET_DIR=/tmp/target`.

## Песочница OpenHands: локальные сервисы

- `.openhands/setup.sh` OpenHands выполняет при старте каждой беседы с репозиторием.
  Скрипт идемпотентно ставит и запускает Redis для `redis-mcp-server`
  (`redis://localhost:6379`) и создаёт `/mnt/data`.
- Redis: bind `127.0.0.1` (IPv6 в песочнице нет, `::1` даёт errno 99), AOF
  `everysec`, каталог `$HOME/.local/share/zps-redis` (`ZPS_REDIS_DIR` переопределяет).
  Переживает перезапуск процесса Redis, но **не** пересоздание песочницы; для
  настоящей персистентности нужен внешний Redis и правка `--url` в MCP.
- `/mnt/data` — третий корень filesystem MCP, но в песочнице он не смонтирован.
  Скрипт его создаёт; свежий сервер (2.4.2) включает все три корня, а уже
  запущенный корни не перечитывает — до перезапуска MCP доступны только
  `/workspace` и `/tmp`.
- Проверка: `scripts/dev-env/mcp-healthcheck.sh` (только чтение; Firecrawl
  проверяется анонимным keyless-запросом, кредиты не тратятся).
- Browser MCP требует расширение Chrome и в headless-песочнице не подключается;
  для браузера использовать Playwright (`/usr/bin/chromium`).
- VNC отключён платформой (`OH_ENABLE_VNC=0`), Xvfb/x11vnc в образе нет.
- Firecrawl: анонимный `POST https://api.firecrawl.dev/v2/scrape` работает без
  ключа; баланс смотреть через `firecrawl_credit_usage` (чтение бесплатно).
- Memory MCP 2.2.3 пишет `memory.jsonl` в каталог npx-кэша, поэтому данные
  теряются при пересоздании песочницы. `MEMORY_FILE_PATH` поддерживается
  (абсолютный путь или `~/…`); предлагаемое место —
  `/workspace/.openhands-memory/memory.jsonl` (каталог создаёт `setup.sh`,
  вне репозитория). Сохранность при пересоздании песочницы не подтверждена.
- Не печатать API-ключи и токены в отчётах и логах; при утечке — ротация.

## Архитектура в двух словах

- Импорт склеивает страницы в одну вертикальную ленту (`Document.original`), страницы
  описаны `page_infos` (смещение `y`). Координаты холста и объектов — глобальные по ленте.
- `Document.clean` — слой клина. Undo/redo: растр в Rust (`state::HistoryEntry`), вектор —
  снимки `items` в `App.tsx`. Полные страничные операции хранятся в истории как PNG-снимки
  с бюджетом памяти (`MAX_HISTORY_BYTES`).
- Страничные операции — `src-tauri/src/pages.rs`: crop page (редактор), crop region
  (вся лента, только по подтверждению), split (axis/line), merge, rotate/flip, resize,
  trim, delete, move. Все применяются и к `clean`, и к `original`, пересчитывают
  `page_infos` и сохраняют их в `meta.page_infos`. Оба слоя собираются параллельно
  (`with_doc`), снимки истории — `CompressionType::Fast` + `FilterType::Sub` и общий
  `Arc`-буфер при идентичных слоях.
- Прямоугольник обрезки живёт в двух местах: `cropRect` (инструмент `crop`) и
  `selection` (инструмент `rect`). Обе команды обрезки читают `activeCropRect()`
  (`cropRect ?? selection`), поэтому не проверяйте только одно из полей.
- Контекстное меню позиционируется по экранным координатам (`screenX/screenY`), а
  `x/y` в том же payload остаются координатами холста для вставки текста.
- Позиция курсора и FPS — `lib/readouts.ts` (`useSyncExternalStore`), не состояние
  `App`: иначе каждое движение мыши перерисовывает Konva.
- UI v2: `components/editor/*` — MenuBar, LayersPanel, PropertiesPanel, HistoryPanel,
  PagesPanel, PageOpsPanel, StatusBar, TextFormatBar, TextOverlay, ContextMenu,
  PanelResizer. `App.tsx` остаётся оркестратором состояния.
- Режимы взаимодействия: `InteractionMode` (`idle`, `text-edit`, `crop`, `split`, `marquee`,
  `drawing`, `panning`). Ввод текста — DOM-textarea поверх Konva (`TextOverlay`), клавиши
  не доходят до глобальных горячих клавиш; commit — Ctrl+Enter/«Готово»/клик вне блока,
  отмена — Escape.
- Слои: `meta.layers` (`{id,name,visible,locked,opacity}`) + `item.layerId`; старые
  проекты мигрируют в слои «Текст»/«Фигуры» (`lib/layers.ts`).
- Горячие клавиши централизованы в `lib/shortcuts.ts`; текстовые поля определяются через
  `isTypingTarget` и не получают команды редактора.
- Геометрия выделений/кропа — `lib/geometry.ts`; автоподгонка текста — `lib/textMetrics.ts`.
- Стиль новых фигур — `lib/shapeDefaults.ts` (`DEFAULT_SHAPE_STYLE`), обводка белая.
  Сохранённые фигуры хранят собственный `stroke` и не перезаписываются. После
  создания фигура сразу выделяется (`onShapeCreated` в `CanvasStage`), поэтому
  белая фигура на белой странице видна по рамке трансформера.
- Лимиты декодирования изображений — `util::decode_limits()` (600 МП). Без них
  `image` рубит любой снимок больше 512 МБ и отмена на длинных главах падает.
- `items` (текст/фигуры) бэкенд хранит как непрозрачный JSON. Дополнительные поля
  (`name`, `visible`, `locked`, `groupId`) не требуют изменений Rust.
- Всё «редакторское» состояние проекта лежит в `meta` (`groups`, `ocr_regions`,
  `translations`, `glossary`, `versions`) и сохраняется как есть.
- OCR-регионы хранятся в **глобальных** координатах ленты: `lib.rs` прибавляет `page.y`
  к `region.y` после распознавания страницы.
- Split View — два независимых `ViewportPane` с отдельными viewport; синхронизация
  зума/пана опциональна и сохраняется в `localStorage` (`zps-split-sync`).
- Тема: CSS-переменные в `src/index.css`, Tailwind-токены в `tailwind.config.js`,
  `data-theme` на `<html>`, ключ `zps-theme`.
- Recovery: `session.json` + `autosave.zpproj` в каталоге данных
  (`ZPS_DATA_DIR` переопределяет каталог для тестов).
- Панель «Глава» (`components/editor/ChapterPanel.tsx`): поиск/замена по
  тексту и переводам, готовность по страницам, массовые стили, глоссарий,
  вставка всех переводов. Чистая логика — `lib/chapterText.ts`.
- Пресеты текста — `lib/textPresets.ts`; встроенные + пользовательские,
  хранятся в `AppSettings.textPresets` (localStorage, версия настроек 3).
- История хранит снимки переводов и OCR (`beforeTranslations`/`afterTranslations`,
  `beforeOcr`/`afterOcr`). Тип `raster-vector` объединяет растровую операцию с
  изменением вектора/OCR, поэтому страничные операции и вертикальная обрезка
  отменяются одним Ctrl+Z.
- `lib/contentShift.ts` пересчитывает `y/h` объектов и OCR-регионов после
  обрезки сверху/снизу и удаления полосы; попавшие в срез данные удаляются.
- Версии проекта: создание/удаление в `HistoryPanel`, просмотр в Split View.
- Split View редактирует только текущий документ; оригинал и сохранённые
  версии доступны только для просмотра.
- Вертикальная автоподгонка (`lib/textMetrics.ts` + `render.rs`) считает
  колонки, а не горизонтальные строки; формулы должны совпадать.
- Горизонтальные переносы — `render::wrap_with_measure`: точки разрыва как в
  Konva `wrap="word"` (пробел, дефис, границы CJK) с кинсоку
  (`is_no_line_start`/`is_no_line_end`), длинные слова и CJK режутся посимвольно.
  Менять правила нужно вместе с Konva, иначе экспорт и редактор разойдутся.
- Оценка строк для авто-подгонки (`render::estimate_line_count` и
  `textMetrics.ts::estimateLineCount`) считает те же жадные переносы при равной
  ширине глифа; обе реализации меняются вместе и покрыты одинаковыми векторами.
- PSD-импорт не реализован: `stitcher.rs` явно предупреждает о `.psd` и
  пропускает их. Не заявлять импорт PSD как готовый.
- Сравнение «до/после» — локальное состояние `CanvasStage`: оригинальные тайлы
  запрашиваются даже при скрытом слое и обрезаются по перетаскиваемой границе.
- PSD-экспорт — `src-tauri/src/psd.rs` + `export_psd_pages`/`export_psd_single`.
  Слои растровые (фон + объект), текст не редактируемый в Photoshop.
- WebP-экспорт — только lossless (`EncodeFormat::Webp`), roundtrip побайтовый.
  Lossy не подключён: потребует libwebp и решения по бандлу.
- PDF-экспорт — `src-tauri/src/pdf.rs`: одна PDF-страница на страницу манги,
  страница один раз кодируется в JPEG (`quality`) и встраивается как
  `/DCTDecode`; PDF из PNG не lossless, метаданных/шифрования/текста нет.
  `MediaBox` ≤ 14400 units: выше — режется, шире — масштабируется; проверка —
  `real_pdf_opens_in_poppler` (`ZPS_PDF_CHECK=1`).
- Парсер глав — `src-tauri/src/parser` (Rust-порт Python/Playwright): `spec`,
  `sites`, `collect`, `cache`, `download` (resume/ретраи/лимиты/Referer/куки),
  `postprocess`, `browser` (chromiumoxide, профиль). CLI `tmanga parse` и GUI
  «Файл → Скачать главу…» (`parser_download`/`parser_cancel`, `parser-progress`);
  Chromium не бандлится, `docs/PARSER.md`.
- Crash-лог — `src-tauri/src/crash.rs`: panic-hook пишет `<data>/logs/crash-*.log`
  (версия, ОС, поток, файл:строка, backtrace, 50 последних действий), хранит 10
  отчётов. `panic = "abort"` ⇒ `catch_unwind` невозможен; политика — без паник в
  пользовательских путях (`docs/STABILITY.md`). Soak: `ZPS_SOAK=1`, RSS 74→82 МБ.
- Диапазон экспорта: `page_start`/`page_end` (camelCase в JS), UI «Диапазон
  страниц»; имена файлов сохраняют исходные номера страниц.
- `lib/layers.ts::itemsForExport` — единая точка фильтрации скрытых слоёв,
  глобальных text/shapes и умножения opacity для всех форматов экспорта.
- `lib/projectMeta.ts::buildProjectMeta` всегда сохраняет `page_infos`;
  не убирать — иначе глава, сохранённая как проект, открывается одной страницей.
- `lib/textMetrics.ts::effectiveFontSize` и Rust `effective_font_size` должны
  меняться вместе: bold-коэффициент, padding, вертикальное выравнивание.
- Аудит и известные ограничения: `docs/AUDIT_PRO_EDITOR_2026-12-07.md`.

## Замеры производительности

```bash
ZPS_BENCH_CHAPTER=/tmp/mts-data/Глава_69 \
  CARGO_TARGET_DIR=/tmp/target cargo run --release --locked --example page_ops_bench
```

Пример выводит тайминги открытия главы, `crop_page`, `crop_region`, rotate/trim/split,
снимков истории, undo, тайлов, миниатюр, экспорта PNG/JPEG-срезов/mobile/PSD,
merge и save/load проекта. Актуальные цифры — в
`docs/RUST_PERFORMANCE_REVIEW.md`; исторические — в
`docs/PERFORMANCE_AND_CROP_REWORK.md`.

## Реальные проверки (ignored-тесты)

```bash
# OCR всей главы (82 стр.)
ZPS_OCR_CHAPTER=/tmp/mts-data/ch69/Глава_69 ZPS_OCR_LANG=chi_sim+eng \
  CARGO_TARGET_DIR=/tmp/target cargo test --locked -- --ignored --nocapture real_chapter_ocr

# Экспорт 82 страниц во все форматы
ZPS_EXPORT_CHAPTER=/tmp/mts-data/ch69/Глава_69 \
  CARGO_TARGET_DIR=/tmp/target cargo test --locked -- --ignored --nocapture real_chapter_export_all_formats

# Сохранение/открытие проекта 800×41240
ZPS_SAVE_CHAPTER=/tmp/mts-data/ch69/Глава_69 \
  CARGO_TARGET_DIR=/tmp/target cargo test --locked -- --ignored --nocapture real_project_save_and_open

# Реальный LLM (ключ в /tmp/groq_key или GROQ_API_KEY)
CARGO_TARGET_DIR=/tmp/target cargo test --locked -- --ignored --nocapture real_ai_translation_batches

# Параллельный OCR главы против последовательного (нужен tesseract + eng)
ZPS_OCR_FIXTURES=1 \
  CARGO_TARGET_DIR=/tmp/target cargo test --locked -- --ignored --nocapture real_chapter_ocr_parallel_matches_sequential

# Переносы CJK внутри блока (нужен fonts-noto-cjk)
ZPS_CJK_FONT=1 ZPS_CJK_FONT_OUT=/tmp/cjk-wrap.png \
  CARGO_TARGET_DIR=/tmp/target cargo test --locked -- --ignored --nocapture real_cjk_text_wraps_inside_the_box

# Авто-подгонка длинного кириллического абзаца не выходит за блок
ZPS_TEXT_FIT=1 \
  CARGO_TARGET_DIR=/tmp/target cargo test --locked -- --ignored --nocapture real_autofit_keeps_latin_text_inside_the_box

# PDF открывается в poppler (pdfinfo/pdfimages/pdftoppm), DCTDecode, лимит 14400
ZPS_PDF_CHECK=1 \
  CARGO_TARGET_DIR=/tmp/target cargo test --locked -- --ignored --nocapture real_pdf_opens_in_poppler

# Soak: 10 циклов edit→crop→export→save/load, RSS не растёт линейно
ZPS_SOAK=1 \
  CARGO_TARGET_DIR=/tmp/target cargo test --locked -- --ignored --nocapture real_soak_edit_export_cycles

# Парсер: локальный Chromium + локальный HTTP-сервер
ZPS_PARSER_BROWSER=1 \
  CARGO_TARGET_DIR=/tmp/target cargo test --locked -- --nocapture parser::browser
```

## GUI-проверки (Xvfb)

```bash
Xvfb :98 -screen 0 1600x1000x24 &
export PATH="/workspace/.toolchain/cargo/bin:$PATH"  # toolchain переживает сброс песочницы
(cd src-tauri && CARGO_TARGET_DIR=/tmp/target cargo build --locked)
DISPLAY=:98 ZPS_DATA_DIR=/tmp/mts-gui \
  /tmp/target/debug/zato-pereveli-studio /tmp/mts-data/small &
DISPLAY=:98 import -window root /tmp/shot.png
```

Tesseract для OCR: `sudo apt-get install -y tesseract-ocr tesseract-ocr-chi-sim
tesseract-ocr-jpn tesseract-ocr-kor` (в контейнере проверено, 5.5.0).

## Известные ограничения

- Advanced AI image editing отсутствует — не изобретать фиктивный endpoint.
- OCR не идеален: сложные пузыри, текстурный фон, мелкий шрифт.
- Crop теперь постраничный: рамка ограничивается страницей под выделением.
  **Все** страничные операции пересчитывают векторный слой: обрезка страницы,
  удаление области/страницы, split (в т.ч. по линии), merge, move,
  rotate/flip/trim, resize_document, remove_band
  (`lib/contentShift.ts`: `remapContentAfterPageCrop`, `...PageBandDelete`,
  `...PageDelete`, `...PageMove`, `...Split`, `...SplitLine`, `...Merge`,
  `...Transform`, `...Resize`, `...BandDelete`). Блоки, фигуры, OCR-регионы и
  переводы остаются на своих пикселях; история — одна запись `raster-vector`.
  Ограничения: `trim`/`split_page_line` берут границы из thumbnail (≤512 px),
  flip не зеркалит текст, resize при смене пропорций масштабирует кегль по
  меньшей оси.
- PSD-импорт не поддерживается, только экспорт. PSD-текст растровый, не
  редактируется в Photoshop.
- Rich-text по отдельным словам не реализован: форматирование применяется к блоку,
  выделение/копирование внутри блока — нативное (textarea).
- Настройка горячих клавиш пользователем не реализована (есть справочник и централизованная
  карта); произвольный поворот изображения (не 90/180/270) не реализован.
- GUI-меню «Файл → Запустить pipeline…» собрано и покрыто `tsc`/`build`, но
  клик в headless GUI не прогонялся: команды проверены CLI-тестами, не кликом.
- Windows-установщик 1.2.1 собирается в контейнере:
  `npx tauri build --runner cargo-xwin --target x86_64-pc-windows-msvc --bundles nsis`
  (нужны `cargo-xwin`, `clang`, `lld`, `makensis`). Runtime на реальной Windows
  NOT TESTED. Подпись не настроена.
- FUSE-запуск AppImage в контейнере недоступен (нет `/dev/fuse`), поэтому
  `tauri build --bundles appimage` падает на linuxdeploy. Обход —
  `scripts/package_appimage_container.sh` (распаковывает linuxdeploy/appimagetool
  и запускает их напрямую с `APPIMAGE_EXTRACT_AND_RUN=1`). Готовый AppImage
  ~106 МБ: в git не кладётся (лимит 100 МБ), заливается как release asset.

## История 1.3–1.4 (архив)

Подробные записи по v1.3.2 … v1.4.9, Multi-Window, Stage 2–4 и полному аудиту
убраны из рабочей памяти, чтобы не дублировать `CHANGELOG.md` и отчёты в
`docs/` (`MULTI_WINDOW_UX.md`, `MULTI_WINDOW_STABILIZATION_REPORT.md`,
`STAGE3_IMPLEMENTATION_REPORT.md`, `FULL_APPLICATION_AUDIT_REPORT.md`,
`MASTER_ISSUE_REGISTRY.md`). Там же история решений и известных ограничений.

## Branch consolidation (2026-12-17, `main` fd8c4c2 / v1.5.0)

- Все ветки, кроме `main`, удалены на GitHub и локально. Перед удалением
  проверено: `feature/v1.4.1-integration`, `feature/v1.4.2-functional-quality`,
  `feature/v1.4.9-multi-window-ux` полностью содержатся в `main`.
- `agent-2/v1.4.1-functional` и `feature/v1.4.1-functional-completion` —
  работа эпохи 1.4.1; её поведение уже реализовано в `main` иначе
  (`lib/dirty.ts`, `setRightTab("ocr")`, фикстуры vertical CJK, real
  Gemini/OpenRouter тесты). Merge не выполнялся, чтобы не откатить
  `package.json`/`AGENTS.md`/`CHANGELOG.md` к 1.4.1.
- Типы этих двух веток сохранены тегами `archive/agent-2-v1.4.1-functional`
  и `archive/v1.4.1-functional-completion`; полный bundle —
  `/workspace/backups/translate-manga-pre-branch-cleanup-20261217.bundle`.
- Версия не повышалась: `main` = `v1.5.0` (`fd8c4c2`), релиз v1.5.0 уже
  опубликован; новых изменений кода нет.

## Crop: удаление всей страницы (2026-12-17, `main` после v1.5.0)

- Дефект CROP-FULLPAGE-01: выделение всей страницы + «Удалить выделенное»
  давало ошибку «Нельзя удалить всю страницу целиком». Инструмент обрезки
  выглядел нерабочим.
- `pages::delete_page_region` при `h >= page_height` теперь делегирует в
  `delete_page`; frontend (`applyDeleteSelection`) при `coversWholePage`
  вызывает `api.deletePage`. Документ из одной страницы удалить нельзя —
  показывается понятное сообщение.
- `lib/pageCrop.ts::cropTargetForRect` считает пересечение рамки со страницей
  (а не сырые `w/h`) и возвращает `null`, если рамка не пересекает страницы.
  Раньше промах давал кроп 1×1 на активной странице.
- Тесты: Rust `delete_page_region_on_a_whole_page_deletes_that_page`,
  `delete_page_region_whole_page_at_the_end_keeps_the_first_page`,
  `delete_page_region_rejects_deleting_the_only_page`; frontend
  `pageCrop.test.ts` (+`coversWholePage`).
- GUI (Xvfb): полное выделение → «Удалить выделенное» → страниц 3→2,
  Ctrl+Z → 3; частичная рамка → «Оставить выделенное» 400×600→250×300;
  полоса 340×150 → страница 600→450, число страниц не меняется.
  Скриншоты — `docs/acceptance-v1.5.1/`.
- Подробности: `docs/CROP_FULL_PAGE_FIX.md`; реестр — CROP-FULLPAGE-01.

## Rust performance pass (2026-12-17)

- Аудит 21 модуля (~15 900 строк). Горячие пути: `with_doc` клонирует
  идентичные слои, `pages.rs` пишет без предварительной заливки, `split_page`
  режет из ленты, `blit`/`rgba_region`, PNG `Fast + Up`, параллельные
  `export_pages` и снимки истории, `decode_limits()` 600 МП.
- 20 стр. 800×24000: `crop_page` 435→247 мс, undo 346→216 мс, PNG 949→120 мс,
  тайлы 6,7→1,2 мс; 82 стр. (78 MP): 1,06 с, peak RSS 1,64 ГБ.
- Детали — `docs/RUST_PERFORMANCE_REVIEW.md`.

## Rust performance pass 2 (2026-12-18)

- Параллельные срезы/mobile/PSD-экспорт, CBZ `Stored`, raw-буферы в
  инструментах и `render.rs`, span-merge, `Cow` в PSD, параллельный
  `load_project`, общий `fontdb` через `OnceLock`.
- 20 стр.: JPEG-срезы 5 354→2 106 мс, mobile 5 522→2 329 мс, миниатюры
  23,1→20,4 мс; PSD 151 мс, merge 28,9 мс, save/load 633/239 мс.
- Детали — тот же документ.

## Rust verification & similar projects (2026-12-18)

- Тесты поворота нашли два дефекта в `render::rotate_rgba` (`ceil` от
  `cos(90°)`, потеря края) — исправлено; `FontCache` делит `fontdb` через
  `OnceLock`, `load_project` сохраняет приоритет ошибки `clean.png`, CBZ
  `Stored` проверен `zipfile`/`unzip`/`7z`.
- Сравнение с BallonsTranslator, manga-image-translator, ImageTrans, Manga
  Translator и Koharu 0.125.0 — `docs/SIMILAR_PROJECTS_AND_GAPS.md`,
  `docs/KOHARU_0_125_0_REVIEW.md`.

## v1.5.1 (released 2026-12-18)
- Коммит `c27ff47`, тег `v1.5.1`; Linux-only (DEB 6 463 834 Б, AppImage
  87 505 400 Б, SHA256SUMS, RELEASE_NOTES, KNOWN_LIMITATIONS).
- Исправления: CROP-FULLPAGE-01, два бага `rotate_rgba`, crop-маппинг;
  проверка: Rust 262 + 32 ignored, frontend 422, clippy 0, fmt PASS.

## v1.5.2 (released 2026-12-20)

- Коммит `edf03c6`, тег `v1.5.2`; Linux-only: DEB 12 639 252 Б, AppImage
  90 229 240 Б, SHA256SUMS (проверены), RELEASE_NOTES, KNOWN_LIMITATIONS.
- Pipeline + tmanga, Magic Wand, параллельный OCR, `range`, CJK-переносы,
  WebP lossless, PDF, парсер twmanga (CLI+GUI), crash-лог, P0-лимит проекта.
- Проверка: Rust 326 + 37 ignored, frontend 449, clippy 0, fmt PASS, CI 4/4;
  ограничения: селекторы twmanga не сверены с живым DOM, GUI-клик парсера и
  pipeline в headless не прогонялся, проект >250 МП не сохраняется.

## Memory baseline (2026-12-20)

- 78,7 MP: open 261 мс, crop 136, undo 530, save/load 268/355, PNG 180,
  JPEG-срезы 4,3 с, mobile 7,1 с, peak RSS 1 187 МБ; цель < 800 МБ.
- `save_project` падал на ленте >65 535 px (JPEG-лимит): теперь
  `original.png`, load читает оба формата; детали — `docs/MEMORY.md`.
- 1.5.4: undo raw+zstd 530→178 мс, in-place буфер, лимит 250→600 МП; mimalloc
  отклонён (peak хуже); цель < 800 МБ на реальном пути (538 МБ) достигнута.

## Pipeline + Magic Wand (2026-12-19)

- `src/pipeline` + `tmanga` CLI: TOML job, DAG-валидация, стадии
  `stitch/detect/ocr/translate/mask/inpaint/typeset/export`; GUI «Файл →
  Запустить pipeline…» вызывает тот же `Pipeline::run` (`docs/PIPELINE.md`).
- `cleaner::magic_wand` + `Mask` (tolerance, contiguous/global); antialias — K-01b.
- Тесты: pipeline (парсинг/DAG/golden/dry-run/CLI-коды), Magic Wand (5),
  Rust 327 + 37 ignored; clippy 0; fmt PASS. Frontend 449. Magic Wand 800×24000:
  30,9 мс (global) / 171,7 мс (contiguous, scanline).
- `range = [start, end]` (top-level, 1-based) сужает естественно
  отсортированный список (`page2` < `page10`, при равных именах — по пути);
  неверные границы — ошибка конфига, нумерация выхода с `001`.
- OCR параллельный при `parallel = true` (pipeline) и в GUI-главе
  (`run_chapter_ocr`, окна `min(threads, 8)`, отмена на странице/окне).
  Tesseract с `OMP_THREAD_LIMIT=1`: 4 процесса 11,3 с → 0,20 с; реальная
  проверка 24 фикстур: 32,5 с → 12,4 с на 4 vCPU, регионы совпадают.

## Перевод: шрифт и манифест главы (2026-12-22)

- Квадраты вместо кириллицы были не «настройкой шрифта», а отсутствием глифов:
  в Comic Neue (Google Fonts) нет ни одной русской буквы. В `render.rs`
  встроен **Balsamiq Sans** (SIL OFL, `src-tauri/assets/fonts/`), а
  `FontCache::get_for_text` выбирает шрифт по реальному покрытию символов
  (Balsamiq → DejaVu Sans). `render::fit_font_size` считает по метрикам.
- `cleaner::erase_text_region` удаляет только штрихи в светлом пузыре
  (локальная заливка), тёмные/шумные боксы не трогает — иначе были пятна на
  стр. 20/36/43.
- Глава 70 обработана по `proba/report/manifest.json` (23 проверенных облачка,
  `CH69_MANIFEST`): 23 перевода, 23 очистки, 0 CJK, 0 обрывов, кегль 36,5–48.
  `proba/final` (85 PNG + PDF 85 стр. + длинный PNG) пересобран; 59 неизменённых
  страниц побайтно совпадают с оригиналами.
- Проверка: Rust 349 + 38 ignored, `cargo fmt --check` PASS. Ограничение —
  Tesseract на стилизованном/разрезанном CJK; манифест это фиксирует.

## Universal engine: аудит 1eae26d и правки (2026-12-22)

- Ветка `integration/universal-engine` (база `integration/translation-quality`
  / `6d4d0c0`). Модули `chapter.rs`, `smart_crop.rs`, `textfit.rs`,
  `visualqa.rs` + стадии в `examples/chapter69_pipeline.rs`.
- Внешний аудит 1eae26d указал четыре блокера; они закрыты:
  - `cleaning_damage` → `DamageReport` (changed/outside/outsideOfChanged/
    pageAreaFraction). Пайплайн флагует по `erased_ink` — тёмные пиксели,
    ставшие светлыми **вне** боксов текста (+4 px чистильщика и перекрытие
    шва страницы). Метрика площади не видит стр. 62 по определению.
  - `contour_preservation` по полигону magic-wand в пайплайне не используется:
    внутренность маски бывает меньше пузыря, и оригинальные буквы выглядят
    «потерянным контуром» (стр. 12: 44/44 ложных). Оставлена как API с тестами.
  - Один layout: `textfit::fit_text_with` + `render::layout_text`; item несёт
    `lines`, рендер их не переносит. После отрисовки `glyph_ink_inside`
    проверяет реальные пиксели глифов (глава 70: 23/23, 0 вне полигона).
    `text_layout.json` — артефакт layout'а.
  - `rect_inside_polygon` точный (Liang–Barsky: ребро не входит в открытую
    внутренность), `inscribed_rect` проверяет каждого кандидата,
    `Polygon::validate` отбрасывает самопересечения/вырождение, `bubble_polygon`
    падает в эллипс при плохом контуре.
  - `ChapterMap` строится до OCR, валидируется (перекрытия, пропуски,
    переполнение `strip_y + height`, нулевые размеры) и используется для
    межстраничного размещения (`split_rect_across_pages`) в авто-мердже и
    манифесте.
  - `textFit` = total/checked/fits/misses/skipped/missingFont.
- Проверка: Rust 391 + 38 ignored (было 378), fmt PASS. Глава 70 curated:
  23/23 fit, 0 ink outside, visual QA 85 стр., 0 флагов, `erasedInk 0`;
  63/85 страниц побайтно совпадают с прошлым curated-рендером (22 текстовые
  изменились из-за нового прямоугольника), стр. 62 больше не вылезает.
- Открыто: рендер не клипуется полигоном (проверка, не клип), OCR recall QA,
  panel detection/reading order, blind-глава, применение smart crop с
  пересчётом координат; confidence обрезки не калиброван.

## Universal engine RC: восстановление и глава 70 (2026-12-23)

- Ветка `integration/universal-engine-rc` от `1784fce`. `origin/main` после
  `git fetch` = `1807246`, он предок `1784fce` → вливание в опубликованный main
  fast-forward. Локальный `main` (`0e59397`) — отдельный коммит, уже сведённый
  в `6d4d0c0`; его не сливать. Ветки `feat/smart-localization`/`c9d69ba` нет.
- Восстановлено в пайплайне: `sort_reading_order` (ja RTL), `DialogueUnit` →
  `dialogue_units.json`, QA-retry по `manga::qa_flags` (манифест не
  перезаписывается), watermark-фильтры (включая традиционные `編輯`/`腳本`),
  офлайн-перевод `CH69_KIND=offline` (Argos zh→en→ru), пост-редактура
  `CH69_TRANSLATIONS_EDIT`, `CH69_MANIFEST_TEXT_ONLY`.
- Очистка: `restore_border_connected_ink` возвращает длинные/крупные тёмные
  компоненты, связанные с границей OCR-бокса (контур пузыря, рисунок). Без
  этого стр. 62 теряла контур; ограничение чистки только областью текста
  оставляло китайские остатки. Итог: контур цел, остатков нет (проверено
  визуально на 11/12/21/45/62).
- Приложение: `analysis.rs` + команда `analyze_chapter` (карта главы, типы
  страниц, предложения crop без OCR) и диалог «Файл → Анализ главы…» с
  предупреждением, что crop не применяется и защита неизвестна без OCR.
- Глава 70: курируемый OCR (23) + офлайн-перевод + редактура всех 23 реплик.
  Артефакты — `/workspace/project/chapter70_final` (pages/, chapter.pdf 85 стр.,
  chapter_long.png, JSON, visual/). Метрики: textFit 23/23, ink outside 0,
  erasedInk 0, damage 0, QA-флаги 0, protectedInk 20 687 px, 55/85 страниц
  побайтно равны оригиналу (30 изменены: 23 с текстом + 7 у шва).
- Проверка: Rust 398 + 38 ignored, frontend 466 (63 файла), `tsc` OK, fmt PASS.
- `cleaner::protect_border_ink` + 3 regression-теста (контур/глиф/рисунок);
  `smart_crop::CropTransform` с round-trip тестами (применение crop по-прежнему
  выключено); WindowViewer больше не сбрасывает пользовательский зум при
  позднем snapshot, тест проверяет инвариант панелей.
- Открыто: OCR Router 2.0 (PaddleOCR/Manga-OCR), recall на ground truth,
  panel detection/reading order, применение crop с пересчётом координат,
  полный UI-workflow, blind-глава.

## Секреты в документации (2026-12-23)

- В `docs/USER_GUIDE.md` и `docs/TRANSLATION_ACCEPTANCE_CRITERIA.md` был
  закоммичен реальный GCP API key (коммиты `6d4d0c0` и `1eae26d`). В HEAD
  значение заменено на `...`, но оно остаётся в локальной истории этих веток.
  Ключ считать скомпрометированным и ротировать.
- Ветки с этими коммитами не пушить: GitHub push protection блокирует пуш.
  Для публикации используется `integration/universal-engine-rc-publish` —
  один коммит от `1807246` с очищенным деревом.


## Merge with feat/manga-studio-production-engine (2026-12-23)

- Ветка `integration/universal-engine-merged` объединяет RC и
  `origin/feat/manga-studio-production-engine` (`6eb2ea3`): добавлены
  `page_analysis`, `vision`, `dialogue`, `translation`, `qa`, `glossary`,
  стадии pipeline (`qa`, расширенный config), `ocr_ground_truth`, команды
  `analyze_pages`/`apply_smart_crops` и TS-типы. Драйвер главы
  (`examples/chapter69_pipeline.rs`) оставлен наш: это приёмочный прогон.
- Конфликты: `lib.rs`/`api.ts` — объединение команд; `AGENTS`/`USER_GUIDE`/
  `DEVELOPMENT_GUIDE` — ручное сведение; `chapter69_pipeline` — наш.
- Секрет: в их `docs/USER_GUIDE.md` снова был ключ; в merged-ветке он заменён
  на `...`.
## Smart localization modules (2026-12-22, local branch `feat/smart-localization`)

- `page_analysis.rs`: content-aware smart crop. `AnalyzeOptions { mode, margin,
  detect_skew, apply_deskew }`. Cover/Title/Credits/Blank не обрезаются;
  удаляемая полоса проверяется на foreground (>0.1% → отказ). Duplicates —
  average hash + mean abs diff <2.5. Skew ±3°. Команды `analyze_pages` /
  `apply_smart_crops` (пишут копии, оригиналы не меняются).
- `vision.rs`: `RegionKind` + `detect_bubbles` (light region + dark outline) +
  `reading_order` (RTL для jpn). Эвристика, не ML.
- `dialogue.rs`: `DialogueUnit`; межстраничная склейка по позиции/пунктуации.
- `translation.rs`: `QualityIssue`, `build_instructions`, review prompt,
  `blocking`; независимый review-проход.
- `glossary.rs`: JSON-глоссарий, locked-записи, conflicts, apply_locked.
- `qa.rs`: отдельные scores (detection/translation/cleaning/lettering/
  composition), `qa/<id>_{original,detection,mask,cleaned,final}.png`.
- Пайплайн: `stitch = { crop = "smart", crop_margin = 4, deskew = false }`.
- E2E пример: smart crop, vision, units, glossary, review, QA; `GEMINI_API_KEY`
  должен быть явно в env (секрет не подставляется сам). Модель по умолчанию
  `gemini-3.5-flash-lite`, fallback `gemini-3.5-flash`; OpenRouter без кредитов.
- Правило отбраковки авто-OCR: conf <65 для обычных, <35 для коротких реплик с
  пунктуацией; cjk<2 без пунктуации — мусор. Это убирает ложные белые панели.
- Очистка: `clean_box` (кандидат, inset 2) отдельно от `place` (полный пузырь);
  `restore_long_dark_components` возвращает контур пузыря после заливки.
- Глава 69 — независимый прогон без манифеста; артефакты в
  `proba/independent/Глава_69` (если сгенерированы локально).

## Production engine pass (2026-12-22, branch `feat/manga-studio-production-engine`)

- Ветка создана от `c9d69ba`; ничего не запушено, не смерджено и не удалено.
- `qa.rs`: `CleaningStats { attempted, succeeded, incomplete, rejected, rolled_back }`.
  `cleaning = succeeded / attempted` (1.0 только если чистить было нечего, и в
  basis это сказано); `lettering = rendered / translated`; пропущенные реплики
  считаются `lettering_skipped`, а не overflow. Откат никогда не считается
  очисткой — `qa.json` показывает реальные пиксели.
- `page_analysis.rs`: `RectF` + `PageTransform` (`to_source`/`to_output`,
  `with_target_width`) — обрезка и resize имеют явное преобразование координат.
  `duplicate_of` теперь только для побайтово идентичных страниц; похожие
  страницы получают `similar_to` и не переиспользуются (иначе чужой текст).
- `pipeline`: `detect` понимает `mode = "auto"` (`vision::detect_bubbles`) и
  сортирует блоки через `vision::reading_order` (`jpn` — справа налево);
  `ocr` умеет `reuse_duplicates` и отдельно считает пустой OCR; `translate`
  реально работает (ollama/openai/openrouter/anthropic/gemini, `model`,
  `base_url`, `api_key_env`, `context`, `review`) через `dialogue::build_units`
  + `ai::translate_batch` + `glossary.json`, пишет `dialogue_units.json` и
  `translations.json`; `typeset` по умолчанию (`clean = true`) стирает
  оригинальные штрихи до отрисовки, `auto_fit` считает кегль и пропускает блок
  при кегле < 10 px; новая стадия `qa` пишет `qa.json` (требует `ocr` в DAG).
- Проверки: Rust 394 passed / 0 failed / 38 ignored, `cargo fmt --check` PASS,
  frontend 464/464, `tsc` PASS. E2E на 3 синтетических страницах: detect auto 3
  блока, OCR 3 текста + 1 пустой, 1 точный дубликат переиспользован, translate
  3/3 (локальный mock Ollama + review), typeset очищено 3/3, `qa.json`
  translated 3, PDF 3 страницы.
- Ограничения: Tesseract — единственный OCR-движок (router без моделей был бы
  фикцией); UI-preview smart crop не сделан; главы 69/70 не перепрогонялись —
  исходных страниц в репозитории нет. Отчёт: `docs/audit/*`.

## Branch consolidation + chapter 70 (2026-12-23, `main`)

- В `main` сведены и удалены все ветки: `integration/universal-engine-merged-publish`
  (универсальный localization-движок: `analysis`, `chapter`, `manga`, `smart_crop`,
  `textfit`, `visualqa`, `dialogue`, `qa`, `translation`, `vision`,
  `page_analysis`, диалог «Анализ главы»), `feat/ocr-validation` (GT-разметка,
  импорт манифеста, A/B fallback), `integration/universal-engine-rc-publish`
  (приёмка гл. 70) и `release/ml-ort` (ONNX-детектор под `--features ml`).
  `feat/manga-studio-production-engine` вошла предком `ocr-validation`.
  В репозитории осталась одна ветка `main`.
- Сведение: код = супермножество (merged-publish); `lib.rs` несёт все модули
  (включая `#[cfg(feature="ml")] pub mod ml;`), `api.ts` — объединение команд
  (`analyzeChapter`, `analyzePages`, `applySmartCrops`); драйвер
  `examples/chapter69_pipeline.rs` — приёмочный (2537 строк). Документация —
  обе стороны, секретов нет.
- Проверка: Rust **450 passed / 38 ignored**, frontend **466 (63 файла)**, `tsc`,
  `vite build`, `fmt`, `cargo check --locked` — всё PASS. Сборка Rust требует
  `cmake` (для `sentencepiece-sys`) + системные зависимости Tauri.
- Глава 70 переведена заново объединённым движком: 23/23 реплики, text fit 23/23,
  0 missing glyphs, visual QA 0 damage / 0 erased ink; `proba/final` и
  `proba/report/*.json` перезаписаны (85 PNG + PDF 85 стр. + длинный PNG).
  Живой Gemini (`gemini-flash-lite-latest`) перевёл 3/3 авто-пузыря — перевод
  не заблокирован; качество упирается в OCR. Авто-доказательство:
  `proba/report/auto_gemini/`.
- Что осталось для «полного» приложения (не блокеры): полный GUI-workflow
  редактирования, Apple/Windows реалы, внешний security-аудит, ротация старого
  GCP-ключа, OCR router (Manga-OCR/PaddleOCR), blind-глава без манифеста.

## Release 1.6.0 (2026-12-23) — merged engine, GUI RC, chapter 70

- Версия поднята 1.5.6 → **1.6.0** (package.json, Cargo.toml, tauri.conf.json, Cargo.lock).
- Clippy `-D warnings` по `--all-targets` чистый: исправлены 9 стилевых линтов в
  `chapter.rs` (derive Default), `cleaner.rs` (iter_mut/ copy_from_slice),
  `page_analysis.rs` (needless_range_loop), `render.rs` (`#[allow(too_many_arguments)]`
  с обоснованием), `translation.rs` (`rfind` вместо `filter().last()`) и 11 в
  примере `chapter69_pipeline` (не подавлены, а исправлены).
- Проверка на финальном дереве: Rust **450 passed / 38 ignored / 0 failed**
  (`cargo test --locked`), frontend **466 / 63 файла**, `tsc`, `vite build`,
  `cargo fmt --check`, `cargo check --locked --all-targets` — всё PASS.
- **RC:** `releases/1.6.0/zato-pereveli-studio_1.6.0_amd64.deb` (13.76 MiB,
  sha256 `dec5591f…`). Установлен через `dpkg -i`, запущен под Xvfb: стартовый
  экран и импорт главы 70 (85 страниц, статус «Страница: 1/85 · 800×862»,
  FPS 62). Скриншоты — `artifacts/delivery/reports/smoke_*.png`.
  AppImage не собран (нет `/dev/fuse`); Windows/macOS не собирались.
- **Глава 70:** курируемый прогон 23/23 (fit 23/23, visual QA 0 damage),
  `proba/final` обновлён ранее; комплект доставки — `artifacts/delivery/chapter70/`
  (PDF, glossary.md, translation_audit.json, visual_qa_report.md, pages/MANIFEST.json,
  FINAL_ACCEPTANCE.md). Живой авто-перевод Gemini 3/3 — `proba/report/auto_gemini/`.
- **Чистка репо:** 5 старых AppImage (`releases/*/*.AppImage`, ~460 МБ) сняты с
  учёта (`git rm --cached`), файлы остаются локально, `.gitignore` уже их покрывает.
  Исторические blob'ы остаются в `.git` (переписывание истории запрещено).
- Окружение: песочница пересоздаётся (apt-пакеты и `/tmp/target` теряются),
  Rust toolchain в `/workspace/.toolchain` переживает. Перед сборкой ставить
  `pkg-config cmake libwebkit2gtk-4.1-dev libgtk-3-dev libayatana-appindicator3-dev
  librsvg2-dev libssl-dev` и (для OCR) `tesseract-ocr-*`.
- Delivery: `artifacts/delivery/` (application/, chapter70/, reports/, checksums/),
  отчёт — `docs/release/FINAL_PRODUCT_REPORT.md`, заметки — `RELEASE_NOTES_1.6.0.md`.

## Batch translation chapters 71–150 + full source download (2026-12-25)

- Source: `twmanga.com`, slug `shaoshuaimeitianduzaichicu-bianyuewenhua`
  («少帥每天都在吃醋», 373 главы). Скачаны главы **71–373** в
  `proba/source/Глава_N` (300 папок, ~927 МБ; на сайте отсутствуют 233, 272, 273).
  URL главы — `0_{index}.html`; номер берётся из `<title>` (`第N話`), потому что
  index и номер главы расходятся (0_70=гл.69, 0_151=гл.150, 0_372=гл.373).
- Скачивание: HTML содержит прямые ссылки `s2.bzcdn.net/scomic/<slug>/0/<dir>/<n>.jpg`
  (реально WebP). Отдельный загрузчик повторяет фильтр парсера — только кадры
  ≥450×450 (мелкие полосы 800×67…194 отбрасываются), дедуп по номеру, resume,
  6 потоков. Chromium для картинок не нужен; `tmanga parse` остаётся для GUI.
- `src-tauri/examples/chapter69_pipeline.rs` доработан: имя главы/проекта/PDF/длинного
  PNG берётся из папки (`Глава_N`), страницы `Cover`/`Credits` пропускаются
  (иначе OCR переводит логотипы и водяные знаки), пузыри с <2 CJK без пунктуации
  отбрасываются.
- Движки перевода (все через `ai::translate_batch`, `CH69_BATCH=100` = один запрос
  на главу): Groq `qwen/qwen3.8-27b` (71–88), `openai/gpt-oss-120b` (89–119),
  `openai/gpt-oss-20b` (120–126). У Groq free-tier **100 запросов/модель/сутки**;
  после исчерпания — офлайн Argos `zh→en→ru` (127–150), модели лежат в
  `$ZPS_DATA_DIR/mt-models/{zh_en,en_ru}`.
- Итог: **80 глав (71–150), 6049 страниц, 2545 реплик, 2544 переведено (100%),
  2025 вписано (79.6%), 519 не влезло**. PDF + report/translations/qa/ocr/
  chapter_map — `proba/translated/Глава_N` (+ `TRANSLATION_BATCH_71_150.md`,
  `summary.tsv`); полные PNG и длинные полосы — `/tmp/mts-data/translated/`
  (7,1 ГБ, в git не кладутся).
- Ограничения (потолок OCR, не регрессии): короткие стилизованные пузыри
  («雪秋？」→ «广雪秋 攻») читаются с лишними знаками; пузырь на границе страниц
  ставится только на большую часть (вторая страница остаётся с оригиналом);
  часть реплик обрезана (`truncated`/`fragment`); жёлтые водяные знаки bao…com
  внутри пузырей не всегда удаляются; Argos на 127–150 буквальнее LLM.
- Секреты: `GEMINI_API_KEY` в песочнице — OAuth-токен `AQ.…`, `generativelanguage`
  отвечает `ACCESS_TOKEN_TYPE_UNSUPPORTED`; рабочий LLM-ключ — `FROM_API_KEY`
  (`gsk_…`, Groq, OpenAI-совместимый `https://api.groq.com/openai/v1`).

## Batch translation chapters 151–200 (2026-12-28)

- 50 глав (151–200), **3613 страниц, 1654 реплики, 1654 переведено (100%),
  1266 вписано (76.5%), 388 не влезло**. PDF + JSON —
  `proba/translated/Глава_151..200`; сводка — `TRANSLATION_BATCH_151_200.md`,
  `summary_151_200.tsv`.
- Движки: Groq `openai/gpt-oss-120b` (151–194), `openai/gpt-oss-20b` (195–200,
  после исчерпания квоты 120b).
- **Регрессия merge**: union-коммит `d2c9a766` подмешал `exp/ppocr-boxes` и
  перезаписал `src-tauri/examples/chapter69_pipeline.rs` непатченной версией.
  Из-за этого прогон 151–200 шёл без пропуска Cover/Credits и с именами
  `Глава_70.pdf`. Патч восстановлен и усилен: Cover пропускается до OCR,
  Credits фильтруется **по тексту** (`is_credits_text`: маркеры `月文化`,
  `奇艺`, `童话`), поэтому сюжетные реплики на светлых страницах не теряются.
- 6 глав (157/177/184/187/193/200) перепрогнаны с новым фильтром; в остальных
  44 credits-страницы восстановлены из оригиналов, PDF пересобраны. Имена PDF
  приведены к `Глава_N.pdf`. Тест: `git log translate-all` однозначен
  (каталог данных переименован в `exp-ppocr/`).

## Консолидация: корпус arena + недостающие главы (2026-12-28)

- В `translate-all` влит `arena/21d1e71b-translate-manga` (300 переведённых глав
  71–373 без 233/272/273, `proba/source` 302, `proba/translated` 300,
  `exp-ppocr`, `scripts`, `docs`) трёхродительским merge `8b25b949`. Наши
  LLM-переводы 71–200 и патченный `chapter69_pipeline` оставлены; ветка arena
  удалена. На remote остались только `main` и `translate-all`.
- Из tip убраны старый корпус `source/`/`translate/` (183/32) и легаси
  `Глава_69.zip`.
- Недостающие главы скачаны с зеркал (на twmanga/baozimh их нет):
  - **233** — baozimh `0_234.html` (slot 234), картинки
    `s1.bzcdn.net/scomic/<slug>/0/234-np46/1..77.jpg`; после фильтра ≥450 — 69 стр.
  - **272/273** — mh160 главы 274/275 (`第274话 香囊`, `第275话 百蛇`), картинки
    `mhpicwt.tgmhfc.uk`/`mhpic5er.tgmhfc.uk`; 72 и 69 стр. Нумерация mh160
    смещена (+2 к нашей), поэтому брались 274/275, а не 272/273.
  - Переведены `gpt-oss-120b`: 233 — 32/32, 272 — 21/21, 273 — 25/25; PDF в
    `proba/translated/Глава_233|272|273`.
- `manifest.json` пересобран из фактов: **305 глав с исходниками, 303 перевода,
  23 201 / 23 027 страниц**; quality: `llm` 109, `draft` 24, `corpus` 170.
- `README.md` переписан под смешанную ветку (код + корпус, структура, покрытие,
  качество, как обновлять).
- Чистка: удалены `dist/` и `src-tauri/gen/`, `git gc --prune=now`, `git fsck`;
  рабочее дерево ~3,7 ГБ, `.git` ~4,4 ГБ (история не переписывается).

## History cleanup + full audit (2026-12-28, option A)

- История переписана `git filter-repo` (вариант A): удалены только ненужные
  blob'ы — все `*.AppImage`, легаси-корпус `translate/` и `source/`, все
  `*_длинный.png`. Корпус `proba/source`+`proba/translated` сохранён.
- Локальный pack **4,34 → 3,12 ГиБ**, удалено 4 564 blob'а (~1,90 ГБ). Ветки
  `main` и `translate-all` и 29 тегов force-pushed (SHA изменились); для обхода
  лимита GitHub 2 ГБ/пуш история заливалась чанками через временные ветки,
  затем они удалены. Бэкап: `/tmp/backups/pre-rewrite-20261228.bundle`.
- GitHub API сразу после пуша всё ещё показывает 4,34 ГБ: старые объекты
  недостижимы, но ждут GC на стороне GitHub (может потребоваться Support).
- Мелкие правки: `Глава_273/chapter.json` (raw 75 / filtered 6 / downloaded 69),
  удалён легаси `originals/`, README теперь честно говорит, что `main` тоже
  содержит корпус (PR #21); `translate-all` влит в `main`, деревья идентичны.
- Полный верификатор (`scripts/verify_translations.py`): **303 главы, 23 027
  страниц, 12 276 пузырей, 9 872 переведено (80,4%), fits 8 944 (72,9%),
  0 жёстких ошибок, 0 пустых переводов**; `untranslated_cjk` — 1 984 пузыря
  (в основном arena 201–373, `manual-agent`), 5 строк с CJK-остатками,
  `needs_review` — 2 664.
- Модели: qwen 18, gpt-oss-120b 73, gpt-oss-20b 18, offline 24,
  manual-agent 170. `fsck` чист; веток только `main` + `translate-all`, тегов 29.

## Crop page keeps vector content (2026-12-30)

- Дефект: при постраничной обрезке (`applySelectionCrop` → `crop_page`) блоки
  текста/фигуры и OCR-регионы оставались в старых абсолютных координатах, а
  `afterPageOp` вообще сбрасывал OCR и переводы. Визуально «всё съезжало».
- `lib/contentShift.ts`: `remapContentAfterPageCrop` (сдвиг контента страницы на
  origin кропа, клип по краям, сдвиг последующих страниц на удалённую высоту),
  `remapContentAfterPageBandDelete` (`delete_page_region`), `remapContentAfterPageDelete`
  (`delete_page`, с переиндексацией `pageIndex` у OCR). Общий помощник
  `remapContentWith` сохраняет идентичность неизменённых объектов.
- `App.tsx`: `runRemappedPageOp` объединяет растровую операцию с remap и
  историей `raster-vector`; через него теперь идут обрезка выделения (page-local),
  обрезка ленты, удаление области, удаление страницы из меню/панели и из
  «Удалить выделенное» для всей страницы.
- Проверка: `contentShift.test.ts` +6 тестов, frontend **472 / 63 файла**,
  `tsc --noEmit`, `vite build` — PASS. Rust не менялся.
- Остаётся: split/merge/rotate/flip/resize/move по-прежнему сбрасывают OCR и не
  двигают блоки; при необходимости делать отдельные remap-функции.

## All page operations keep vector content (2026-12-30, v1.6.2)

- Добавлены remap-функции для оставшихся операций:
  `remapContentAfterPageMove` (перестановка порядка),
  `remapContentAfterSplit` (гориз. сдвиг / верт. масштаб половин),
  `remapContentAfterSplitLine` (границы каждой стороны),
  `remapContentAfterMerge` (верт. стек / гориз. укладка с масштабом),
  `remapContentAfterTransform` (rotate90/180/270, flip-h/v, trim),
  `remapContentAfterResize` (масштаб всей ленты),
  `remapContentAfterBandDelete` (`remove_band`, переиндексация после разрыва
  страниц). `remapContentWith` теперь принимает либо готовый `Item` (для
  масштабирования кегля/поворота), либо прямоугольник.
- `src/lib/contentBounds.ts`: `contentBoundsFromThumbnail` и
  `splitLineBoundsFromThumbnail` повторяют `pages::content_bounds` на thumbnail
  (trim — threshold 12, split line — 8, margin 2). `App.tsx` запрашивает
  `api.pageThumbnail(index, 512)` перед `trim`/`split_page_line`.
- `runPageOp`/`afterPageOp` удалены: все операции идут через
  `runRemappedPageOp`. `removeBand` тоже переведён на него; в
  `remapContentAfterVerticalCrop` переводы теперь фильтруются и по `itemId`.
- Текст и фигуры при rotate поворачиваются вместе со страницей
  (`rotation += 90/180/270`, Konva/экспорт вращают вокруг центра). OCR-боксы
  при rotate90/270 меняют ширину и высоту местами.
- Проверка: frontend **488 тестов / 64 файла** (`contentShift` 30,
  `contentBounds` 4), `tsc --noEmit`, `vite build` — PASS. Rust не менялся.
- Ограничения: trim/split_line — thumbnail ≤512 px (±1–2 px); flip не зеркалит
  текст; resize при смене пропорций берёт кегль по меньшей оси.

## Crop fixes: multi-page selection and handle resize (2026-12-30)

- `lib/geometry.ts::resizeRect` for `w`/`n` handles used `Math.max` and collapsed
  the rectangle to `minSize` whenever the pointer moved away from the opposite
  edge. Now it uses `Math.min(point, right - minSize)` (clamped to 0), so west
  and north handles actually resize. Covered by `geometry.test.ts`.
- `lib/pageCrop.ts::cropPlanForRect` no longer falls back to whole-strip crop
  when the rectangle crosses a page seam or runs past the page width. It builds
  one page-local target per intersected page, skips pages fully inside the
  rectangle, and returns `mode: "pages"` for several targets. The destructive
  strip crop stays only on the explicit «Обрезать ленту» button.
- `App.tsx::applyMultiPageCrop` applies targets bottom-up (cropping a later page
  does not move earlier pages, so each target keeps its original page-local
  rectangle), remaps vector/OCR/translations after every step and writes one
  `raster-vector` history entry with `rasterSteps`. Undo/redo loop
  `api.undoRaster`/`redoRaster` that many times. Limit: 60 pages per gesture
  (Rust history keeps 60 entries).
- `changeTool("crop"/"ocr")` keeps an existing `cropRect` instead of
  overwriting it with the Rect-tool selection.
- Labels: «Обрезать страницы по выделению» (menu/panel), tooltip explains that
  other pages survive.
- Проверка: frontend **490 тестов / 64 файла**, `tsc --noEmit`, `vite build` —
  PASS. Rust не менялся.

## History rewrite + translate-all restore (2026-12-30, v1.6.3)

- По явному запросу владельца история `main` переписана `git filter-repo` с
  `--invert-paths`: удалены исторические каталоги корпуса и мусор
  (`source`, `translate`, `translated`, `translate-pdf`, `proba`, `exp-ppocr`,
  `releases`, `artifacts`, `originals`, `workspace`, `node_modules`,
  `skill-translate`, zip-архивы). В текущем дереве `main` этих путей нет; код и
  docs сохранены.
- История `main` уменьшена до **~78 МБ**; все 428 коммитов и 30 тегов `main`
  переписаны, `main` и теги force-pushed.
- Ветка **`translate-all` восстановлена** (по требованию владельца) на GitHub
  через API ref на прежний tip `40dfc275`; корпусной процесс продолжил её
  обновлять (на момент проверки tip `ad2cc606`, «Translate chapter 96…»).
  Она содержит старую историю корпуса; локальный `.git` с этой веткой —
  **~4,8 ГБ**. Полный клон со всеми ветками — ~4,8 ГБ; code-only клон:
  `git clone --single-branch --branch main`.
- Backup до переписывания:
  `/workspace/backups/translate-manga-pre-rewrite-20261230.bundle` (4,7 ГБ,
  вне репозитория; `git bundle verify` — complete history). Локальная страховка
  старого локального `translate-all` — `backup/translate-all-local-a02042f3`.
- GitHub API `repos/.../size` всё ещё показывает ~4,9 ГБ: старые объекты
  удерживаются `refs/pull/*` старых merged PR (удалить PR/ref через API нельзя).
  Для очистки серверного хранилища нужен GitHub GC/Support.
- Повторная проверка 2026-12-30: frontend **490 / 64**, `tsc`, `vite build`;
  Rust `fmt`, `check`, `test` (**446 + 1 + 3, 38 ignored**), `clippy -D warnings`;
  GUI Xvfb: v1.6.3, импорт 3 страниц, растягивание рамки, обрезка 800×2700,
  Ctrl+Z → 800×3600 — PASS.
- Релизная страница v1.6.3 удалена 2026-12-31: у неё не было установщиков.
  Тег `v1.6.3` сохранён. Оставлены только релизы с ассетами-установщиками
  (v1.6.4 — последний; v1.6.1/1.6.2 тоже удалены как code-only).

## v1.6.4: trim/split clipping + Linux installers (2026-12-30)

- `remapContentAfterTransform` (trim) now drops items/regions outside the content
  bbox and clips crossing blocks; previously they mapped to negative offsets and
  stayed on the page.
- `remapContentAfterSplit` clips a block crossing the cut line to the half that
  owns its centre. `remapRegionRect` returns half-relative coordinates, so the
  code converts back to absolute before `place()`.
- Tests: frontend **492 / 64** (`contentShift` 32), `tsc`, `vite build`.
- Real Rust tests: OCR fixtures parallel==sequential, CJK wrap, autofit,
  PDF/poppler, parser browser — PASS. Rust unit/CLI/self-test 446 + 1 + 3,
  38 ignored; clippy/fmt/check PASS.
- Installers built: `releases/1.6.4/` (deb 13.70 MiB, AppImage 86 MiB,
  SHA256SUMS). AppImage via `scripts/package_appimage_container.sh`
  (`APPIMAGE_EXTRACT_AND_RUN=1`); deb installed with `dpkg -i`. Both launched
  under Xvfb with a 3-page synthetic chapter.
- `translate-all` restored and continues updating (chapter 97+). Full clone
  includes corpus; `main`-only clone ~78 MiB.
- Релиз v1.6.4 с установщиками: https://github.com/Pavel1778/translate-manga/releases/tag/v1.6.4
- Повторная проверка 2026-12-31: release assets v1.6.4 скачаны с GitHub,
  `sha256sum -c SHA256SUMS` OK; deb установлен через `dpkg -i`, deb и AppImage
  запущены под Xvfb (v1.6.4, импорт 3 страниц). Frontend 492/64, Rust
  446+1+3/38, fmt/check/clippy, real OCR/CJK/autofit/PDF/parser — PASS.

## v1.7.0: text highlight, text gradient, transparent styling (2026-12-30)

- `TextItem`/`TextStyle` gained `highlightColor`, `highlightAlpha` and `gradient`.
  Highlight is a marker-style rounded rect inside padding; gradient uses the same
  `ShapeGradient` stops/angle as shapes and overrides `color`.
- Frontend: `VectorNode` uses Konva gradient fill for horizontal text and
  `gradientColorAt` per glyph for vertical text; highlight is drawn above the
  background but below glyphs. `PropertiesPanel` has a shared `GradientControls`
  for text and shapes plus highlight color/alpha; `TextFormatBar` has text opacity.
- Rust `render.rs`: `parse_gradient`/`gradient_color`; shapes now export gradients
  per pixel (previously editor-only), text exports per glyph, highlight is drawn
  for both horizontal and vertical text. Opacity multiplies gradient alpha.
- Settings/presets normalize and preserve the new fields; old projects without
  them render unchanged.
- Tests: frontend **497 / 65** (gradient sampling, PropertiesPanel, existing),
  Rust **448 unit + 1 CLI + 3 self-test, 38 ignored**; `tsc`, `vite build`,
  `cargo fmt`, `check`, `clippy -D warnings` — PASS.
- New Rust tests: `renderer_draws_shape_gradient`,
  `renderer_draws_text_gradient_and_highlight`.
- Version bumped to 1.7.0; no release/tag yet (v1.6.4 remains the published one).
- GitHub releases cleanup (2026-12-31): удалены release-страницы v1.6.1,
  v1.6.2, v1.6.3 (0 ассетов). Оставлены только релизы с установщиками;
  v1.6.4 — последний опубликованный. Теги не удалялись. `main` с v1.7.0
  запушен, отдельного релиза v1.7.0 нет.

## Corpus retranslation: chapters 98+ (2026-12-31)

- `translate-all` is data-only: `translated/Глава_N.pdf` + `.translated.json`
  (list of chapters already rebuilt from clean pages). Before this session the
  list stopped at 97. The PDFs for 98+ are the *old draft* renders: Chinese is
  still visible and a faint grey Russian ghost is baked into the page images.
- Clean source pages are NOT in the working tree (history rewrite dropped
  `proba/`). They survive in history: `git show e456ba13:proba/source/Глава_N/`
  (300 chapters, 71–373; 69/70/233/272/273 are elsewhere/absent). Extract them,
  do not translate from the ghost PDFs — the ghost makes OCR read mixed text.
- Tool: `scripts/retranslate.py` (RapidOCR zh → Google Translate → erase →
  typeset with the bundled Balsamiq Sans). Commands:
  `--chapter <src_dir> <out_dir>`, `--audit <out_dir>`, `--pdf <dir> out.pdf`
  (150 dpi, page size = px·72/150, matches the existing 384-pt pages).
  Unit tests: `python3 scripts/test_retranslate.py` (needs numpy + Pillow only;
  RapidOCR is imported lazily).
- Algorithm: OCR on a ghost-suppressed copy; merge OCR lines into one bubble per
  white region (`_same_bubble` checks horizontal overlap + a white gap band, and
  side-by-side columns of vertical text); classify the background
  (`background_kind`: flat uniform → bubble, uniform coloured → light, art → skip);
  erase dark-neutral glyphs + grey ghost (keeps coloured art, background-relative
  threshold) and verify the glyphs are gone before drawing (a watermark over a
  bubble or art is left untouched instead of overdrawn); rotate-aware handling
  for slanted notes/signs (`erase_polygon` + `draw_rotated`); stylised
  light-outline text (song lyrics) is skipped (`_dark_text_frac`).
- Commit each finished chapter to `translate-all` with
  `git read-tree`/`update-index --cacheinfo`/`commit-tree` on a temp index (no
  worktree checkout of the ~1.7 GB branch); update `.translated.json` in the
  same commit. `.translated.json` now covers 69–115 (47 rebuilt chapters);
  local `translate-all` was reset to `origin/translate-all` (d7eb3c24) before the
  clean 98–115 pass because nothing had been pushed yet.
- Verification per chapter: `--audit` counts residual CJK on the rendered pages
  (SFX/vertical text/watermarks are skipped on purpose and show up there), PDF
  page count must equal the source page count, and spot pages are viewed.
  Existing 71/90 keep 2–3 residual SFX pages, so the new chapters match the bar.
- Known limits: SFX and vertical text are left in Chinese (skipped); stylised
  song-lyric pages keep their original outline text; rare page-edge bubbles are
  cut; translation quality comes from a free OpenRouter LLM with MyMemory/Google
  fallback, not the `llm` batch of 71–200. Watermarks (`baozimh`,
  `ACloud`, `集云`, `免费漫`) and credits (`编辑/剧本/原著/…`) are filtered via `SKIP_TEXT`.
- Google's keyless endpoint returns **HTTP 429 after heavy use**; OpenRouter free
  models have a **daily cap** (`free-models-per-day`). Translation tries, in
  order: OpenRouter LLM batch (`OPENROUTER_API_KEY`, `ZPS_MT_MODELS`, default
  `openrouter/free` + nemotron) → Google per line → **MyMemory** (`zh-CN|ru`, no
  key). `run_chapter` is two-phase: OCR/erase every page, translate the chapter in
  batches, then typeset. A JSON cache (`ZPS_RT_CACHE`) avoids re-paying for
  repeated lines; a chapter aborts (no commit) when <60% of bubbles were placed.
- Delivered this session: `translate-all` chapters **98–373** (276 new commits
  on top of `d7eb3c24`), 21027 pages, `.translated.json` covers **69–373** (the
  whole corpus, 305 chapters). Residual CJK pages: ~4% (mostly SFX and watermarks
  for 201+), song lyrics, and bubbles split across a page boundary. Every PDF page
  count equals its clean source count except the legacy chapter 69 (82 pages vs 89
  in `f0bd40d1`; it was a separate curated run).
- 233 and 272/273 have no source in `e456ba13`; their clean pages live in
  `f0bd40d1:proba/source/Глава_N` — the driver falls back to it.
- Free-translator quota walls hit during the run (Google 429, OpenRouter
  `free-models-per-day`, MyMemory 429). Late chapters (360–373) were first done
  with the offline **Argos** zh→en→ru (MiniSBD) model, then re-run with **Google**
  once its quota reset (better quality). Chapters 98–359 used OpenRouter/MyMemory.
- Verified 2026-12-31: all 306 PDFs in `translated/` open; coverage 69–373 is
  complete (no gaps); page count equals the clean source for every chapter but 69.
  A per-chapter audit of **all 305 chapters** (6 evenly spaced pages each, 1830
  pages) found residual CJK on 3.1% of sampled pages, in 53 chapters — almost all
  SFX (`摇头`, `点头`, `起身`, `咳咳`, `山`) and watermarks (`广漫書`, `免费国画`,
  `同仁医院` sign), plus a few page-edge dialogue lines.
