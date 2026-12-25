# Известные ограничения 1.4.8

- **Другие декоративные/обводочные шрифты:** исправлен конкретный класс узких
  вертикальных подписей (`抬头`), но Tesseract остаётся model-limited на
  произвольной стилизованной графике.
- **Windows GUI:** не проверен — нет Windows desktop/VM; NSIS build +
  silent install/uninstall smoke выполняются в CI, GUI остаётся BLOCKED.
- **Windows/macOS IME:** NOT TESTED (Linux IBus проверен в v1.4.7).
- **Updater:** не подписан; безопасный auto-update не заявляется.
- **Pivot-перевод:** буквальный; direct-моделей `zh→ru`/`ja→ru` у Argos нет.
- **Rust-зависимости:** остаются unmaintained/yanked warnings без patched-релизов.
- **CJK-шрифты:** корейский/китайский требуют системного CJK-шрифта; данные
  не повреждаются.
- **AppImage** не кладётся в git (лимит 100 МБ), публикуется ассетом.
