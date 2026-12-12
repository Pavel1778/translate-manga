# Готовность релиза v1.4.4

- Версия: 1.4.4 (`package.json`, `Cargo.toml`, `Cargo.lock`,
  `tauri.conf.json`).
- База: опубликованный `v1.4.3` (`d920394`), merge `762ae87`.
- Новые исправления: no-op dirty, CJK quality filter, вертикальный page OCR,
  вертикальный prior, long offline chunking, translator selects.
- Тесты: frontend 316; Rust 211 + 29 ignored; Clippy 0; fmt PASS;
  npm audit 0; release config 15/15.
- Реальные проверки: вертикальный OCR (4 ignored), реальные страницы,
  offline MT (glossary, длинный диалог, 584 симв.).
- GUI: OCR, Escape, commit/Undo, offline MT, Split View, фигура.
- Ограничения: Windows GUI/NSIS BLOCKED; отмена offline-перевода PARTIAL.

Статус: **READY FOR REVIEW** до сборки и проверки артефактов.

## Артефакты

- DEB 4 476 292 Б, SHA256 `fde00e80…`.
- AppImage 97 212 920 Б, SHA256 `439437e9…`.
- Оба запущены под Xvfb (82 стр.), версия `v1.4.4`.
- `SHA256SUMS.txt` проверен.

Статус: **RELEASED — VERIFIED** после публикации тега и GitHub Release.

## Публикация

- Релизный коммит `main` = `fe39751d3725c88b043c0b68cb9581e64af35d5b`
  (push `d920394..fe39751`); последующие docs-коммиты — `4816fb0`, `2e229a5`.
- Аннотированный тег `v1.4.4` → `635a87e` → `fe39751`.
- GitHub Release: https://github.com/Pavel1778/translate-manga/releases/tag/v1.4.4
  (DEB, AppImage, SHA256SUMS, KNOWN_LIMITATIONS).
- Скачанные из релиза файлы проверены `sha256sum -c` → оба OK.
- CI на `main` (run `49020087829`) — success, 3m51s.
- Статус: **RELEASED — VERIFIED**.
