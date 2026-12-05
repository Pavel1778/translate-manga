# AGENTS.md — рабочая память проекта

## Что это

Manga Translation Studio («Зато Перевели Studio») — Tauri v2 + React 19 + TypeScript + Konva
десктоп-редактор соло-перевода манги/манхвы. Бэкенд — Rust, OCR — локальный Tesseract CLI,
перевод — AI-провайдеры (Ollama/OpenAI-совместимые/Anthropic/Gemini).

## Ветки и правила

- Релиз 1.1.0 собран в `main` и помечен тегом `v1.1.0`; интеграция Pro Editor
  выполнена fast-forward из `feat/pro-editor-final`.
- Резервные refs: `refs/backup/main-v1.0.0`, `refs/backup/feat-pro-editor-final`,
  `refs/backup/release-v1.1.0-pro-editor`, `refs/backup/layers-typography`.
- Запрещено: force push, `git reset --hard`, переписывание опубликованной истории.
- Локальные коммиты разрешены. Перед push проверяйте diff, тесты и secret scan.

## Команды

```bash
# frontend
npm ci
npm test                 # vitest, 96 тестов
npm run build            # tsc --noEmit && vite build
npx tsc --noEmit

# rust (toolchain ставится в ~/.cargo, PATH)
export PATH="$HOME/.cargo/bin:$PATH"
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
  снимки `items` в `App.tsx`.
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

## Известные ограничения

- Advanced AI image editing отсутствует — не изобретать фиктивный endpoint.
- OCR не идеален: сложные пузыри, текстурный фон, мелкий шрифт.
- Windows-установщик 1.1.0 собран кросс-сборкой, проверен структурно;
  запуск на реальной Windows не выполнялся.
- Для вертикального CJK нужен системный CJK-шрифт.
- Импорт главы не откатывается Undo; long-image экспорт имеет единую ширину.
- GUI-проверки выполнялись через Xvfb + xdotool; FUSE-запуск AppImage в контейнере
  недоступен (нет `/dev/fuse`).
