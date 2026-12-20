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
npm test                 # vitest, 422 теста (58 файлов)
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

## Rust performance pass (2026-12-17, `main` после v1.5.0)

- Проведён аудит 21 Rust-модуля (~15 900 строк без `tests.rs`). Переписаны горячие пути,
  холодные/сетевые модули оставлены без изменений. Подробности и таблица
  модулей — `docs/RUST_PERFORMANCE_REVIEW.md`.
- `with_doc`: при побайтном совпадении `clean`/`original` (свежая глава)
  страничная операция выполняется один раз и результат клонируется.
- `pages.rs`: `build_strip`, `crop_page`, `delete_page_region` пишут буфер
  одним проходом без предварительной заливки белым; `split_page` режет прямо
  из ленты; `split_page_line` — целочисленный cross с шагом.
- `util.rs`: `blit` построчный; новый `rgba_region` (RGB→RGBA) используют
  тайлы, экспорт и PSD.
- `exporter.rs`: PNG `Fast + Up`; `export_pages` параллельный (`rayon` +
  `map_init(FontCache::new)`); `find_cuts` по сырым строкам.
- `state.rs`: before/after снимки кодируются параллельно (порог 80 MP);
  одинаковые `Arc`-буферы слоёв декодируются один раз, разные — параллельно
  (порог 48 МБ).
- `project.rs`: clean PNG и original JPEG кодируются параллельно.
- `ocr.rs`: один серый вариант, без clone бинаризации; `psd.rs`: планарные
  каналы без `get_pixel`; `stitcher.rs`: ключи сортировки считаются один раз.
- Замеры 20 стр. 800×24000 (release, медиана 3): end-to-end `crop_page`
  435→247 мс, undo 346→216 мс, экспорт PNG 949→120 мс, тайлы 6,7→1,2 мс,
  `crop_page` 42→31 мс, split 48→33 мс; peak RSS 410→426 МБ.
- 82 стр. 800×98400 (78 MP): end-to-end 1,06 с, экспорт PNG 0,43 с,
  peak RSS 1,64 ГБ.
- Тесты: Rust 251 + 32 ignored, clippy 0, fmt PASS. Frontend не менялся.

## Rust performance pass 2 (2026-12-18, `main` после v1.5.0)

- Второй проход по оставшимся горячим путям. Подробности — в
  `docs/RUST_PERFORMANCE_REVIEW.md`, раздел «Второй проход».
- Экспорт: `export_chapter`, срезы `export_chapter_v2` и `export_mobile`
  параллельны (`map_init(FontCache::new)`); мобильный экспорт больше не клонирует
  каждый item ради сдвига `y`; PSD-страницы экспортируются параллельно;
  CBZ/ZIP — `CompressionMethod::Stored` (JPEG/PNG уже сжаты).
- Инструменты: `brush_stroke`/`stamp_stroke` клиппируются по маске один раз и
  пишут в raw-буфер; `fill_flood` — `Vec<u8>`/`Vec<u32>`; `inpaint_patch`
  итерирует только неизвестные пиксели; `text_mask` — два 1-D прохода;
  `flatten_uniform_background` — raw.
- `render.rs`: `blend_layer` построчный raw, `rotate_rgba` — raw RGBA.
- `pages.rs`: вертикальный `merge_pages` через span'ы; диапазоны миниатюр
  считаются один раз.
- `project.rs`: `load_project` декодирует оба слоя параллельно.
- `psd.rs`: видимые слои заимствуются через `Cow`, без клона.
- Замеры 20 стр. (release): JPEG-срезы 5 354→2 106 мс, mobile 5 522→2 329 мс,
  миниатюры 23,1→20,4 мс; PSD 20 стр. 151 мс, merge 28,9 мс,
  save_project 633 мс, load_project 239 мс.
- Тесты: Rust 252 + 32 ignored, clippy 0, fmt PASS. Frontend не менялся.

## Rust verification & similar projects (2026-12-18)

- Проверка рискованных мест из аудита. Добавлены тесты: граница inpainting с
  известной областью, поворот 90/180/45, порядок ошибок `load_project`,
  PSD-заимствование (`Cow`), Stored-CBZ.
- Тесты поворота нашли два реальных дефекта в `render::rotate_rgba`:
  `ceil()` от `cos(90°)` добавлял лишнюю строку/колонку, а `sx >= width - 1.0`
  отбрасывал правый/нижний край. Исправлено (`SIZE_EPSILON`, клиппинг сэмплов).
- `FontCache` делит одну `fontdb::Database` через `OnceLock<Arc<…>>`: загрузка
  системных шрифтов больше не повторяется на каждом rayon-потоке.
- CBZ/Stored проверен юнит-тестом и Python `zipfile` (`compress_type=0`,
  `testzip() == None`). Вложенного rayon в параллельных срезах/PSD нет.
- `load_project` сохраняет приоритет ошибки `clean.png`; тесты фиксируют оба
  порядка.
- `stitcher` собирает ленту одним непрерывным буфером; `installed_languages`
  больше не клонирует список; добавлены тесты `text_mask` (эквивалентность
  наивной дилатации) и merge страниц разной высоты.
- Тесты: Rust 262 + 32 ignored, clippy 0, fmt PASS; frontend 422 + build PASS.
- Сравнение с BallonsTranslator, manga-image-translator, ImageTrans, Manga
  Translator и **Koharu 0.125.0** — `docs/SIMILAR_PROJECTS_AND_GAPS.md` и
  `docs/KOHARU_0_125_0_REVIEW.md` (лицензия MIT/Apache-2.0, инструменты,
  типографика, selective pipeline, backlog K-01…K-10).

## v1.5.1 (released 2026-12-18)

- Релизный коммит `c27ff47`, тег `v1.5.1`,
  https://github.com/Pavel1778/translate-manga/releases/tag/v1.5.1
  (Linux-only: DEB, AppImage, SHA256SUMS, RELEASE_NOTES, KNOWN_LIMITATIONS).
- Артефакты: DEB 6 463 834 Б (`efb6c18e…0785a`), AppImage 87 505 400 Б
  (`d9d8d4a0…87ac3`); `sha256sum -c` локально — OK.
- Исправления: CROP-FULLPAGE-01, два бага `rotate_rgba` (лишняя строка/колонка,
  потеря края), crop-маппинг.
- Ускорения: два perf-прохода (страничные операции, тайлы, экспорт, история,
  save/load, stitcher, cleaner/render, CBZ Stored).
- Проверка: Rust 262 + 32 ignored, frontend 422, clippy 0, fmt PASS;
  CBZ прочитан `file`, `unzip -t`, `7z t`, `bsdtar`, `zipinfo`, Python
  `zipfile`; AppImage запущен под Xvfb, окно и глава открылись.
- Frontend 422: 333 было у v1.4.9; v1.5.0 уже 415/57, плюс тесты crop-фикса.
- Известные ограничения: Linux-only, peak RSS ~1,6 ГБ/78 MP, undo ~213 мс/19 MP,
  OCR главы последовательный, JPEG-срезы в энкодере, PSD только экспорт.
- 1.5.2 backlog (порядок): K-05 selective pipeline + headless, K-01 Magic Wand,
  параллельный OCR по страницам, K-03/K-04 типографика, K-06/K-07 PDF/WebP,
  K-02 Rotate View. Детали — `docs/KOHARU_0_125_0_REVIEW.md`.

## Pipeline + Magic Wand (2026-12-19)

- `src/pipeline` + `tmanga` CLI: TOML job, DAG-валидация, стадии
  `stitch/detect/ocr/translate/mask/inpaint/typeset/export`; GUI «Файл →
  Запустить pipeline…» и команды `pipeline_*` вызывают тот же `Pipeline::run`.
  Документация — `docs/PIPELINE.md`.
- `cleaner::magic_wand` + `Mask` (tolerance, contiguous/global); CLI-стадия
  `mask`; antialias — K-01b.
- Тесты: pipeline (парсинг/DAG/golden/dry-run/CLI-коды), Magic Wand (5),
  Rust 287 + 35 ignored; clippy 0; fmt PASS. Magic Wand 800×24000:
  30,9 мс (global) / 171,7 мс (contiguous, scanline).
- `range = [start, end]` в job (top-level, 1-based включительно) сужает
  список страниц, отсортированный естественно (`page2` < `page10`, при равных
  именах — по полному пути), до окна; `0`, `start > end`, `end` за списком —
  ошибка конфига. Применяется в `runner::prepare` через
  `config::apply_range`, нумерация выхода начинается с `001`.
- OCR в pipeline уже параллельный при `parallel = true` (`par_iter` по
  страницам или блокам внутри стадии).
- GUI-OCR главы тоже параллельный: `ocr::run_chapter_ocr` (окна
  `min(threads, 8)`, кроп под локом на окно, отмена на границе страницы и окна,
  прогресс в порядке страниц). Tesseract запускается с
  `OMP_THREAD_LIMIT=1`/`OMP_NUM_THREADS=1` — без этого параллельные процессы
  замедляются до 20× (4 процесса: 11,3 с → 0,20 с). Реальная проверка
  `real_chapter_ocr_parallel_matches_sequential` (`ZPS_OCR_FIXTURES=1`,
  24 фикстуры): результат совпадает с последовательным, 32,5 с → 12,4 с на
  4 vCPU (2,6×; потолок железа — те же 4 процесса tesseract дают 2,5×).
