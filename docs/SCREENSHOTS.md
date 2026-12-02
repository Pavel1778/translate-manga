# Screenshots

В репозитории **нет** скриншотов интерфейса. Не добавляйте изображения, которые
не были получены из реально запущенного приложения.

## Как снять скриншоты

### Linux (Debian 13)

```bash
sudo apt install ./releases/zato-pereveli-studio_1.0.0_amd64.deb
zato-pereveli-studio
```

Снять окно:

```bash
gnome-screenshot -w -f docs/images/main-window.png
```

### AppImage

```bash
chmod +x releases/zato-pereveli-studio_1.0.0_amd64.AppImage
./releases/zato-pereveli-studio_1.0.0_amd64.AppImage
```

### Windows 10/11

1. Установить `releases/zato-pereveli-studio_1.0.0_x64-setup.exe`.
2. Запустить «Зато Перевели Studio».
3. Снять окно через `Win + Shift + S` или `Alt + PrintScreen`.
4. Сохранить в `docs/images/main-window-windows.png`.

## Рекомендуемые кадры

- главное окно с открытой главой;
- панель инструментов и слои;
- экспорт главы;
- настройки ИИ-провайдера;
- диалог обновления (только после реальной проверки updater).

## Правила

- Не публиковать скриншоты с реальными персональными данными.
- Не использовать изображения из чужих руководств.
- Подписывать платформу и версию приложения.
- Если сценарий не проверялся, не добавлять его скриншот.
