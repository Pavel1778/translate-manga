# Зато Перевели Studio 1.2.0 — установка

Релиз собран из ветки `feat/pro-editor-1.2.0`. Linux-пакеты проверены в
контейнере Debian 13 (Xvfb), Windows-установщик собран кросс-сборкой
`cargo-xwin` + NSIS и проверен структурно.

## Linux

```bash
sudo apt install ./zato-pereveli-studio_1.2.0_amd64.deb
zato-pereveli-studio
```

AppImage:

```bash
chmod +x zato-pereveli-studio_1.2.0_amd64.AppImage
./zato-pereveli-studio_1.2.0_amd64.AppImage
```

Без FUSE: `--appimage-extract-and-run`.

## Windows

Запустите `zato-pereveli-studio_1.2.0_x64-setup.exe`. Установка для текущего
пользователя, права администратора не нужны. Установщик не подписан.

## Проверка

```bash
sha256sum -c SHA256SUMS.txt
```
