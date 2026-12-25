# Установка — Manga Translation Studio 1.6.1 (Linux x86_64)

## Вариант 1 — Debian/Ubuntu (.deb)
```bash
sudo dpkg -i zato-pereveli-studio_1.6.1_amd64.deb
# при нехватке зависимостей:
sudo apt-get -f install
zato-pereveli-studio            # стартовый экран
zato-pereveli-studio /путь/к/главе   # сразу открыть главу
```
Зависимости: `libwebkit2gtk-4.1-0 libgtk-3-0t64 libayatana-appindicator3-1 librsvg2-2`.

## Вариант 2 — AppImage (без установки)
```bash
chmod +x zato-pereveli-studio_1.6.1_amd64.AppImage
./zato-pereveli-studio_1.6.1_amd64.AppImage
# на системах без FUSE:
APPIMAGE_EXTRACT_AND_RUN=1 ./zato-pereveli-studio_1.6.1_amd64.AppImage
```

## Проверка целостности
```bash
sha256sum -c SHA256SUMS
```

## Данные приложения
Каталог данных: `$ZPS_DATA_DIR` (по умолчанию — системный каталог данных).
Там: `session.json` (восстановление), автосейв проекта, крэш-логи.

## Устранение проблем
- Пустое окно/чёрный экран в контейнере: `WEBKIT_DISABLE_COMPOSITING_MODE=1`.
- OCR: нужен `tesseract` с `chi_sim`/`jpn`/`kor` (для автоматического режима).
- Перевод: ключи провайдера задаются в «Настройки ИИ» (хранятся в keyring) или через
  `GEMINI_API_KEY`/`OPENROUTER_API_KEY` для headless-пайплайна.
