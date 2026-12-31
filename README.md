# translate-manga — Manga Translation Studio

Десктоп-редактор соло-перевода манги/манхвы: Tauri v2 + React 19 + TypeScript +
Konva, бэкенд на Rust. OCR — локальный Tesseract, перевод — Ollama /
OpenAI-совместимые провайдеры / Anthropic / Gemini.

## Состояние репозитория

- Ветка **`main`** — код приложения и документация. Исторический корпус
  (исходные страницы, PDF, `proba/`, `exp-ppocr/`) удалён из истории `main`
  2026-12-30; клон только `main` занимает ~78 МБ.
- Ветка **`translate-all`** сохранена: это отдельная линия с историческим
  корпусом переводов. Она восстановлена после очистки `main`; полный клон со
  всеми ветками занимает ~4,8 ГБ. Для работы только с кодом используйте
  `git clone --single-branch --branch main <url>`.
- История `main` переписана: все commit SHA и теги изменились. Старые клоны
  нужно переклонировать; корпус доступен в `translate-all` и в backup-бандле
  `/workspace/backups/translate-manga-pre-rewrite-20261230.bundle` (вне репо).
- Последний опубликованный релиз: **v1.6.4** (deb + AppImage для Linux).
  В `main` подготовлена **v1.7.0** с подсветкой текста, градиентами и
  прозрачностью.

## Структура

```
src/                 React/TypeScript-редактор
src-tauri/           Rust-бэкенд, команды Tauri, OCR, экспорт, pipeline
docs/                архитектура, аудиты, приёмка, release notes
scripts/             вспомогательные скрипты и проверки
skills/              локальные skills для агентов
assets/, sites/      статические ресурсы
```

## Сборка и проверка

```bash
# frontend
npm ci
npm test                 # vitest
npm run build            # tsc --noEmit && vite build
npx tsc --noEmit

# rust (toolchain в /workspace/.toolchain)
export PATH="/workspace/.toolchain/cargo/bin:$PATH"
export RUSTUP_HOME=/workspace/.toolchain/rustup
export CARGO_HOME=/workspace/.toolchain/cargo
cd src-tauri
CARGO_TARGET_DIR=/tmp/target cargo fmt --check
CARGO_TARGET_DIR=/tmp/target cargo check --locked
CARGO_TARGET_DIR=/tmp/target cargo test --locked
CARGO_TARGET_DIR=/tmp/target cargo clippy --all-targets -- -D warnings
```

Для сборки Tauri нужны `pkg-config`, `cmake`, `libglib2.0-dev`, `libgtk-3-dev`,
`libwebkit2gtk-4.1-dev`, `libayatana-appindicator3-dev`, `librsvg2-dev`,
`libssl-dev`.

## Возможности

- Импорт папки/ZIP/CBZ, склейка страниц в вертикальную ленту.
- Постраничная обрезка, split/merge/move/rotate/flip/trim/resize, удаление
  страниц и полос; текст, фигуры, OCR-регионы и переводы пересчитываются
  вместе с пикселями.
- OCR-регионы и ручной OCR-инструмент, глоссарий, поиск/замена, пресеты текста.
- Слои, история с растровыми и векторными снимками, Split View, версии проекта.
- Экспорт PNG/JPEG/WebP lossless/PDF/PSD/CBZ, диапазон страниц.
- Headless pipeline и CLI `tmanga`, парсер глав (Chromium не бандлится).

## Ограничения

- PSD только экспорт, текст в PSD растровый.
- Произвольный поворот (не 90/180/270) не реализован.
- OCR не идеален: стилизованные/мелкие иероглифы, текстурный фон.
- `trim`/`split_page_line` считают границы по thumbnail (≤512 px), возможна
  погрешность 1–2 px.
- Windows/macOS-сборки в этом окружении не проверялись.
