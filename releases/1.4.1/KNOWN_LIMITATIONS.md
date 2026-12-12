# Известные ограничения 1.4.1

- **Linux-only.** Windows GUI и NSIS-установщик не запускались: нет Windows
  VM. Rust-сборка и тесты на `windows-latest` проходят (192 PASS, 15 ignored).
- **OpenRouter** на тестовом аккаунте вернул `402 Insufficient credits`.
  Ключ и endpoint приняты, но реальный перевод не подтверждён. Gemini
  проверен (`gemini-3.5-flash-lite`).
- **Updater не подписан**: нет production-ключей.
- **GUI-экспорт** проверен до диалога выбора папки; форматы покрыты
  Rust-тестами (`real_chapter_export_all_formats` и др.).
- **Ветка v1.3.3** отсутствует в GitHub/локально; её поведение восстановлено
  на базе v1.4.0, а не cherry-picked. См. `docs/INTEGRATION_V1.4.1.md`.
- **Агент №2** не опубликовал ветку/PR; функциональный аудит выполнен
  агентом №1. Handoff: `docs/AGENT_HANDOFF_V1.4.1.md`.
- **Качество pivot** на длинных текстах не измерено.
- **Вертикальный OCR** требует пакетов `tesseract-ocr-*-vert`.
- AppImage не кладётся в git (лимит 100 МБ), публикуется ассетом.
