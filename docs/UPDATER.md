# Updater

## Текущее состояние

- `tauri-plugin-updater` и `tauri-plugin-process` подключены в Rust и frontend.
- Capabilities: `updater:default`, `process:default`.
- В базовой конфигурации updater **выключен**: `pubkey: ""`, `endpoints: []`.
  Плагин всё равно инициализируется, поэтому приложение не падает на старте.
- Production-конфигурация генерируется из
  `src-tauri/tauri.updater.template.json` скриптом `scripts/configure_updater.py`.
- Production-ключ не создавался и не коммитился.
- `latest.json` и `.sig` не публиковались.
- Staging-тест подготовлен, но не выполнен.

Это сделано намеренно: production private key должен создать владелец проекта
вне репозитория. Development-ключ для production не используется.

## Ключи

Владелец проекта выполняет **вне репозитория**:

```bash
npx tauri signer generate -- -w ~/.tauri/zato-pereveli.key
```

Команда создаёт:

- `~/.tauri/zato-pereveli.key` — приватный ключ, хранить в менеджере секретов;
- `~/.tauri/zato-pereveli.key.pub` — публичный ключ.

Публичный ключ добавляется в GitHub Secrets как `TAURI_UPDATER_PUBKEY`.
Приватный ключ — как `TAURI_SIGNING_PRIVATE_KEY` (содержимое или путь, доступный
раннеру). Пароль — `TAURI_SIGNING_PRIVATE_KEY_PASSWORD`.

Endpoint добавляется как `TAURI_UPDATER_ENDPOINT`.

Ни один из этих секретов не должен попадать в git. `.gitignore` исключает
`*.key`, `*.pem`, `.env*` и `src-tauri/tauri.production.conf.json`.

## Конфигурация

Шаблон:

```json
{
  "bundle": { "createUpdaterArtifacts": true },
  "plugins": {
    "updater": {
      "pubkey": "__TAURI_UPDATER_PUBKEY__",
      "endpoints": ["__TAURI_UPDATER_ENDPOINT__"],
      "windows": { "installMode": "passive" }
    }
  }
}
```

Генерация:

```bash
export TAURI_UPDATER_PUBKEY="..."
export TAURI_UPDATER_ENDPOINT="https://releases.example.com/latest.json"
python3 scripts/configure_updater.py
```

Скрипт отказывается от placeholder-значений, не-base64 pubkey, HTTP и localhost
без `--allow-insecure`.

## Платформы

- **Windows**: NSIS installer, updater устанавливает обновление в режиме
  `passive`. Приложение закрывается перед установкой.
- **Linux**: обновляется **только AppImage**. DEB-пакет не поддерживает
  самообновление; пользователи DEB обновляются через пакетный менеджер.
- **macOS**: не входит в релиз 1.0.0.

## latest.json

```json
{
  "version": "1.0.1",
  "notes": "Зато Перевели Studio 1.0.1",
  "pub_date": "2026-12-02T00:00:00+00:00",
  "platforms": {
    "linux-x86_64": {
      "signature": "<contents of AppImage.sig>",
      "url": "https://.../zato-pereveli-studio_1.0.1_amd64.AppImage"
    },
    "windows-x86_64": {
      "signature": "<contents of setup.exe.sig>",
      "url": "https://.../zato-pereveli-studio_1.0.1_x64-setup.exe"
    }
  }
}
```

`signature` — именно содержимое `.sig`, не путь и не URL.

Сборка:

```bash
python3 scripts/generate_latest_json.py \
  --version 1.0.1 \
  --base-url "https://github.com/Pavel1778/translate-manga/releases/download/v1.0.1" \
  --artifact "linux-x86_64=...AppImage" \
  --artifact "windows-x86_64=...setup.exe" \
  --output releases/latest.json
```

Скрипт проверяет наличие `.sig` и base64-формат подписи.

## Поведение

- Нет обновления: сервер отвечает `204 No Content` (dynamic endpoint) или
  `latest.json` содержит ту же версию.
- Сервер недоступен: `check()` завершается ошибкой; приложение продолжает работу,
  ошибка пишется в console и не блокирует редактор.
- Подпись не совпадает: установка отклоняется updater-плагином.
- Downgrade по умолчанию запрещён (сравнение версий).
- TLS обязателен; HTTP допускается только для staging.

## Frontend

`src/lib/updater.ts`:

- в production через 8 секунд после старта вызывает `check()`;
- при наличии обновления показывает подтверждение;
- после согласия — `downloadAndInstall()` и `relaunch()`;
- ошибки не прерывают работу приложения.

В dev-режиме проверка не выполняется.

## Staging-тест

```bash
export STAGING_PRIVATE_KEY_PATH=/secure/staging.key
export STAGING_PUBKEY="<staging public key>"
export STAGING_BASE_URL=http://127.0.0.1:8787
./scripts/staging-update-test.sh --check
./scripts/staging-update-test.sh --run
```

`--run` собирает 1.0.0 и 1.0.1, подписывает оба AppImage staging-ключом,
поднимает локальный feed, запускает 1.0.0 под `xvfb-run`, подтверждает диалог
через `xdotool`, проверяет обновление до 1.0.1 и сохранность sentinel-файла
пользовательских данных.

Скрипт отказывается работать с нелокальным endpoint и не публикует релизы.
В текущем окружении staging-тест имеет статус **BLOCKED**: нет staging-ключа,
`xvfb-run` и `xdotool`.

## Проверки, которые уже выполнены

| Проверка | Статус |
| --- | --- |
| Плагины компилируются | PASS (`cargo check`) |
| Capabilities добавлены | PASS |
| Базовая сборка не падает без updater | PASS (headless AppImage startup) |
| Шаблон конфигурации валиден | PASS (`verify_release.py --config-only`) |
| Генератор конфигурации отклоняет placeholder | PASS |
| Генератор latest.json проверяет подпись | PASS (на тестовом манифесте) |
| Production pubkey/private key | BLOCKED (создаёт владелец) |
| Реальное обновление приложения | NOT TESTED |
