# Зато Перевели Studio 1.1.0 — установка

Релиз собран из `main` (`ab205f0`). Linux-пакеты проверены в контейнере
Debian 13 (Xvfb + openbox), Windows-установщик собран кросс-сборкой
`cargo-xwin` + NSIS и проверен структурно, без запуска на Windows.

## Linux

### DEB (Debian/Ubuntu)

```bash
sudo apt install ./zato-pereveli-studio_1.1.0_amd64.deb
zato-pereveli-studio
```

Зависимости: `libwebkit2gtk-4.1-0`, `libgtk-3-0t64`, `libayatana-appindicator3-1`,
`librsvg2-2`.

Удалить: `sudo apt remove zato-pereveli-studio`.

### AppImage

```bash
chmod +x zato-pereveli-studio_1.1.0_amd64.AppImage
./zato-pereveli-studio_1.1.0_amd64.AppImage
```

Если в системе нет FUSE:

```bash
./zato-pereveli-studio_1.1.0_amd64.AppImage --appimage-extract-and-run
```

## Windows

Запустите `zato-pereveli-studio_1.1.0_x64-setup.exe`.

- Установка для текущего пользователя (`currentUser`), права администратора не нужны.
- WebView2: если рантайм отсутствует, установщик использует WebView2 bootstrapper.
- Установщик не подписан сертификатом code signing.

## Проверка контрольных сумм

```bash
sha256sum -c SHA256SUMS.txt
```

## Требования

- Linux x86_64: glibc-совместимый дистрибутив с WebKitGTK 4.1.
- Windows 10/11 x64 с WebView2.

## Что внутри

- Пользовательские слои: создание, порядок, видимость, блокировка, дублирование.
- Сетка и направляющие с привязкой; направляющие входят в Undo/Redo.
- Вертикальный текст для CJK с общим алгоритмом предпросмотра и экспорта.
- Crop с Undo, маской области вне страницы и обновлением миниатюр.
- Сохраняемые настройки редактора.
- Базовые возможности 1.0.0: импорт главы, OCR, AI-перевод, очистка, Split View,
  экспорт JPEG/PNG/ZIP/CBZ/long JPEG, мобильная версия.

## Скриншоты

В каталоге `docs/release-screenshots-1.1.0/` репозитория: слои, вертикальный
текст, сетка и направляющие, Crop, маска, Undo и сохранение проекта.
