# Готовность релиза v1.4.3

- Версия: 1.4.3 (`package.json`, `Cargo.toml`, `tauri.conf.json`).
- База: `3b7f35c` (v1.4.2), ветка `feature/v1.4.2-functional-quality`.
- PR #9 fix: интегрирован (`0332990`, исходный `026ad7e`).
- Тесты: frontend 310; Rust 206 + 26 ignored; Clippy 0; fmt PASS;
  npm audit 0; release config 15/15.
- Реальные проверки: OCR (10 ignored), 82-страничный OCR, экспорт 6 форматов,
  save/open 800×41240, offline zh→ru/абзацы/длинный текст.
- GUI: OCR, Escape/dirty, offline MT, Split View, shape tool.
- Ограничения: Windows GUI/NSIS BLOCKED; декоративные шрифты PARTIAL;
  batch multi-region OPEN; отмена offline-перевода PARTIAL.

Статус: **READY FOR REVIEW** до сборки и проверки артефактов.

## Артефакты

- DEB 4 468 696 Б, SHA256 `7b94d3d9…`.
- AppImage 97 200 632 Б, SHA256 `abda9532…`.
- Оба запущены под Xvfb (82 стр.), версия `v1.4.3`.
- `SHA256SUMS.txt` проверен.

Статус: **RELEASED — VERIFIED** после публикации тега и GitHub Release.
