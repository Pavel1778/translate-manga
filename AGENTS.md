# AGENTS.md — рабочая память проекта

## Что это

Manga Translation Studio («Зато Перевели Studio») — Tauri v2 + React 19 + TypeScript + Konva
десктоп-редактор соло-перевода манги/манхвы. Бэкенд — Rust, OCR — локальный Tesseract CLI,
перевод — AI-провайдеры (Ollama/OpenAI-совместимые/Anthropic/Gemini).

## Ветки и правила

- 1.2.0 собрана на каркасе `feat/pro-editor-v2-ui` в ветке
  `feat/pro-editor-1.2.0`; тег `v1.1.0` сохраняется как история.
- Резервные refs: `refs/backup/main-v1.1.0`, `refs/backup/feat-pro-editor-v2-ui`.
- Запрещено: force push, `git reset --hard`, переписывание опубликованной истории.
- Локальные коммиты разрешены. Перед push проверяйте diff, тесты и secret scan.

## Команды

```bash
# frontend
npm ci
npm test                 # vitest, 107 тестов
npm run build            # tsc --noEmit && vite build
npx tsc --noEmit

# rust (toolchain ставится в ~/.cargo, PATH)
export PATH="/workspace/.toolchain/cargo/bin:$PATH"  # toolchain переживает сброс песочницы
cd src-tauri
CARGO_TARGET_DIR=/tmp/target cargo fmt --check
CARGO_TARGET_DIR=/tmp/target cargo check --locked
CARGO_TARGET_DIR=/tmp/target cargo test --locked
```

Целевой каталог cargo держите вне `/workspace` (там мало места): `CARGO_TARGET_DIR=/tmp/target`.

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
- Crop применяется к области всей ленты: страницы вне области удаляются; операция
  отменяема. Разрезание/объединение/поворот сбрасывают OCR-регионы (координаты
  перестают быть валидными).
- Rich-text по отдельным словам не реализован: форматирование применяется к блоку,
  выделение/копирование внутри блока — нативное (textarea).
- Настройка горячих клавиш пользователем не реализована (есть справочник и централизованная
  карта); произвольный поворот изображения (не 90/180/270) не реализован.
- Windows EXE — старая сборка v1.0.0, Windows runtime NOT TESTED.
- FUSE-запуск AppImage в контейнере недоступен (нет `/dev/fuse`).
