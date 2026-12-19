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
npm test                 # vitest, 238 тестов (33 файла)
npm run build            # tsc --noEmit && vite build
npx tsc --noEmit

# rust (toolchain ставится в ~/.cargo, PATH)
export PATH="/workspace/.toolchain/cargo/bin:$PATH"
export RUSTUP_HOME=/workspace/.toolchain/rustup
export CARGO_HOME=/workspace/.toolchain/cargo
cd src-tauri
CARGO_TARGET_DIR=/tmp/target cargo fmt --check
CARGO_TARGET_DIR=/tmp/target cargo check --locked
CARGO_TARGET_DIR=/tmp/target cargo test --locked   # 133 passed, 9 ignored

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
записи снимка истории, undo, тайлов и миниатюр. Цифры для отчёта — в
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
- Windows-установщик 1.2.1 собирается в контейнере:
  `npx tauri build --runner cargo-xwin --target x86_64-pc-windows-msvc --bundles nsis`
  (нужны `cargo-xwin`, `clang`, `lld`, `makensis`). Runtime на реальной Windows
  NOT TESTED. Подпись не настроена.
- FUSE-запуск AppImage в контейнере недоступен (нет `/dev/fuse`), поэтому
  `tauri build --bundles appimage` падает на linuxdeploy. Обход —
  `scripts/package_appimage_container.sh` (распаковывает linuxdeploy/appimagetool
  и запускает их напрямую с `APPIMAGE_EXTRACT_AND_RUN=1`). Готовый AppImage
  ~106 МБ: в git не кладётся (лимит 100 МБ), заливается как release asset.

## v1.3.2 (released, `main`)

- Ветка `feature/v1.3.2-development` влита в `main` merge-коммитом `fd9d77f`;
  сохранены и линия 1.3.1, и инфраструктура OpenHands из `main`.
- Импорт ZIP/CBZ — `src-tauri/src/archive.rs` + команда `open_archive`.
  UI: «Файл → Импорт ZIP/CBZ…», `Ctrl+Shift+I`, кнопка на стартовом экране,
  аргумент командной строки.
- Лимиты архива: 512 МБ файл, 64 МБ запись, 512 МБ суммарно, 4096 записей,
  1000 страниц; запрещены traversal/абсолютные пути/Windows-разделители/
  буква диска/симлинки/дубликаты/зарезервированные имена Windows/ADS.
  Распаковка только в `zps-import-*` с правами 0700, удаляется через `Drop`.
- Zip-bomb защита `.argosmodel` — `offline_mt.rs` (`InstallLimits`,
  `StagingGuard`).
- Активная страница синхронизируется с viewport (`lib/pageViewport.ts`) —
  Home/End/PageUp/PageDown больше не оставляют OCR/Crop на старой странице.
- `shortcutFor()` игнорирует Alt/AltGr, чтобы `Ctrl+Alt+I` не открывал импорт.
- Тесты: frontend 287, Rust 177 + 11 ignored; реально пройдены OCR 82 стр.,
  OCR 5 языков, экспорт 6 форматов, save/open 800×41240, offline pivot zh→ru.
- clippy 24 → 6 (`too_many_arguments`); `verify_release.py --config-only` 15/15.
- Артефакты: `releases/1.3.2/*.deb` (в git), AppImage ~93 МБ (в git не
  кладётся, правило `releases/*/*.AppImage`). SHA256SUMS проверен.
- GUI: DEB и AppImage запущены под Xvfb с ZIP-архивом; проверены ZIP-импорт,
  End/Home, Split View; скриншоты в `docs/acceptance-v1.3.2/`.
- Windows: CI `windows-latest` собирает и проходит тесты (176 PASS, 11 ignored)
  с `RUSTFLAGS=-C target-feature=+crt-static`; GUI/NSIS не проверялись.
- Релиз: tag `v1.3.2` → `93d9504`,
  https://github.com/Pavel1778/translate-manga/releases/tag/v1.3.2 (Linux-only,
  DEB + AppImage + SHA256SUMS, скачанные файлы проверены).
- Ветки `feature/v1.3.2-development`, `fix/ux-ocr-offline-1.3.1`,
  `fix/openhands-mcp-environment` удалены после интеграции; осталась `main`.
- Не проверено: Windows GUI, AI LLM с ключом, вертикальный CJK отдельно,
  качество pivot на длинных текстах, updater signing, полный GUI-регресс.

## v1.4.0 (2026-12-11, `main`)

- Тег `v1.3.2` и его релиз не перезаписывались; следующий релиз — **1.4.0**.
- OCR: `parse_tsv` склеивает CJK без пробелов (`join_line_words`); вертикальный
  CJK — `jpn_vert`/`chi_sim_vert`/`chi_tra_vert`/`kor_vert` + PSM 5 для высоких
  областей. Выбор прохода — `weighted_score` по непустым символам с весом
  уверенности. Реальный ignored-тест: `ocr_region_reads_vertical_japanese`
  (фикстура `src-tauri/tests/fixtures/ocr/vertical_japanese.png`).
- Переводчик: `chunk_text_with_breaks` + `join_translations` сохраняют абзацы;
  `translate_chunk` повторяет 429/5xx/сеть до 3 раз; `clean_sentencepiece`
  убирает `▁`. Тесты — `src-tauri/src/tests.rs` (`serve_sequence`) и `mt.rs`.
- Целевой язык AI-перевода: `AI_TARGET_LANGUAGES` в `lib/mt.ts`,
  `AppSettings.targetLanguage` (версия настроек 4), выбор в «Настройках ИИ»,
  в `App.tsx` читается через `targetLanguageRef`.
- `MenuBar` берёт версию из `getVersion()`, не хардкодит.
- Clippy: 0 warnings; для геометрических API и Tauri-команд стоят
  `#[allow(clippy::too_many_arguments)]`.
- Тесты: frontend 294, Rust 193 + 12 ignored.
- `openhands-disk-guard/` — отдельный Python-проект (26 тестов). В песочнице
  нет systemd/cron, поэтому `install.sh` ставит sandbox-only daemon; статус
  `INSTALLED — SANDBOX ONLY`. Подробности — `docs/DISK_GUARD.md`.
- В песочнице для сборки нужны `cmake`, `clang`, `libclang-dev` (ct2rs), а
  также вертикальные пакеты Tesseract.

## v1.4.1 (2026-12-12, `main`)

- Интеграция v1.4.0 + восстановленных изменений v1.3.3. Ветка
  `feature/v1.4.1-integration`; теги `v1.3.2`/`v1.4.0` не перезаписывались.
- Ветка v1.3.3 (`feature/v1.3.3-functional-completion`, коммиты
  `eaa9694`/`05ab3e2`/`aba4ab8`) отсутствует в GitHub/локально/bundle —
  поведение восстановлено на v1.4.0 (`0d76efc`). См. `docs/INTEGRATION_V1.4.1.md`.
- UI: `changeTool("ocr")` открывает панель OCR; `insertItemAndEdit` открывает
  inline-редактор без записи истории до commit, Escape откатывает объект и
  translations/OCR/groups. История вставки — одна запись на commit.
- Dirty-флаг: `savedStateRef` + `lib/dirty.ts::isDirtyAfterHistory`; на open/save
  фиксируется индекс истории и JSON-подпись items/groups/ocr/translations/
  layers/glossary/versions/meta.
- OCR: `weighted_score` = непустые символы × (confidence/100 + 0.2). Фикстуры
  `vertical_japanese.png` и `vertical_chinese.png`; ignored-тесты вертикального
  OCR. Реальные ignored-тесты `real_gemini_translation` (PASS,
  `gemini-3.5-flash-lite`) и `real_openrouter_translation` (402 skip).
- Тесты: frontend 298, Rust 193 + 15 ignored; Windows CI 192 + 15; Clippy 0.
- Агент №2 не опубликовал ветку/PR; функциональный аудит выполнен агентом №1.
  Handoff — `docs/AGENT_HANDOFF_V1.4.1.md`.
- Артефакты 1.4.1: DEB 6 244 182 Б, AppImage 87 312 888 Б; SHA256 в
  `releases/1.4.1/SHA256SUMS.txt`.

## v1.4.2 (2026-12-12, `feature/v1.4.2-functional-quality`)

- Функциональный аудит OCR/перевода. OCR: adaptive preprocessing
  (percentile contrast, Otsu binary, invert, 2x upscale), выбор варианта по
  `chars × (confidence/100 + 0.2)`. Page OCR: PSM 11 для чистых страниц,
  11/6/4/3 для шумных, `chars × confidence³`; `filter_page_noise`
  (<45 % conf / word-quality).
- OCR UI: «В регионы» (`lib/ocrRegions.ts::upsertOcrRegion`) сохраняет
  page-linked регион; повторное распознавание того же прямоугольника
  обновляет; confirm при перезаписи правок.
- Offline MT: одна кнопка zh→en + en→ru; абзацы через `\n\n`;
  `DEFAULT_CT2_CONFIG` и `shared_vocabulary.txt` для старых Argos (ja_en 1.1);
  ZIP-каталоги пропускаются (`entry.is_dir()`).
- LibreTranslate: публичный endpoint без ключа сразу объясняет офлайн-путь.
- Реальные тесты: `real_chapter_region_ocr_*`, `real_chapter_page_ocr_*`,
  `inverted_chinese_fixture_is_read`, `offline_mt_real_translates_ja_to_ru_*`,
  `offline_mt_real_preserves_paragraphs`, `offline_mt_real_installs_old_argos_package`.
- Тесты: frontend 306, Rust 201 + 23 ignored; Clippy 0.
- Ограничение: Tesseract путает часть декоративных глифов (画→书/另);
  внешний OCR-движок не интегрирован.

## v1.4.3 (2026-12-12, `feature/v1.4.3-ocr-quality`)

- Главный дефект был не в preprocessing: традиционный `畫` читался упрощённой
  моделью (`chi_sim`). Добавлен `chi_auto`: `chi_sim` первым, `chi_tra` — только
  при выигрыше 8+ пунктов confidence (90+ у упрощённого — сразу принять).
  Отсутствующий `chi_tra` отфильтровывается. Тесты:
  `script_picker_keeps_confident_simplified`,
  `real_chapter_region_ocr_title_line` (chi_tra 93.3 vs chi_sim 83.3),
  credits-тесты проверяют, что упрощённое остаётся упрощённым.
- `docs/acceptance-v1.4.3/ocr-benchmark` — 4 кропа с эталонами;
  `scripts/ocr_benchmark.py` считает CER для sim/tra/auto/auto+prep и опционально
  RapidOCR. Результат: title CER 1.107→0.393, bubble 0.167, credits 0.000.
- RapidOCR (`rapidocr-onnxruntime`) проверен и **не** интегрирован: теряет `畫`,
  нет вертикального JP, +100 МБ/ONNX.
- Multi-region: `CanvasStage` рисует OCR-рамки, выбранная тянется и меняет
  размер (отдельный `ocrTransformerRef`), `moveRegion` клампит к странице.
  В `OcrPanel` у рамки есть «Распознать»/«Удалить». Перемещение рамки не пишет
  историю (dirty только) — известное ограничение.
- Экспорт PNG/CBZ: `export_writes_png_and_cbz_with_ordered_pages`.
- `page_ops_bench` теперь меряет экспорт PNG. 20/50/100 стр.: импорт
  153/364/704 мс, экспорт 344/881/1702 мс, RSS 196/442/790 МБ.
- Офлайн-перевод проверен реальными Argos (zh_en 1.9, en_ru 1.9, ja_en 1.1):
  `ZPS_MT_MODELS=<dir>` кладёт модели в `<dir>/mt-models`.
- GUI: релизный бинарь встраивает `dist/`, поэтому перед `cargo build --release`
  обязателен `npm run build`, иначе в приложении старый фронтенд.
- Тесты: frontend 313, Rust 206 + 26 ignored, Clippy 0, config 15/15.

## v1.4.4 (2026-12-12, follow-up к опубликованному 1.4.3)

- Параллельная линия опубликовала v1.4.3 (`d920394`, тег `v1.4.3` → `7b02bcc`)
  до завершения этого прохода. Тег/релиз не перезаписывались; наши
  исправления — 1.4.4. Ветка слита с `origin/main` (merge `762ae87`), код
  v1.4.3 (multi-region, `chi_auto`, glossary, PR #9) сохранён.
- `dirtyAfterEdit` — commit без правок не делает документ грязным.
- OCR: `text_quality_ratio` считает CJK-глифы (раньше валидный вертикальный
  текст с conf<60 отбрасывался); page OCR использует `_vert` PSM 5 и сравнивает
  вертикальный/горизонтальный проходы; `attempt_score` даёт вертикали ×1.1.
- Offline MT: `OFFLINE_CHUNK_CHARS = 400`, длинный абзац режется по
  предложениям; glossary/абзацы v1.4.3 сохранены.
- TranslatorPanel: `py-0` — WebKitGTK обрезал строку.
- Тесты: frontend 316; Rust 211 + 29 ignored; Clippy 0. Реальные: вертикальный
  OCR 4 ignored, glossary/длинный диалог/584 симв. offline MT.
- GUI (Xvfb): OCR, Escape→«Сохранено», commit→Undo, offline MT, Split View,
  фигура. Скриншоты — `docs/acceptance-v1.4.4/`.
- Открыто: отмена backend offline-перевода (1.4.4-09), Windows GUI/NSIS
  (1.4.4-10).
- Релиз 1.4.4: релизный коммит `main` `fe39751` (docs дальше), тег `v1.4.4` → `635a87e` → `fe39751`,
  https://github.com/Pavel1778/translate-manga/releases/tag/v1.4.4 (DEB,
  AppImage, SHA256SUMS, KNOWN_LIMITATIONS; скачанные ассеты проверены).
  CI `main` run 49020087829 — success.

## v1.4.5 (2026-12-12, full audit)

- Ветка `feature/v1.4.5-full-audit`, база `20cbc96` (v1.4.4); backup bundle
  `/workspace/backups/translate-manga-pre-v1.4.5.bundle`.
- OCR-рамки: `updateRegion`/`moveRegion`/`deleteRegion` идут через
  `commitContent` (beforeOcr/afterOcr), текст coalescing `ocr:<id>:text`;
  batch recognition — одна запись и частичные результаты.
- Offline MT: `cancel()`/`reset_cancel()` (`AtomicBool`), команда
  `offline_mt_cancel`, проверки между чанками и этапами pivot,
  `OFFLINE_CHUNK_CHARS = 120`. Real cancel test ~8,5 с.
- MT-ключи: `ai_key_set/delete/status` с id `mt-<provider>`, миграция
  `zps-mt-key-*`; backend читает keyring при пустом `apiKey`.
- Export: `create_new` для всех файлов; GUI отклоняет непустую папку
  (`export_directory_is_empty`).
- Offline MT IPC: `validate_language_code`, `validate_download_url`,
  `MAX_TRANSLATE_CHARS=500000`.
- `project.rs`: `original_hash` + reuse original.jpg; старый manifest грузится.
- Autosave error → toast; AI 402 → понятное сообщение; redaction test.
- Тесты: frontend 317; Rust 221 + 30 ignored; Clippy 0. Real: export 6
  форматов 159,7 с, save/open 24,8/12,4 с, offline cancel 8,47 с.
- GUI (Xvfb): OCR, 2 рамки, move+Ctrl+Z, save/reopen, GUI export 12 JPEG+ZIP.
  Скриншоты — `docs/acceptance-v1.4.5/`.
- Открыто: dirty-after-open (OPEN/NOT_TESTED), batch GUI (PARTIAL),
  Windows GUI/NSIS и IME (BLOCKED), updater signing (BLOCKED).
- Релиз 1.4.5: `main` `519a685`, тег `v1.4.5` → `62c6e94` → `519a685`,
  https://github.com/Pavel1778/translate-manga/releases/tag/v1.4.5 (DEB,
  AppImage, SHA256SUMS, KNOWN_LIMITATIONS; скачанные ассеты проверены).
  CI `main` run 49033709919 — success.

## v1.4.5 verification addendum (2026-12-12, `verify/v1.4.5-coverage`)

- Параллельная линия опубликовала v1.4.5 (Undo OCR-рамок, защита экспорта,
  отмена offline-перевода) до завершения этого прохода. Тег/релиз v1.4.5 **не**
  перезаписывались; наш дублирующий релиз не публиковался.
- Поверх опубликованного `main` добавлены только проверки и покрытие:
  `src/lib/textUnicode.test.ts`, обводочная подпись в
  `src-tauri/tests/fixtures/ocr` + ignored-тест, `scripts/ocr_benchmark.py` и
  `docs/acceptance-v1.4.5/OCR_BENCHMARK.md`, GUI-скриншоты
  `docs/acceptance-v1.4.5/v145_*.png`, раздел 1.4.5-Vxx в реестре.
- Замеры на опубликованном v1.4.5: импорт 157/370/708 мс, экспорт PNG
  358/852/1731 мс, RSS 203/442/807 МБ; OCR 20 стр. 19.2 с.
- Тесты: frontend 321, Rust 221 + 31 ignored, Clippy 0, config 15/15.
- Урок: перед релизом всегда `git fetch origin` и сверять теги/релизы; при
  коллизии не перезаписывать опубликованное, а добавлять проверки поверх.


## v1.4.6 (2026-12-12, independent audit)

- База: v1.4.5 (`519a685`) + coverage addendum (`3e0f8cb`); ветка
  `feature/v1.4.6-full-audit`, backup
  `/workspace/backups/translate-manga-pre-v1.4.6.bundle`.
- Coalescing history: `CoalesceMark.index`, слияние только при совпадении
  `history.index`; `markSaved`/open сбрасывают mark.
- `save_project`: clean.png меняется после кодирования original.jpg; manifest
  последним. `project.json` ≤64 МБ. Export scale clamp 0.1–4.0.
- Offline MT glossary: 1000 терминов / 200 символов.
- Тесты: frontend 322; Rust 224 + 31 ignored; Clippy 0. Real: OCR CER,
  offline MT 7 PASS, export 6 форматов 159,6 с, save/open 24,8/12,6 с.
- Открыто: dirty-after-open, batch GUI, Windows GUI/NSIS, IME, outlined `抬头`,
  updater signing, cargo audit.
- Релиз 1.4.6: `main` `9438937`, тег `v1.4.6` → `f4b53c0` → `9438937`,
  https://github.com/Pavel1778/translate-manga/releases/tag/v1.4.6
  (DEB, AppImage, SHA256SUMS, KNOWN_LIMITATIONS; скачанные ассеты проверены).
  CI run 49043497202 — success.

## v1.4.7 (2026-12-13, `feature/v1.4.7-ocr-platform-quality`)

- OCR scoring: `weighted_score` считает только alphanumeric/CJK глифы и
  умножает на долю реальных глифов; пунктуация больше не увеличивает score.
  Тест `weighted_score_does_not_reward_punctuation_clutter`.
- `chi_auto`: если число CJK-глифов у sim/tra совпадает и упрощённое чтение
  conf ≥ 50 (≥2 глифа), скрипт не меняется. Исправляет `中国文字`→`中國文字`;
  тест `ocr_region_reads_vertical_chinese_auto_stays_simplified`.
- Безопасность: direct `zip` 2.6.1 → 9.9.0 (`entry.name()` теперь
  `Result<Cow<str>>`), `serde_json` → 1.0.157; `cargo audit` 0 vulnerabilities.
- IME: реально проверены IBus Pinyin/Hangul/Mozc под Xvfb. Hangul требует
  режим Hangul (`xdotool key Hangul`), Mozc — `Zenkaku_Hankaku`; Pinyin
  активируется сразу. Скриншоты — `docs/acceptance-v1.4.7/v146_ime_*`.
- Windows: `.github/workflows/windows-installer.yml` собирает NSIS на
  `windows-latest`, проверяет артефакт и делает silent install/uninstall.
  GUI acceptance всё ещё BLOCKED (нет KVM/desktop).
- Стресс 20/50/82/100: импорт 146/354/578/708 мс, экспорт PNG
  337/855/1353/1708 мс, RSS 203/452/682/807 МБ; OCR 20 стр. 18.4 с.
- Тесты: frontend 322, Rust 225 + 32 ignored, offline MT 8, Clippy 0,
  config 15/15; real export 82 стр. 6 форматов PASS.

## v1.4.8 (2026-12-13, `feature/v1.4.8-ocr-quality`)

- Главный дефект `抬头`: не порог confidence, а выбор кандидатов. Original
  `chi_sim_vert` читал `7\n抬头` (у `7` conf 0); 2× upscale придумывал
  `襄记/把六` и выигрывал; horizontal резал колонку.
- Исправление: в `parse_tsv` удаляются zero-confidence однобуквенные **не-CJK**
  слова при наличии CJK (одиночный `国` сохраняется); для узких высоких колонок
  (≤120×320) `recognize_region` запускает только vertical-модель и только
  original/contrast. `ocr_region_reads_outlined_caption` теперь требует `抬头`.
- Benchmark 11 случаев: `抬头` CER 0.500→0.000; title 0.393, bubble 0.167,
  credits 0.000, vertical CN/JP 0.000, CN/JP/KR 0.000, RU 0.158, EN 0.038.
- GUI: рамка на стр. 004 дала `抬\n头`, conf 57 %, 1515 мс
  (`docs/acceptance-v1.4.8/v148_caption_gui.png`).
- Стресс 20/50/82/100: импорт 146/357/704/717 мс, экспорт PNG
  340/848/1355/1662 мс, RSS 207/451/667/804 МБ; OCR 20 стр. 18.7 с.
- Тесты: frontend 322, Rust 225 + 32 ignored, Clippy 0, cargo audit 0
  vulnerabilities, config 15/15.
- Новых зависимостей нет; Tesseract default/fallback сохранён.

## v1.4.9 (2026-12-13, `feature/v1.4.9-multi-window-ux`)

- Профили манги — `src/lib/mangaProfiles.ts`: `MangaProfile` хранит язык OCR,
  целевой язык, `contextLevel`, `aiInstructions`, глоссарий и `textStyle`.
  Хранилище — `localStorage` (`zps-manga-profiles`), `sanitizeProfile`
  отбрасывает битые записи; `captureProfile` копирует глоссарий/стиль.
- `AppSettings` версия 5: добавлены `contextLevel` (`off|low|medium|high`),
  `aiInstructions` (≤2000) и `activeProfileId`. Старые настройки мигрируют.
- `CONTEXT_RADIUS`: 0/1/2/4 соседних OCR-реплики; `translationContext(...,
  contextRadius(level))` вызывается из `translateRegions` через ref, чтобы
  не пересоздавать колбэк на каждое изменение настроек.
- AI-перевод: `ai_translate_batch` принимает `instructions`; системный промпт
  собирает `translation_messages` (unit-тесты в `ai.rs` проверяют инструкции,
  глоссарий, контекст и обрезку пробелов).
- UI: секция «Профиль манги» в «Настройках ИИ» — выбор (применяется сразу),
  имя, «Сохранить текущие», «Удалить», уровень контекста и инструкции.
  Применение профиля меняет глоссарий → `setDirty(true)` без записи истории
  (как ручное редактирование глоссария в TranslatorPanel).
- Тесты: frontend 333 (было 322), Rust 227 + 32 ignored (было 225); новых
  зависимостей нет.
- Релиз подготовлен, но **не опубликован**: версия 1.4.9 в `package.json`,
  `package-lock.json`, `src-tauri/Cargo.toml`, `Cargo.lock`,
  `src-tauri/tauri.conf.json`. Артефакты: DEB 6 354 194 Б
  (`4e8a8a1b…d0c14`), AppImage 87 394 808 Б (`fdca078d…8ee21`);
  `releases/1.4.9/SHA256SUMS.txt`, `docs/RELEASE_1.4.9_AUDIT.md`.
- AppImage в чистой песочнице: `npx tauri build --bundles deb`, затем
  `scripts/package_appimage_container.sh`. Нужны `patchelf`, `file`,
  `squashfs-tools` (mksquashfs), `desktop-file-utils`, а также
  `linuxdeploy`/`appimagetool` в `~/.cache/tauri` (скачаны из continuous
  releases). Без `/dev/fuse` — `APPIMAGE_EXTRACT_AND_RUN=1`.
- GUI-проверка: release-бинарник, установленный DEB и AppImage открыли окно
  «Зато Перевели Studio» под Xvfb; скриншоты —
  `docs/acceptance-v1.4.9/`. Push, tag и GitHub Release не выполнялись.

## Multi-Window UX (2026-12-13, `feature/multi-window-ux`)

- База — `origin/main` v1.4.9; тег `v1.4.9` не перезаписывается, версия не
  повышалась.
- Архитектура: **single-writer editor + read-only satellites**. Главное окно
  владеет `items`/`ocr`/`translations`/`versions`/`layers`/`meta` и публикует
  снимок в Rust; спутники (`view-N`) получают его и рисуют через `ViewportPane`.
  Растр (`AppState.doc`) общий, документ не дублируется.
- Rust `src-tauri/src/windows.rs`: `WindowRegistry` (label `view-N`, snapshot,
  dirty/allow_close), команды `create_view_window`, `list_view_windows`,
  `close_view_window`, `close_all_view_windows`, `focus_view_window`,
  `publish_window_snapshot`, `get_window_snapshot`, `set_main_dirty`,
  `close_main_window`, `set_main_title`, `load_workspaces`, `save_workspaces`.
  События: `zps://windows-changed`, `zps://window-snapshot`,
  `zps://viewer-ready`, `zps://close-requested`.
- `create_view_window` инжектит `window.__ZPS_VIEW__` через
  `initialization_script`; `App.tsx` разделён на `App` (выбор viewer/editor) и
  `EditorApp` (весь прежний редактор). Новые окна требуют capability
  `"windows": ["main", "view-*"]`.
- Frontend-модули: `lib/windowModel.ts` (типы, заголовки, sanitize, workspaces,
  restore plan), `lib/windowSync.ts` (mirror viewport, page alignment),
  `lib/splitPrefs.ts` (layout/sync localStorage), `components/WindowViewer.tsx`,
  `components/editor/WindowsPanel.tsx`, `ClosePromptModal`.
- Snapshot публикуется с debounce 150 мс по `doc/rev/items/ocr/translations/
  versions/layers/meta`; `viewer-ready` заставляет опубликовать сразу.
- Split View: layout `horizontal|vertical`, swap, hide pane, reset, независимые
  страницы, sync `zoom|pan|scroll|page`, источники `original|current|version`.
  `mirrorViewport` масштабирует pan по отношению зумов.
- Workspaces: `Workspace` хранит документ, окна, view и sync; сохраняется в
  `workspaces.json` (`ZPS_DATA_DIR`) и `localStorage` (`zps-workspaces`).
  `planWorkspaceRestore` не восстанавливает чужой/закрытый документ — сообщение
  без падения.
- Dirty close: Rust перехватывает `CloseRequested`, при `set_main_dirty(true)`
  не закрывает окно и шлёт `zps://close-requested`; фронтенд показывает
  `ClosePromptModal`, затем `close_main_window`. Закрытие main закрывает
  спутники.
- Горячие клавиши: `Ctrl+Shift+N/P/M/T` (окна), `Ctrl+Shift+W` (закрыть),
  `Ctrl+Tab` (цикл), `Ctrl+Shift+0/9` (sync zoom/pan). `Ctrl+Shift+D/G`
  сохранены; Alt/AltGr игнорируются; `isTypingTarget` не тронут.
- Тесты: frontend 377 (50 файлов), Rust 232 + 32 ignored, Clippy 0, fmt PASS.
  Новые: `windowModel`, `windowSync`, `splitPrefs`, `shortcuts` (окна),
  `SplitView` (layout/swap/hide/page), `WindowViewer`, `WindowsPanel`,
  Rust `windows::tests`.
- Ограничения: один документ на процесс (Rust `AppState`), спутники read-only,
  два разных документа одновременно не поддерживаются, workspace требует
  открытого документа, отдельного окна настроек нет. Подробности —
  `docs/MULTI_WINDOW_UX.md`.

## Multi-Window stabilization (2026-12-13, `feature/multi-window-ux`)

- База `2b8aa8f` (v1.4.9), реализация `eb6f93c`; версия и тег не менялись.
- Snapshot: `WindowSnapshot.seq` (монотонный). Rust `should_accept_snapshot`
  отбрасывает устаревший publish; viewer `isNewerSnapshot` игнорирует старые
  события и повторно запрашивает снимок по `focus`/`visibilitychange`, плюс
  retry каждые 1.5 с до первого снимка. Публикация только при наличии спутников,
  `items` — `renderItems` (порядок слоёв), в зависимостях добавлены `pages`.
- Закрытие main: Rust **всегда** `prevent_close` и шлёт `zps://close-requested`;
  frontend решает по `dirtyRef`. `saveProject` возвращает `bool`; ошибка
  сохранения оставляет окно и диалог, показывает toast. «Закрыть без
  сохранения» вызывает `markSessionClean` и закрывает main + спутники.
- Geometry: `WindowInfo`/`WorkspaceWindow`/`WindowDescriptor` хранят
  `x/y/width/height/maximized` в логических px. `create_view_window` проверяет
  `position_is_visible` (≥96×96 px на мониторе), иначе открывает по умолчанию.
  `list_view_windows` возвращает фактические позицию/размер/максимизацию;
  панель и workspace используют их.
- Workspace: `zps-last-workspace`, `RestoreWorkspaceModal` при запуске (явное
  согласие), offer по id из актуального списка после загрузки backend,
  `clampPageIndex`, частичный restore, лимиты 12 окон / 20 workspace в Rust.
- Активное окно: `zps://viewer-focused` из спутника, `focus_main_window`,
  открытие панели сначала обновляет geometry.
- Тесты: frontend 390 (51 файл), Rust 236 + 32 ignored, Clippy 0, fmt PASS.
  Новые: snapshot ordering/refresh/OCR в `WindowViewer.test`, geometry/clamp/
  last-workspace в `windowModel.test`, `Modals.test`, Rust stale/position/limit/
  legacy.
- GUI: Xvfb+openbox; текст/фигуры/Undo/Redo/перемещение/удаление, Split View
  рядом и сверху-снизу, workspace с geometry и авто-предложением, отсутствующий
  документ, off-screen коррекция, dirty close (отмена/без сохранения/ошибка
  сохранения), повторные циклы окон. Скриншоты — `docs/acceptance-multi-window/`,
  отчёт — `docs/MULTI_WINDOW_STABILIZATION_REPORT.md`.
- OCR GUI — PARTIAL (headless выделение дало 0 символов), AI-перевод GUI —
  NOT TESTED; snapshot-поля покрыты тестами. Multi-Document не реализован.
- Финальный аудит: черновики inline-текста (`createTextAt`, `updateTextDraft`,
  `toggleTextFormat`) синхронно выставляют `dirtyRef`/`dirty`, поэтому закрытие
  во время ввода показывает диалог; cancel пересчитывает dirty по сохранённому
  состоянию. Отчёт — `docs/MULTI_WINDOW_FINAL_AUDIT.md`, вердикт READY TO MERGE.

## Full application audit (2026-12-13, `main` 597fe1d)

- Единый реестр: `docs/MASTER_ISSUE_REGISTRY.md` (182 пункта: 140 из
  `KNOWN_ISSUES_AND_FIXES.md`, 3 v1.4.9, 18 Multi-Window, 3 новых, 17
  ограничений). Полный отчёт — `docs/FULL_APPLICATION_AUDIT_REPORT.md`.
- Новые исправления: AUDIT-01 (`guardDirty` + `UnsavedChangesModal` для
  New/Open folder/ZIP/Open project), AUDIT-02 (`documentEpoch` для
  savedStateRef после open/new с тем же path), AUDIT-03 (recovery
  `savedOnLoadRef=false`, Undo не делает recovery «saved»).
- Dirty-черновики inline-текста (D18) выставляют `dirtyRef`/`dirty`
  синхронно; закрытие во время ввода показывает диалог.
- Тесты: frontend 392, Rust 236 + 32 ignored, Clippy 0, fmt PASS.
- GUI: грязный `Ctrl+N` показывает `UnsavedChangesModal`; текст/фигура/
  Split View/workspace/geometry/dirty close проверены. OCR GUI VERIFIED
  (выделение → 94 % → регион → Original), AI GUI NOT TESTED (нет ключа),
  Windows/macOS NOT TESTED. OCR selection fixed via cropRectRef (AUDIT-05).
- Вердикт: READY WITH OPEN ISSUES. Открытые — decorative CJK, pivot quality,
  платформенные/OCR/AI GUI ограничения; Multi-Document не реализован.


## Stage 3 (2026-12-13, `main`)

- Multi-Document: Rust `documents.rs` (active-slot swap) + команды `doc_*`;
  frontend вкладки (`DocumentTabs`, `lib/docTabs.ts`) с per-`docId` снимками
  vector/OCR/переводов/истории/dirty. Открытие второго документа не заменяет
  первый; повторное открытие пути переключает на существующий. Живой документ —
  в `AppState.doc`, остальные в реестре.
- Export: атомарная запись (temp+rename) в `exporter.rs` и `psd.rs`
  (`TempGuard`); отмена (`export_cancel` + `exporter::request_cancel`) с очисткой
  частичного вывода. GUI: disk-full без файлов, cancel 24-стр. PSD → 0 файлов.
- Manga Profile → `ai_translate_batch` → `ai::translation_messages`: подтверждено
  тестами (`mangaProfiles.test.ts`, `ai.rs` prompt tests).
- Ограничения: спутники только для активного документа (MD-L01);
  autosave/recovery/workspace однодокументные (MD-L02/L03); Windows/macOS GUI —
  NOT TESTED.
- Тесты: frontend 408/56, Rust 244 + 32 ignored, clippy 0, fmt PASS. Реестр: 193.
- Отчёты: `docs/STAGE3_IMPLEMENTATION_REPORT.md`,
  `docs/MULTI_DOCUMENT_IMPLEMENTATION_REPORT.md`,
  `docs/EXPORT_RELIABILITY_REPORT.md`, `docs/AI_OCR_WORKFLOW_REPORT.md`,
  `docs/PLATFORM_COMPATIBILITY_REPORT.md`; скриншоты `docs/acceptance-stage3/`.


## Stage 2 final functional closure (2026-12-13)

- Вход `4ef0a93`; версия 1.4.9; push/tag/release не выполнялись.
- AI chapter translation через OCR-панель проверен в реальном GUI: Gemini
  `gemini-3.1-flash-lite`, keyring, 2 региона, batch, error 404 + recovery,
  смена языка, save/reopen (File→Open и запуск с `.zpproj`), персистентность
  регион↔перевод. Подробности — `docs/FINAL_RELEASE_CANDIDATE_REPORT.md`.
- Исправление: стартовый путь `.zpproj` теперь открывается как проект
  (`lib/startupPath.ts::resolveStartupAction` + `openProjectAt`), а не как папка
  с картинками. Тесты `startupPath.test.ts`.
- Export matrix в GUI: PNG/JPEG/JPEG-long/ZIP/CBZ/mobile/folder/PSD; page/pages/
  chapter/range; scale+quality; non-empty guard; disk-full показывает ENOSPC
  (но оставляет усечённый файл — EXPORT-DF-01). Отмены экспорта нет
  (EXPORT-CANCEL-01).
- Вертикальный/контурный CJK OCR: для ignored-тестов нужны пакеты
  `tesseract-ocr-jpn-vert`, `-chi-sim-vert`, `-chi-tra-vert`, `-kor-vert`;
  без них vertical-тесты падают (не регрессия кода).
- Windows/NSIS GUI в песочнице недоступны (нет runner/wine/makensis/MSVC);
  CI `windows-installer.yml` только статически проверен.
- Multi-Document: план — `docs/MULTI_DOCUMENT_ARCHITECTURE_PLAN.md`.
- Тесты: tsc PASS, vitest 400/54, cargo 236+32 ignored, clippy 0, fmt PASS,
  real Gemini PASS. Реестр: 187 пунктов.

## Stage 4 (2026-12-14, `main`)

- Per-document autosave (`autosave-<docId>.zpproj`), session v2 (`session.json` docs[]),
  multi-document crash recovery modal + `doc_recover`; AI request isolation
  (`lib/aiIsolation.ts`); bounded clean-only document eviction + `doc_registry_stats`.
- Fixed PROD-REC-01 (infinite recursion in autosave cleanup).
- Tests: frontend 415/57, Rust 245 + 32 ignored, clippy 0, fmt PASS. Registry: 201.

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
- Тесты: Rust 260 + 32 ignored, clippy 0, fmt PASS; frontend 422 + build PASS.
- Сравнение с BallonsTranslator, manga-image-translator, ImageTrans и Manga
  Translator, разрывы и рекомендации — `docs/SIMILAR_PROJECTS_AND_GAPS.md`.
