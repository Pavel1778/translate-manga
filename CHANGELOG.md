# Changelog

Все заметные изменения проекта. Формат — [Keep a Changelog](https://keepachangelog.com/ru/1.1.0/),
версии — [SemVer](https://semver.org/lang/ru/).

## [Unreleased]

### Добавлено

- Надёжный импорт главы: определение формата по сигнатуре, поддержка JPG/JPEG/PNG/WEBP/GIF/BMP/TIFF/AVIF.
- Пропуск повреждённых страниц с отчётом «загружено / ошибок / предупреждений».
- Рекурсивный импорт подпапок.
- Панель страниц с ленивыми миниатюрами и переходом к странице.
- Универсальная система ИИ-провайдеров: Ollama, OpenAI, OpenRouter, Anthropic, Gemini,
  пользовательский OpenAI-совместимый API.
- Управление подключениями: добавление, редактирование, удаление, переключение.
- Проверка подключения реальным запросом списка моделей.
- Модели для задач: чат, перевод текста, перевод по изображению.
- Хранение API-ключей в системном хранилище секретов (`keyring`), а не в localStorage.
- Тесты с mock HTTP-сервером для OpenAI, Ollama, Anthropic и Gemini.

### Изменено

- `open_chapter` принимает `recursive`.
- `Document` хранит метаданные страниц; добавлена команда `page_thumbnail`.
- Настройки ИИ хранятся в `ai-settings.json` без ключей; ключи — отдельно в keychain.
- Режим агента явно ограничен Ollama и OpenAI-совместимыми провайдерами.
- Удалена неиспользуемая зависимость `imageproc`.

### Безопасность

- API-ключи не попадают в проекты, экспорт и обычные настройки.
- Gemini-ключ передаётся заголовком `x-goog-api-key`.
- Ошибки не содержат значения ключей.

### Исправлено

- Падение приложения на старте, если `plugins.updater` отсутствует: базовая
  конфигурация теперь явно отключает updater (`pubkey: ""`, `endpoints: []`).
- Сериализация `ChatOutcome` приведена к `tool_calls`, как ожидает frontend.

### Известные ограничения

- Архив старого парсера в репозитории отсутствует; его анализ не выполнялся.
- Реальные облачные API не вызывались; проверены mock-серверы.
- Реальная пользовательская папка с мангой не импортировалась; проверены синтетические наборы.
- Windows runtime не проверялся.
- Production updater key не создавался.

## [1.0.0] — 2026-12-02

### Добавлено

- Кроссплатформенная студия сканлейта: сборка главы, очистка фона, фигуры, текст,
  локальный ИИ-перевод и экспорт для ReadManga.
- Тайловый холст, история отмены/повтора, проект `.zpproj`, автосохранение.
- Tauri updater plugin и конфигурационный шаблон production-обновлений
  (`src-tauri/tauri.updater.template.json`).
- Скрипты `configure_updater.py`, `generate_latest_json.py`, `merge_latest_json.py`,
  `verify_release.py`, `set_version.py`.
- CI-workflow для frontend, Rust на Linux и Windows, проверки конфигурации релиза.
- Release-workflow с раздельными job для Linux и Windows, подписью updater-артефактов
  (только при наличии secrets) и публикацией только после успешных тестов.
- Reproducible Windows smoke-test (`scripts/windows-smoke-test.ps1`).
- Staging-сценарий обновления (`scripts/staging-update-test.sh`).

### Изменено

- `bundle.targets` дополнен `appimage` — Linux updater работает только с AppImage.
- NSIS остаётся `installMode: currentUser`; WebView2 ставится через стандартный
  `downloadBootstrapper` (значение по умолчанию Tauri).
- `build_all.sh` использует `npm ci`, собирает DEB + AppImage и запускает
  `verify_release.py`.
- `package_linux.py` / `package_windows.py` берут версию из `tauri.conf.json`.
- README и документация приведены в соответствие с фактическим состоянием проверок.

### Исправлено

- Переполнение `u32` в `crop_vertical` при больших значениях обрезки.
- Неатомарная запись `clean.png` и `original.jpg`: теперь используется временный файл
  и переименование, чтобы не оставить частично записанный проект.
- `cargo fmt --check` теперь проходит.
- Удалена неиспользуемая функция `value_i32` (предупреждение `dead_code`).
- `vite` обновлён до 6.4.6: `npm audit --audit-level=high` — 0 уязвимостей.

### Безопасность

- Добавлен Content Security Policy для production и отдельный `devCsp`.
- Добавлены capability-разрешения `updater:default` и `process:default`.
- `.gitignore` исключает приватные ключи, `.env` и сгенерированный
  `src-tauri/tauri.production.conf.json`.
- Проверка релиза сканирует отслеживаемые файлы на приватные ключи и токены.

### Известные ограничения

- Windows-установщик **не запускался** в этом окружении: проверены конфигурация,
  PE-заголовки, x64-payload, NSIS-стаб и наличие WebView2-ссылки. Runtime-сценарии
  установки/запуска/удаления требуют отдельного запуска на Windows.
- Production-ключ updater не создавался. Подпись и `latest.json` не публиковались.
- AppImage ещё не добавлен в `releases/`; он собирается workflow и локальным
  `build_all.sh` при следующей сборке.
- Staging-тест обновления подготовлен, но не выполнен: нет staging-ключа и
  графической среды.
- Кодовая подпись Windows (Authenticode) не настроена.
