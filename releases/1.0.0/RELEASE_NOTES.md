# Зато Перевели Studio 1.0.0

Первый публичный релиз десктоп-редактора соло-перевода маньхуа и манхвы.

## Возможности

- Импорт папки главы и склейка страниц в вертикальную ленту.
- Локальный OCR (Tesseract CLI), ручная правка регионов, resume без дублей.
- AI-перевод пакетами через Ollama / OpenAI-совместимые / Anthropic / Gemini.
- Умная очистка (inpainting), кисть, штамп, маска, отмена действий.
- Векторные объекты: текст, прямоугольники, скруглённые плашки, овалы, линии.
- Мультивыбор, группы, панель объектов, слои, Undo/Redo.
- Split View: оригинал + OCR, очищенная страница + перевод, мобильная панель.
- Экспорт: JPEG частями, JPEG long image, PNG, ZIP, CBZ, папка, мобильная версия.
- Светлая и тёмная темы, горячие клавиши, автосохранение и восстановление проекта.

## Проверено в этом релизе

- Rust: 76 тестов PASS, 0 failed, 4 ignored (реальные OCR/AI/export/save).
- Frontend: 60 тестов PASS, `npm run build` PASS, `npm audit` — 0 уязвимостей.
- GitHub Actions CI (Linux + Windows): PASS.
- GUI (Xvfb + openbox): импорт 82 страниц, текст, перемещение/resize,
  Undo/Redo, кисть, inpainting, Split View, темы, сохранение и открытие
  проекта, экспорт главы.
- Глава 69: импорт 82 страниц (800×41 240), OCR 143 региона, 137 переводов,
  экспорт JPEG/PNG/ZIP/CBZ/mobile/long JPEG.

## Артефакты

- `zato-pereveli-studio_1.0.0_amd64.AppImage`
- `zato-pereveli-studio_1.0.0_amd64.deb`
- `zato-pereveli-studio_1.0.0_x64-setup.exe`
- `SHA256SUMS.txt`

## Известные ограничения

См. `KNOWN_LIMITATIONS.md`.
