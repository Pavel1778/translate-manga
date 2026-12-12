# Готовность релиза v1.4.5

- Версия: 1.4.5 (`package.json`, `Cargo.toml`, `Cargo.lock`,
  `tauri.conf.json`).
- База: v1.4.4 (`fe39751`), ветка `feature/v1.4.5-full-audit`.
- Исправления: Undo OCR-рамок, реальная отмена offline-перевода, ключи MT в
  keyring, запрет перезаписи при экспорте, валидация IPC, original_hash,
  autosave toast, 402/redaction.
- Тесты: frontend 317; Rust 221 + 30 ignored; Clippy 0; fmt PASS;
  npm audit 0; config 15/15.
- Реальные проверки: экспорт 6 форматов, save/open, offline cancel/glossary,
  вертикальный OCR.
- GUI: OCR, move+undo, save/reopen, export.
- Ограничения: Windows GUI/NSIS BLOCKED, IME BLOCKED, batch GUI PARTIAL,
  dirty-after-open OPEN, updater BLOCKED.

Статус: **READY FOR REVIEW** до сборки и проверки артефактов.

## Артефакты

- DEB 4 482 380 Б, SHA256 `2bc8582b…`; AppImage 97 208 824 Б, SHA256
  `d30167fd…`.
- Оба запущены под Xvfb (82 стр.), версия `v1.4.5`; SHA256SUMS проверен.
