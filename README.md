# Зато Перевели Studio

Кроссплатформенная студия сканлейта маньхуа и манхвы для **Debian Linux** и **Windows 10/11**.
Собирает главу из папки со сканами, очищает фон, позволяет рисовать фигуры и текст,
переводит реплики через локальный ИИ и готовит страницы для ReadManga.

Интерфейс полностью на русском языке, тёмная минималистичная тема в духе Figma / Linear.

## Статус релиза 1.0.0

- Linux DEB и Windows NSIS собраны; контрольные суммы и метаданные проверены.
- Windows-установщик **не запускался** в среде hardening: проверены конфигурация,
  PE-заголовки, x64-payload, NSIS-стаб и WebView2 reference.
- AppImage собран, ELF-сигнатура проверена, headless-запуск создаёт окно.
  Полный GUI-сценарий не проверялся.
- Production updater подготовлен, но ключ создаёт владелец проекта вне репозитория;
  подписи и `latest.json` не публиковались.
- Staging-тест обновления подготовлен, но не выполнялся.
- Архив старого парсера в репозитории отсутствует: его анализ **не выполнялся**.

Подробности: [docs/RELEASE.md](docs/RELEASE.md), [docs/WINDOWS.md](docs/WINDOWS.md),
[docs/UPDATER.md](docs/UPDATER.md), [docs/TESTING.md](docs/TESTING.md),
[docs/IMPORT.md](docs/IMPORT.md), [docs/AI.md](docs/AI.md).

## Возможности

### Импорт главы
- **Выбор папки целиком:** JPG, JPEG, PNG, WEBP, GIF, BMP, TIFF, AVIF.
- **Формат по сигнатуре:** WebP с расширением `.jpg` декодируется корректно и
  помечается предупреждением; HTML/неполный файл не ломает главу.
- **Повреждённые страницы пропускаются:** итог показывает загруженные страницы,
  ошибки и предупреждения.
- **Рекурсивный импорт** подпапок по желанию.
- **Естественная сортировка:** `1, 2, 10, 42, 109`.
- **Панель страниц:** ленивые миниатюры и переход к выбранной странице.

### Сборка главы
- **Auto-Stitcher:** натуральная сортировка файлов (`1, 2, … 109`), приведение к самой
  частой ширине с фильтром Lanczos3 и склейка в бесшовную вертикальную ленту.
- **Тайловый холст:** лента хранится в памяти Rust и отдаётся в интерфейс тайлами по
  640 px, поэтому холст высотой 100 000+ px плавно прокручивается и масштабируется.
- **Обрезка шапок и подвалов:** срез N пикселей сверху/снизу или удаление выделенной
  горизонтальной полосы со схлопыванием пустоты.
- **Умный inpainting:** удаление текста, логотипов и полупрозрачных вотермарок
  прямоугольником или кистью-маской. Реализован быстрый многомасштабный алгоритм
  диффузии на Rust (Telea / Navier–Stokes), с умной маской «только текст».
- **Умный экспорт:** нарезка по однотонным горизонтальным пробелам между кадрами
  (анализ дисперсии строк), куски до 4000 px, JPEG 92%, нумерация `001.jpg`, `002.jpg`,
  упаковка в `.zip`.

### Редактор
- Плавный зум `Ctrl + колесо`, панорамирование `Space + ЛКМ` или средней кнопкой.
- **Пипетка (`I`)**, **кисть (`B`)** с диаметром, жёсткостью и прозрачностью,
  **штамп (`S`)** с источником по `Alt + клик`, **умный ластик / inpainting (`E`)**.
- **Фигуры:** прямоугольник, скруглённая плашка, овал (пустой бабл), линия — с заливкой,
  обводкой, толщиной и прозрачностью.
- **Тайпсеттинг (`T`):** текстовые блоки поверх баблов, перетаскивание, масштабирование,
  поворот. Подгружаются системные шрифты Linux и Windows. Пресеты «Обычный диалог»,
  «Мысли», «Звук / Крик» с обводкой и тенью.
- **Слои:** «Оригинал», «Клин», «Фигуры», «Текст» с независимым включением.
- **История:** отмена/повтор `Ctrl+Z` / `Ctrl+Y` до 50 шагов.
- **Проект `.zpproj`:** папка с `clean.png`, `original.jpg` и `project.json`
  (текст, стили, шрифты, фигуры, слои). Автосохранение каждые 3 минуты.

### ИИ-ассистент
- Чат в правой панели. Провайдеры:
  - локальная **Ollama** (`http://127.0.0.1:11434`) без API-ключа;
  - **OpenAI**, **OpenRouter**, **Anthropic**, **Google Gemini**;
  - собственный **OpenAI-совместимый** endpoint.
- Можно добавить несколько подключений и переключаться между ними.
- Модель выбирается вручную или из списка, который отдаёт API.
- **Модели для задач:** отдельно для чата, перевода текста и перевода по изображению.
- **API-ключи** хранятся в системном хранилище секретов (Windows Credential Manager,
  macOS Keychain, Linux Secret Service), а не в `localStorage` и не в проекте.
- **Проверка подключения** — реальный запрос списка моделей с понятными ошибками
  (401, 403, 404, 429, 5xx, таймаут).
- **Режим агента (Tool Calling):** Ollama и OpenAI-совместимые провайдеры могут
  вызывать `crop_banner`, `translate_selection`, `insert_text_bubble`,
  `export_chapter`. Для Anthropic и Gemini режим агента явно отклоняется.
- Без ИИ приложение полностью работает: OCR/перевод — опциональная функция.
- Подробности: [docs/AI.md](docs/AI.md).

## Горячие клавиши

| Клавиши | Действие |
| --- | --- |
| `V` | Выбор и перемещение |
| `I` | Пипетка |
| `B` | Кисть |
| `S` | Штамп (`Alt+клик` — источник) |
| `E` | Умный ластик / inpainting-маска |
| `R` | Прямоугольное выделение |
| `T` | Текст |
| `1 / 2 / 3 / 4` | Прямоугольник / скругление / овал / линия |
| `Ctrl + колесо` | Масштаб холста |
| `Space + ЛКМ` / `СКМ` | Панорамирование |
| `Ctrl+Z` / `Ctrl+Y` | Отменить / повторить |
| `Ctrl+O` | Открыть папку с главой |
| `Ctrl+S` | Сохранить проект |
| `Ctrl+E` | Экспортировать главу |
| `Delete` | Удалить выделенный объект |
| `Esc` | Снять выделение и маску |

## Установка

### Debian Linux

```bash
sudo apt install ./releases/zato-pereveli-studio_1.0.0_amd64.deb
```

или

```bash
sudo dpkg -i releases/zato-pereveli-studio_1.0.0_amd64.deb
sudo apt -f install
```

После установки приложение появится в меню GNOME («Зато Перевели Studio») и запускается
командой `zato-pereveli-studio`.

Зависимости: GTK 3, WebKitGTK 4.1, librsvg. На Debian 13 они ставятся автоматически.

### AppImage

```bash
chmod +x releases/zato-pereveli-studio_1.0.0_amd64.AppImage
./releases/zato-pereveli-studio_1.0.0_amd64.AppImage
```

AppImage нужен для самообновления на Linux. В текущем наборе `releases/` файл
появится после сборки workflow или `SKIP_WINDOWS=1 ./scripts/build_all.sh`.

### Windows 10/11

Запустите `releases/zato-pereveli-studio_1.0.0_x64-setup.exe` и следуйте инструкциям
установщика. Установщик использует WebView2 download bootstrapper: на Windows 11
Runtime уже установлен, на Windows 10 он скачивается при установке (нужен интернет).

## Сборка из исходников

Требования: Node.js 20+, Rust 1.92+, для Debian — `libwebkit2gtk-4.1-dev`,
`libgtk-3-dev`, `libayatana-appindicator3-dev`, `librsvg2-dev`, `libssl-dev`,
`build-essential`.

```bash
npm ci
npm run tauri dev                # режим разработки
npx tauri build --bundles deb,appimage   # Debian + AppImage
```

Windows-установщик рекомендуется собирать на Windows-раннере:

```bash
npx tauri build --bundles nsis
```

Кросс-компиляция из Linux возможна, но не является основным путём:

```bash
rustup target add x86_64-pc-windows-msvc
cargo install cargo-xwin
npx tauri build --runner cargo-xwin --target x86_64-pc-windows-msvc --bundles nsis
```

Готовые файлы складываются в `releases/`:

- `releases/zato-pereveli-studio_1.0.0_amd64.deb` — установщик Debian;
- `releases/zato-pereveli-studio_1.0.0_amd64.AppImage` — AppImage для Linux updater;
- `releases/zato-pereveli-studio_1.0.0_x64-setup.exe` — установщик Windows (NSIS).

## Архитектура

- `src-tauri/src/stitcher.rs` — натуральная сортировка, Lanczos3, склейка.
- `src-tauri/src/cleaner.rs` — кисть, штамп, умная маска, inpainting-диффузия.
- `src-tauri/src/exporter.rs` — поиск пробелов по дисперсии строк, JPEG, ZIP.
- `src-tauri/src/render.rs` — рендер фигур и текста системными шрифтами при экспорте.
- `src-tauri/src/project.rs` — сохранение и загрузка `.zpproj`.
- `src-tauri/src/stitcher.rs` — импорт, определение формата по сигнатуре, ошибки страниц.
- `src-tauri/src/ai.rs` — Ollama, OpenAI, OpenRouter, Anthropic, Gemini, vision-перевод.
- `src-tauri/src/ai_settings.rs` — провайдеры, роли моделей, атомарные настройки.
- `src-tauri/src/secrets.rs` — API-ключи в системном хранилище.
- `src/components/CanvasStage.tsx` — Konva-холст, тайлы, инструменты, трансформации.
- `src/App.tsx` — состояние, история, слои, чат, экспорт.

## Готовые установочные пакеты

В папке `releases/` лежат артефакты с проверенными метаданными и контрольными суммами:

| Файл | Платформа | Размер | Статус |
| --- | --- | --- | --- |
| `zato-pereveli-studio_1.0.0_amd64.deb` | Debian 13 / amd64 | ~3,0 МБ | метаданные и checksum проверены |
| `zato-pereveli-studio_1.0.0_x64-setup.exe` | Windows 10/11 / x64 | ~3,0 МБ | payload x64 и WebView2 проверены; запуск не выполнялся |
| `zato-pereveli-studio_1.0.0_amd64.AppImage` | Linux / amd64 | ~92 МБ | ELF и headless-запуск проверены |

Контрольные суммы — в `releases/SHA256SUMS.txt`.

Полная пересборка Linux-артефактов:

```bash
SKIP_WINDOWS=1 ./scripts/build_all.sh
```

Проверка релиза:

```bash
python3 scripts/verify_release.py
```

## Обновления

Приложение поддерживает Tauri updater. Production-ключ и endpoint задаёт владелец
проекта вне репозитория; без них сборка остаётся неподписанной, а обновления
отключены. Инструкции: [docs/UPDATER.md](docs/UPDATER.md).

## Документация

- [docs/RELEASE.md](docs/RELEASE.md) — порядок выпуска;
- [docs/WINDOWS.md](docs/WINDOWS.md) — проверки Windows и smoke-test;
- [docs/UPDATER.md](docs/UPDATER.md) — ключи, подпись, latest.json;
- [docs/TESTING.md](docs/TESTING.md) — тесты и результаты;
- [docs/SCREENSHOTS.md](docs/SCREENSHOTS.md) — как снимать скриншоты.

## Лицензия

Проект распространяется как свободное программное обеспечение. Сторонние библиотеки
(Tauri, WebKitGTK, React, Konva, Rust-крейты) сохраняют свои лицензии.
