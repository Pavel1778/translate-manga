# Установка и сборка

## Linux (Debian/Ubuntu)

### Зависимости

```bash
sudo apt-get update
sudo apt-get install -y \
  libwebkit2gtk-4.1-dev libgtk-3-dev libsoup-3.0-dev \
  libjavascriptcoregtk-4.1-dev librsvg2-dev patchelf \
  build-essential pkg-config libssl-dev
```

### Tesseract OCR и языки

```bash
sudo apt-get install -y tesseract-ocr \
  tesseract-ocr-rus tesseract-ocr-eng tesseract-ocr-jpn tesseract-ocr-chi-sim
tesseract --list-langs
```

Для маньхуа нужен `chi_sim`, для манги — `jpn`, для русского — `rus`.
Язык задаётся на вкладке OCR.

### Сборка

```bash
npm ci
npm test
npm run build
cd src-tauri
cargo build --release --locked
```

Готовые артефакты Tauri складывает в `src-tauri/target/release/bundle/`.

## Windows 10/11

> Статус: **NOT TESTED** в текущей среде. Ниже — требования, а не подтверждённая
> инструкция.

- Установите WebView2 (обычно уже есть в Windows 10/11).
- Установите Tesseract OCR для Windows и добавьте `tesseract.exe` в `PATH`
  либо задайте переменную `TESSERACT_PATH`.
- Установите языковые пакеты в `tessdata` (`chi_sim.traineddata`, `jpn.traineddata`,
  `rus.traineddata`, `eng.traineddata`).
- Сборка: `npm ci && npm run build`, затем `cd src-tauri && cargo build --release --locked`.
- EXE в `releases/` относится к предыдущей сборке и **не пересобирался** после
  изменений этой итерации.

## Переменные окружения

| Переменная | Назначение |
|---|---|
| `TESSERACT_PATH` | Путь к `tesseract` / `tesseract.exe` |
| `ZPS_DATA_DIR` | Каталог настроек, автосохранения и сессии (для тестов) |

## Проверка установки

1. Запустите приложение.
2. Вкладка **OCR**: должен отображаться статус Tesseract и список языков.
3. Если Tesseract не найден, появится предупреждение с инструкцией.

## AppImage

Существующий `releases/*.AppImage` собран до текущих изменений. Пересборка и запуск
AppImage в этой итерации не выполнялись — статус **NOT TESTED**.
