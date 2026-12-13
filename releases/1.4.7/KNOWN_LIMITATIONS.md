# Известные ограничения 1.4.7

- **Обводочные/декоративные глифы:** `抬头` всё ещё читается неверно; внешний
  OCR-движок не интегрирован (нет выигрыша без +100 МБ и потери вертикального JP).
- **Windows GUI/NSIS:** GUI не проверен — нет Windows desktop/VM; добавлен
  CI workflow сборки NSIS и silent install/uninstall smoke, но GUI acceptance
  остаётся BLOCKED.
- **IME:** проверена Linux/Xvfb (Pinyin, Hangul, Mozc); Windows/macOS IME
  NOT_TESTED.
- **Pivot-перевод:** буквальный; direct-моделей `zh→ru`/`ja→ru` у Argos нет.
- **Updater:** не подписан, безопасный auto-update не заявляется.
- **CJK-шрифты:** корейский/китайский требуют системного CJK-шрифта; без него
  возможны квадраты (данные не повреждаются).
- **Rust-зависимости:** остаются unmaintained/yanked warnings без patched-релизов
  (`chrono`, `paste`, `ttf-parser`, `zbus_names`, `zvariant` и др.).
- **AppImage** не кладётся в git (лимит 100 МБ), публикуется ассетом.
