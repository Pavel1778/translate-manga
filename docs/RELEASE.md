# Release process

Ветка релиза: `release/v1.0.0-hardening`. Ветка `main` не изменяется в рамках
hardening-работы.

## 1. Предварительные условия

- Node.js 22+, Rust stable, Linux-зависимости Tauri.
- Для Windows-сборки — Windows 10/11 x64 или GitHub Actions `windows-latest`.
- Для production updater — ключи, созданные владельцем проекта **вне репозитория**.

## 2. Синхронизация версии

```bash
python3 scripts/set_version.py 1.0.0
```

Скрипт обновляет `package.json`, `src-tauri/Cargo.toml` и
`src-tauri/tauri.conf.json`. Версия должна совпадать во всех трёх файлах.

## 3. Обязательные проверки

```bash
npm ci
npm run build
npm audit --audit-level=high

cd src-tauri
cargo fmt --check
cargo check --locked
cargo test --lib --locked
cd ..

python3 scripts/verify_release.py --config-only
```

Все проверки должны завершиться успешно. `npm audit` должен показывать
`found 0 vulnerabilities`.

## 4. Production updater

Публичный ключ и endpoint задаются только через окружение:

```bash
export TAURI_UPDATER_PUBKEY="<public key from the owner>"
export TAURI_UPDATER_ENDPOINT="https://<host>/latest.json"
python3 scripts/configure_updater.py
```

Скрипт:

- отказывается работать с placeholder-значениями;
- проверяет, что pubkey похож на minisign public key;
- требует HTTPS и не разрешает localhost без `--allow-insecure`;
- пишет `src-tauri/tauri.production.conf.json` (файл в `.gitignore`).

Приватный ключ **никогда** не коммитится. Для подписи используется:

```bash
export TAURI_SIGNING_PRIVATE_KEY="<path or content>"
export TAURI_SIGNING_PRIVATE_KEY_PASSWORD="<optional>"
npx tauri build --bundles deb,appimage \
  --config src-tauri/tauri.production.conf.json
```

Без этих переменных собираются неподписанные артефакты, и updater не публикуется.

## 5. Сборка артефактов

```bash
# Linux: DEB + AppImage
npx tauri build --bundles deb,appimage
python3 scripts/package_linux.py
python3 scripts/package_appimage.py

# Windows: NSIS (на Windows-раннере)
npx tauri build --bundles nsis
python3 scripts/package_windows.py
```

Для локальной полной сборки:

```bash
SKIP_WINDOWS=1 ./scripts/build_all.sh
```

## 6. latest.json

```bash
python3 scripts/generate_latest_json.py \
  --version 1.0.0 \
  --notes "Зато Перевели Studio 1.0.0" \
  --base-url "https://github.com/Pavel1778/translate-manga/releases/download/v1.0.0" \
  --artifact "linux-x86_64=releases/zato-pereveli-studio_1.0.0_amd64.AppImage" \
  --artifact "windows-x86_64=releases/zato-pereveli-studio_1.0.0_x64-setup.exe" \
  --output releases/latest.json
```

Скрипт требует существующие `.sig`-файлы и проверяет, что подпись — base64.
Для staging допускается `--allow-http`.

## 7. Проверка артефактов

```bash
python3 scripts/verify_release.py --version 1.0.0
```

Проверяются:

- версии во всех конфигурациях;
- `installMode=currentUser`, WebView2, CSP, updater-шаблон;
- `SHA256SUMS.txt` и все артефакты;
- DEB: `Version`, `Architecture`, зависимости Debian 13, отсутствие dev-файлов;
- EXE: NSIS-стаб, x64-payload, WebView2 reference;
- AppImage: ELF-сигнатура;
- отсутствие приватных ключей и высокоточных секретов в git.

`BLOCKED` означает, что проверка невозможна в текущем окружении (например, нет
AppImage или production-подписи), и не считается успешной проверкой.

## 8. Публикация

Публикация выполняется **только** после отдельного разрешения владельца:

```bash
git tag v1.0.0
git push origin v1.0.0
```

Тег запускает `.github/workflows/release.yml`. Workflow:

1. прогоняет тесты и `verify_release.py --config-only`;
2. собирает Linux DEB/AppImage и Windows NSIS;
3. подписывает updater-артефакты только при наличии secrets;
4. собирает `latest.json` и `SHA256SUMS.txt`;
5. публикует GitHub Release только после успешных build-job.

Workflow не публикует ничего при падении тестов или сборки. Если для тега нет
подписанного `latest.json` (не настроены production secrets), публикация
останавливается с ошибкой: неподписанный релиз не считается production-ready.

## 9. Откат

- Удалить неудачный GitHub Release и тег.
- Вернуть предыдущую версию в трёх конфигурационных файлах.
- Пересобрать и опубликовать заново.
- Не удалять старые артефакты и историю Git.

## 10. Текущий статус

| Шаг | Статус |
| --- | --- |
| Версии синхронизированы | PASS |
| Frontend build | PASS |
| npm audit high | PASS (0) |
| Rust fmt/check/test | PASS |
| Rust unit tests | PASS (55) |
| Импорт: форматы, повреждённые файлы, рекурсия | PASS (синтетические наборы) |
| AI: mock HTTP OpenAI/Ollama/Anthropic/Gemini | PASS |
| AI: реальные облачные API | NOT TESTED |
| Реальная папка манги | NOT TESTED |
| Архив старого парсера | BLOCKED (отсутствует) |
| DEB метаданные и checksums | PASS |
| Windows runtime | NOT TESTED |
| Production updater key | BLOCKED (ключ создаёт владелец) |
| AppImage в releases/ | PASS (ELF + headless startup) |
| Staging update test | BLOCKED (нет staging-ключа и GUI) |
| Публикация | NOT PERFORMED |

## Обязательная проверка больших проектов перед релизом

**NOT TESTED:** на машине не менее 16 ГБ RAM, с достаточным свободным местом
и отдельными синтетическими данными, создать проект ровно 250 000 000 пикселей,
сохранить, закрыть приложение, открыть проект и сверить размеры, оба слоя и
контрольные пиксели. Проверить отказ сохранения изображения большего лимита и
неизменность предыдущего сохранения. Зафиксировать ОС, RAM, версии, размеры,
свободное место и результат PASS/FAIL. Остановить тест при нехватке памяти или
места; 16 ГБ — условие стенда, а не гарантия отсутствия OOM. Тест заголовка и
уменьшенный тест границ в CI не заменяют полноценный большой roundtrip.
