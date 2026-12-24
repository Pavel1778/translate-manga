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
- В репозитории осталась одна ветка `main`; остальные влиты и удалены
  (30-дневное окно восстановления на GitHub). Локальные страховочные refs:
  `refs/backup/main-1.2.0`, `refs/backup/crop-perf-1.2.1`,
  `refs/backup/fix-pro-editor-1.2.1`, `refs/backup/arena-design`.
- GitHub отклоняет файлы больше 100 МБ. AppImage 1.2.1 весит 105,7 МБ, поэтому
  в git его нет: собранный deb лежит в `releases/1.2.1`, AppImage собирается
  локально (`npx tauri build --bundles appimage`). Не коммитить AppImage
  крупнее 100 МБ — push будет отклонён.
- Запрещено: force push, `git reset --hard`, переписывание опубликованной истории.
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
  Разрезание/объединение/поворот/масштаб/удаление/перемещение страниц сбрасывают
  OCR-регионы и переводы (отменяется вместе с растром), но **не пересчитывают
  координаты текстовых блоков** — после такой операции проверьте их положение.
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

## v1.6.1 Quality & Distribution Closure (2026-12-23, branch `release/v1.6.1-quality-closure`)

- База `v1.6.0` = `d21d29a`. Ветка `release/v1.6.1-quality-closure`, checkpoint `58ca178`.
  Тег `v1.6.0` и его assets не тронуты; history не переписывалась; **не опубликовано**.
- **Исходный код идентичен 1.6.0** (`git diff d21d29a HEAD -- src-tauri/src examples src`
  пуст). В 1.6.1 менялись только версии (4 строки в package.json/Cargo.toml/Cargo.lock/
  tauri.conf.json) + docs/artifacts. Поэтому Rust 450/38 + clippy 0 с `d21d29a` применимы,
  а релизная сборка 1.6.1 собрала тот же код.
- **translate-all/**: `Глава_69` (82 стр., авто OCR+Gemini, 24/28) и `Глава_70`
  (85 стр., курируемый манифест 23/23, QA 0 damage) — все главы, чьи исходники есть в репо.
  Глав 71+ в репозитории нет.
- **skill-translate/**: переносимый Agent Skill (+ копия в `.agents/skills/skill-translate/`).
  Отдельный репозиторий создан: https://github.com/Pavel1778/skill-translate (нужен PAT —
  OAuth-токен `GITHUB_TOKEN` не умеет создавать репозитории).
- **Security**: реального GCP-ключа в этом репо нет (только литерал `AIza…` в тексте);
  ZIP-импорт защищён (`archive.rs::safe_relative_path`, symlink reject, self-cleaning TempDir).
  См. `docs/security/SECURITY_CLOSURE_1_6_1.md`.
- **RC 1.6.1**: deb `efdb4690…` (14 423 600 Б), AppImage `58adf294…` (104 487 416 Б, собран
  без FUSE, запуск через `APPIMAGE_EXTRACT_AND_RUN=1`). `sha256sum -c` OK; deb ставится,
  импортирует гл. 70; AppImage запускается и импортирует гл. 70. Каталог
  `artifacts/delivery/release-1.6.1/`. AppImage в git не кладётся (`.gitignore`).
- **GUI E2E**: частичный — запуск/импорт/«До-После»/навигация (End→85/85)/`session.json`
  через xdotool+скриншоты; backend — интеграционными тестами. Полный WebDriver-обход не
  автоматизирован. Отчёт: `artifacts/delivery/reports/gui_e2e_report.md`.
- **Замечание по окружению**: песочница несколько раз пересоздавалась под тяжёлой сборкой
  (терялись `/tmp/target` и apt-пакеты; `/workspace` и toolchain целы). Перед сборкой ставить
  apt-зависимости и `tesseract`; проверять `git status` после каждого рестарта.
- Итоговый отчёт: `docs/release/FINAL_1_6_1_CLOSURE_REPORT.md`; README обновлён под 1.6.1.

## Quality iteration 2 (2026-12-24, ветка `translate-manga`, от `75805fd`)

- **Перевод.** `scripts/translation.py` заменил `_gemini`, который глотал любое
  исключение и отдавал `""`. Теперь у каждой неудачи имя: `quota_exhausted`,
  `server_error`, `http_error`, `blocked`, `empty_candidate`, `empty_text`,
  `unparsable`, `untranslatable`, `rejected` (`empty_answer`/`identical_to_source`/
  `cjk_left`/`implausibly_long`). Батч — JSON-схемой, затем нумерованные строки,
  затем поштучно; backoff только для временных классов. Диагностика —
  `workspace/translations/chapter-XXX.diagnostics.json`, сводка — в `CHAPTER_STATUS.json`.
  ch69: 175/205 строк (было 63 непустых), 21 `quota_exhausted`, 2 `rejected`, 7 водяных знаков.
- **Не стирать без перевода.** Клин и отрисовка атомарны: восстановление идёт на
  копии, фиксация — только после успешного `draw`. `no_fit`/нет перевода ⇒ страница
  не меняется. Раньше `no_fit` оставлял пустое облачко (стр. 17 ch69).
- **Контраст.** `scripts/rendering/contrast.py`: цвет по медиане **стёртой**
  поверхности, WCAG ≥ 4.5, обводка при пёстрой поверхности (`std > 40`).
  `text_layout.draw` возвращает `{ok,size,lines}` и принимает `stroke_width/fill`.
- **Баг кегля.** Старый цикл подгонки ограничивался 60 итерациями и всё равно
  рисовал: стр. 73 ch69 — кегль 157 в блок 411×272, текст уходил above бокса.
  Теперь `while size >= min_size ... else: return ok=False`, плюс проверка ширины строки.
- **Постраничный QA.** `scripts/qa/page_qa.py` → `workspace/qa/chapter-XXX/page-NNN/`
  (`original`, `final`, `overlay`, `mask`, `change`, `page.json`) и `summary.json`.
  `verify_chapter.py` требует `changed_outside_allowed == 0`. ch69: 0 на 91 стр.,
  ch70: 0 на 96 стр. Картинки QA в git не кладутся (`.gitignore`), только summary.
- **Аудит CJK.** `scripts/audit_cjk.py`: каждый «иероглиф» проверяется по пикселям —
  `leftover` (не изменён) vs `noise` (chi_sim прочитал кириллицу). Готовность — по
  `leftover`. ch69: 239 leftover + 65 noise; ch70: 305 + 50. Старое «139» было ниже,
  потому что движок стирал китайский без перевода, а метрика не отделяла шум.
- **Водяные знаки.** `special_text.chapter_watermarks()` — строки на ≥30% страниц
  (`包子漫画` и т.п.) не переводятся и стираются политикой `erase`.
- **Инструменты.** `pipeline.py --reuse-ocr --reuse-translations` (итерация по
  рендеру без квоты), `scripts/retry_translations.py --chapter N [--kinds ...]`,
  `scripts/cjk_zero_scan.py`. Тесты: `scripts/test_{translation,rendering,page_qa,
  audit_cjk,retry_translations,cleaning,pipeline}.py` — 65 штук, все зелёные.
- **Не сделано (осознанно):** сегментация (`textured background` 70, `no inner
  strokes` 34, `only border/art` 11 на ch69) — менять правила без разбора кропов
  рискованно, можно порвать контур пузыря. ch70 прогнан на старом кэше перевода
  (88/209) — это проверка движка, не приёмка. Главы 71–75 не запускались.
- Отчёт: `docs/QUALITY_ITERATION_2.md`.

## Segmentation audit + external OCR benchmark (2026-12-24, ветка `audit/segmentation-and-bench`)

- **Правила сегментации не менялись.** `scripts/segmentation_audit.py`
  проигрывает конвейер до каждого отказа и сохраняет кроп, состояние, бокс,
  «ослабленную» маску, OCR-пробу и `component_stats` (clipped glyph vs outline).
  Артефакты: `workspace/audits/segmentation/chapter-069/` (+`contact_sheet.png`,
  `audit.json` с пустыми `manual_cause`/`decision`). Отчёт — `docs/SEGMENTATION_AUDIT.md`.
- **ch69, 52 отказа:** 34 `no inner strokes`, 11 `only border/art`, 4 `tiny box`,
  3 `no strokes`. 45 из 52 — «весь штрих упирается в границу бокса» (геометрия
  бокса, а не текстура). 28 содержат обрезанные глифы, 18 — только контур/рисунок,
  24 кропа содержат CJK, 19 — правдоподобный китайский текст.
- **Ослаблять маску нельзя (измерено):** вариант Otsu+pad2 строится в 19 случаях,
  но в 8 задевает контур; среди 11 «чистых» кандидатов нет ни одного с
  правдоподобным текстом. Среди 19 текстовых регионов: 16 не поддаются
  ослаблению, 2 задевают контур, 0 безопасных. Вывод: проблема в детекции
  бокса и OCR, а не в маске.
- **35 → 34 объяснено:** `p55-4` (стр. 55, `2位就是和`). Старый порядок стирал
  соседей без перевода, фон становился однородным; сейчас соседи сохранены →
  `textured background`. Прогон обоих порядков даёт ровно 35 и 34.
- **Внешний OCR (измерено):** `scripts/bench_external_ocr.py` + RapidOCR
  (`rapidocr-onnxruntime 1.2.3`, PP-OCR ONNX, Apache-2.0, CPU, 0,212 с/страница).
  ch69: PP-OCR 110 CJK-боксов, мы 223, сопоставлено 87; **19 строк (72 иероглифа)
  не пересекаются ни с одним нашим регионом и пиксельно не изменены** на готовых
  страницах; 136 наших «лишних» регионов — 133 с `conf < 65`, то есть мусор.
- **Слепота метрики:** `audit_cjk.py` видит только то, что прочитал `chi_sim`.
  Поэтому «239 leftover» — нижняя оценка (реально ≥311 на ch69), а «ноль
  остаточного CJK» нельзя подтверждать одним движком — нужен двухдвижковый аудит.
- **Лицензии (GitHub/HF API, 2026-12-24):** Koharu Apache-2.0 (README: MIT OR
  Apache-2.0); BallonsTranslator и comic-text-detector — **GPL-3.0** (код копировать
  нельзя); PaddleOCR/RapidOCR/LaMa/manga-ocr — Apache-2.0; **NLLB-200 — cc-by-nc-4.0**
  (M3MONs использовать как есть нельзя). Требования к железу и план эксперимента —
  `docs/EXTERNAL_ENGINES_BENCHMARK.md`.
- **Не сделано:** Koharu/BallonsTranslator не запускались (GPU/веса/GPL), LaMa и
  PP-OCR-боксы в рендер не интегрированы, главы 71–75 не прогонялись, квота Gemini
  на 2026-12-24 исчерпана (21 перевод ch69 ждёт `retry_translations.py`).
- Тесты: 80 (`scripts/test_*.py`), все зелёные. Коммиты: `2ecb833` (аудит),
  далее отчёт по внешним движкам.

## Experiment `exp/ppocr-boxes` (2026-12-24, ветка от `4c43f97`)

- **Итог: 5 из 6 критериев приёмки пройдены, `leftover` не улучшен на
  отгружаемой странице → исследовательская ветка, слияние не предлагается.**
  Отчёт — `docs/EXPERIMENT_PPOCR_BOXES.md`, артефакты —
  `workspace/exp/ppocr_boxes/chapter-069/summary.json` (+ `baseline-ch69.json`).
- 19 кандидатов PP-OCR: **13 принято** (0 задевают контур), 4 `mask_failed`
  (3 `no strokes`, 1 `no inner strokes`), 2 `restore_rejected` (textured),
  4 дубля наших регионов.
- Все 13 принятых — реплики, поэтому стирать их нельзя (атомарность: нет перевода
  ⇒ нет стирания; квота Gemini исчерпана). Отгружаемый набор: 311 → **311**.
  Симуляция (стирание без текста, НЕ продукт): 311 → **245**.
- Безопасность: 0 изменённых пикселей вне разрешённых боксов на 91 странице в
  обоих наборах, QA `clean`, 0 пересечений с контуром, 0 изменений в наших
  восстановленных регионах (переводы целы).
- Найдено попутно: `WATERMARK_TOKENS` не знает `包子漫书`/`包子漫書` (p59 ушёл в
  «реплики»); светлые водяные знаки (`最新免费漫画`) маска не берёт (`no strokes`) —
  нужен отдельный масочный путь для водяных знаков.
- **Песочница пересоздаётся между сессиями:** `/usr/bin/python3` исчез, ставить
  `sudo apt-get install -y tesseract-ocr tesseract-ocr-chi-sim poppler-utils` и
  `/usr/local/bin/pip3 install --target /tmp/libs numpy opencv-python-headless pillow
  rapidocr-onnxruntime`, запускать `PYTHONPATH=/tmp/libs /usr/local/bin/python3 ...`.
  Артефакты в `/workspace` и git переживают пересоздание, `/tmp` — нет.
- Тесты: 91 (`scripts/test_*.py`), все зелёные. Коммит `f4d5ddd`. Push не делался.

## Experiment `exp/ppocr-boxes` — задачи B/C (2026-12-24, коммит `343a748`)

- **B1 (словарь).** В `WATERMARK_TOKENS` добавлены `漫书`, `漫書`: без них
  `包子漫书` классифицировался как реплика. Тесты:
  `test_watermark_variants_seen_in_ch69`, `test_dialogue_with_man_is_not_a_watermark`.
- **B2 (светлые водяные знаки).** `scripts/experiments/watermark_mask_probe.py::
  light_watermark_mask`: порог `max(10, 2·ring_std)` вместо фиксированных 55, только
  мелкие компоненты без касания границы, отказ при `ring_std > 25`, маске < 0.2%
  или > 25%. Замер по 23 боксам: 15 масок, все проходят `restore`, 0 пересечений с
  контуром; спасает ровно те водяные знаки, где падал фиксированный порог
  (`最新免费漫画` ×2, `包子漫書`), и отказывает на шумных кольцах (46–70).
  Это **не** глобальное снижение порога — путь включается только для `kind == watermark`.
- **Новая защита `unsafe_watermark_context`:** для водяного знака маска ≤ 15%
  бокса и `ring_std` ≤ 25. Случай p59 (`包子漫书` поверх рисунка: маска 29%,
  `ring_std` 46, средняя яркость 130→105) теперь честно отклонён — это и есть
  проверка «не появилось ли новых ошибок удаления», о которой просило ревью.
- **Итог ch69 (91 страница, та же база):** 19 кандидатов → 15 принято (3 водяных
  знака стираются сейчас, 12 реплик ждут перевода), 1 `mask_failed`, 2
  `restore_rejected`, 1 `unsafe_watermark_context`, 4 дубля, 0 пересечений с контуром.
  **Отгружаемый `leftover`: 311 → 295** (−16 иероглифов, только водяные знаки);
  симуляция 243 остаётся помеченной как метрика, не продукт. QA `clean`,
  0 изменений вне боксов, 0 изменений в наших переведённых регионах.
- **Все 6 критериев приёмки выполнены**, но вливания нет: 12 реплик без перевода
  (квота Gemini `429`) и не сделана визуальная приёмка человеком.
- Тесты: 98, все зелёные. Отчёт — `docs/EXPERIMENT_PPOCR_BOXES.md`.

## ИСПРАВЛЕНИЕ результата `exp/ppocr-boxes` (2026-12-24, коммит `89a266d`)

- **Число «311 → 295» отозвано.** Оно опиралось на прокси «пиксели изменились».
  Визуальная проверка кропов и независимый OCR показали: после клина водяной знак
  **читается** (p12: 0.73 → 0.85, p32: 0.84 → 0.84, p65: CJK на месте).
  Клин оставляет размазанный «призрак» и местами делает текст контрастнее.
- **Новый критерий «удалено»:** независимый OCR не находит CJK, центр которого
  попадает в бокс, **на полной странице** (по кропу нельзя: тонкие водяные знаки
  ниже минимума детектора и дают ложное «удалено»). Одна и та же проверка для
  baseline/proposed/simulated; на baseline она воспроизводит исходные 72
  иероглифа — это самопроверка метода.
- **Итог ch69:** 12 принято (все — реплики, ждут перевода), 3 `erase_ineffective`,
  1 `unsafe_watermark_context`, 1 `mask_failed`, 2 `restore_rejected`, 4 дубля,
  0 пересечений с контуром. **Отгружаемый leftover 311 → 311**, симуляция 265
  (только метрика). Приёмка: 5 из 6, критерий `leftover` **не выполнен**.
- **Что остаётся верным:** PP-OCR как источник геометрии (12 реплик проходят
  `glyph_mask` без повреждений), словарь `漫书`/`漫書`, защита
  `unsafe_watermark_context` (поймала p59). Пороги 15% / `ring_std` 25 —
  экспериментальные, проверять на ch70.
- **Стирание светлых водяных знаков не решено:** ни inpaint, ни плоская заливка.
  Нужен другой метод (маска по тёмному ядру штриха + заливка с запасом, либо
  модель восстановления). Понижать общий порог нельзя — проверено ранее.
- Инвентарь переводов ch69 сходится точно: 205 = 175 ok + 21 `quota_exhausted`
  + 2 `rejected` + 7 `watermark`, источников без записи — 0.
- Тесты: 99, все зелёные. Отчёт: `docs/EXPERIMENT_PPOCR_BOXES.md`.

## Chapter 69 translation completion — заблокировано квотой (2026-12-24, `b68d310`)

- **Один контролируемый запрос:** `429 RESOURCE_EXHAUSTED`, заголовка `Retry-After`
  нет. Цикл повторов не запускался. Статус зафиксирован в
  `workspace/exp/chapter69_translation_status.json` (HEAD, инвентарь, 12 новых строк
  с координатами, результат пробы).
- **Инвентарь ch69:** 205 = 175 `ok` + 21 `quota_exhausted` + 2 `rejected` +
  7 `watermark`; непустых переводов 175; источников без записи — 0.
- **12 реплик PP-OCR** (стр. 7, 12, 19, 21, 48×2, 50, 52×2, 54, 60, 61) приняты
  геометрией и маской, но **не переведены** — они вне нашего OCR, поэтому в
  `translations/chapter-069.json` их нет.
- **Надёжность клиента добавлена без API:** `Retry-After` учитывается (и
  ограничивается `max_wait`), backoff с jitter, `concurrency > 1` явно запрещён
  (ValueError), `retry_translations` сохраняет прогресс после каждого чанка,
  повторный запуск не перезапрашивает успешные строки, `Outcome` отдаёт
  `attempts` и `waited`.
- **Не тронуто:** 175 успешных переводов, 7 водяных знаков, 2 `rejected`
  (причины не устранены), пороги watermark, глава 70, ветка `translate-manga`.
- **Leftover не изменился:** 311 → 311. Без переводов стирание запрещено
  (атомарность), поэтому отгружаемого улучшения нет.
- Тесты: 106, все зелёные. Push не делался.

## Корпус глав: инвентарь и блокеры перевода (2026-12-24, `10223ef`)

- **183 главы, 16 291 страница.** `workspace/audits/CHAPTER_INVENTORY.json`:
  12 `rendered`, 10 `needs_translation`, 161 `not_rendered`. Переводы по корпусу:
  `ok` 609, `quota_exhausted` 21, `rejected` 2, `watermark` 7, `legacy_cache` 2 622.
- **Три проверенных блокера перевода:** Gemini free tier — `429 RESOURCE_EXHAUSTED`
  (в окружении доступен только алиас `gemini-flash-lite-latest`; остальные модели
  отдают `404`, отдельной квоты нет); OpenRouter — `402 Insufficient credits`
  (ключ сообщает остаток 99.8, но кредиты не куплены); Argos офлайн — падение в
  `stanza`/`torch.load` (torch 2.6 vs старый чекпоинт), обход не делал.
- **Готово к моменту доступа:** `Translator(provider="gemini"|"openrouter")` +
  `OpenRouterTransport` и нормализация ответа; `retry_translations.py` (только
  временные неудачи, прогресс по чанкам, идемпотентность); `chapter_batch.py`
  (`--inventory/--ocr/--translate/--render/--audit`); `draw_russian()` в
  эксперименте завершает цепочку «клин → контраст → текст → проверка».
- **Идёт OCR-проход** по главам 91–110 и 111–140 (≈4 500 страниц): единственная
  часть, не требующая провайдера. На старте OCR был у 23 глав.
- **Статус перевода всех глав: не выполнен**, причина внешняя. Команды для
  завершения — в `docs/CHAPTER_PIPELINE_STATUS.md`.
- Тесты: 113, все зелёные. Push не делался.

## Офлайн-перевод (draft) и прогон 69–100 (2026-12-24, `a2c3915`)

- **Облачные провайдеры закрыты** (Gemini `429`, OpenRouter `402`), поэтому добавлен
  явный офлайн-провайдер **`argos`**: `scripts/offline_mt.py` работает с
  CTranslate2-моделями Argos напрямую (zh→en→ru), **без** stanza и без
  `torch.load` — обходить `weights_only` не стали. Каждая строка помечается
  `provider: argos`, `quality: draft` в `translations/*.diagnostics.json`.
- **Черновик ≠ финал:** 175 LLM-строк главы 69 не перезаписываются; офлайн только
  добивает пропуски. В отчётах draft отделяется от LLM.
- **Прогон:** 32 главы (69–100), 2 956 страниц, QA `clean` во всех,
  `changed_outside_allowed = 0`. Остаток 10 221 иероглифа — объяснимые отказы
  (текстуры, обрезанные глифы), а не «неизвестно что».
- **Глава 69 доведена:** 205 `ok` (175 LLM + 21 quota + 9 PP-OCR), 84 региона с
  русским, leftover 239 при 66 ложных срабатываниях OCR; двухдвижковый замер
  эксперимента: **311 → 275**, 12 реплик PP-OCR отрисованы, все 6 критериев
  структурной приёмки выполнены (качество перевода — draft).
- **Идемпотентность проверена:** повторный `--translate` → `nothing_to_do` (mtime не
  меняется), повторный `--render` → побайтово тот же PNG.
- **Инвентарь объяснён:** `rendered=12` было следствием отсутствия переводов, а не
  OCR. Сейчас: 26 `rendered`, 6 `needs_translation` (validator rejects), 151
  `not_rendered` (101+; OCR-проход идёт, ~103/183).
- **Не тронуто:** `translate-manga`, пороги watermark, глава 70+ как приёмка.
  Команды и ограничения — `docs/CHAPTER_PIPELINE_STATUS.md`. Тесты: 113.
