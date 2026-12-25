# Release notes — Manga Translation Studio 1.6.0

**Дата:** 2026-12-23 · **Платформа:** Linux x86_64 (deb) · **Статус:** Release Candidate

## Что вошло в 1.6.0

1.6.0 — это сведение всех рабочих линий проекта в один `main` и первый полный
прогон объединённого движка на реальной главе.

### Движок (Rust)
- Универсальный localization-пайплайн: `chapter` (карта главы, порядок чтения,
  межстраничные связи), `smart_crop`, `textfit`, `render` (единый layout),
  `visualqa`, `cleaner` (сохранение контуров пузырей), `dialogue`, `qa`,
  `translation`, `vision`, `page_analysis`.
- Диалог и команда «Анализ главы» (`analyze_chapter`), `analyze_pages`,
  `apply_smart_crops`.
- Онлайн-перевод через провайдеров (Gemini/OpenAI/OpenRouter/Anthropic/Ollama)
  и офлайн-перевод (CTranslate2/Argos, `ct2rs`).
- Feature-флаг `ml` (ONNX-детектор) — выключен по умолчанию, дефолтная сборка
  лёгкая.

### Приложение (GUI)
- Существующий редактор (Tauri v2 + React 19 + Konva): импорт главы/ZIP/CBZ,
  проект `.zpproj`, OCR, перевод, очистка/inpainting, слои, история, экспорт
  PNG/PDF/CBZ/PSD, Split View, панель «Глава».
- Проверено на собранном пакете: запуск, открытие главы 70 (85 страниц),
  рендеринг, запись `session.json`.

### Глава 70 (RU)
- 85 страниц, 23/23 реплики переведены и очищены, text fit 23/23, 0 missing
  glyphs, visual QA 0 damage / 0 erased ink вне букв.
- Артефакты: `proba/final/Глава_70.pdf` (85 стр.), PNG в `proba/final/Глава_70/`,
  длинный PNG; комплект доставки — `artifacts/delivery/chapter70/`.

### Качество
- Rust: 446 lib-тестов, clippy `-D warnings` чисто, `fmt` чисто.
- Frontend: 466 тестов, `tsc` + `vite build` проходят.

## Известные ограничения
- Курируемый манифест покрывает 23 проверенных облачка; автоматический OCR на
  остальных страницах шумный. Авто-перевод доказан (Gemini, 3/3), но упирается в OCR.
- AppImage не собран (нет `/dev/fuse` в контейнере); deb — поддерживаемый артефакт.
- Windows/macOS не собирались.
- Полный клик-тест всех GUI-действий не автоматизирован (backend покрыт тестами).
- Старый GCP-ключ в истории git требует ротации владельцем (см. security).

## Установка
```bash
sudo dpkg -i zato-pereveli-studio_1.6.0_amd64.deb
zato-pereveli-studio /path/to/chapter
```
