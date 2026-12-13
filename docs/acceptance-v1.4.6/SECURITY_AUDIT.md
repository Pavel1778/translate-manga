# Security audit v1.4.6

## Секреты

- AI-ключи и MT-ключи хранятся в OS keyring (`ai_key_*`, id `mt-*`).
- Legacy `zps-mt-key-*` мигрируют при открытии панели; удаление только после
  успешной записи в keyring.
- `redact_secrets` удаляет `gsk_`, `sk-`, `AIza`, `xoxb-`, `ghp_`,
  `github_pat_`; тест `provider_secrets_are_redacted_from_errors`.
- `verify_release.py --config-only`: 15/15, включая поиск ключей и секретов.
- В git нет `.key`, `.pem`, `.env`, `id_rsa`.

## IPC и файловая система

- `validate_language_code`: `[a-z]{2,3}`, иначе `../` невозможен.
- `validate_download_url`: только `https://argos-net.com/`,
  `github.com/`, `raw.githubusercontent.com/`, `objects.githubusercontent.com/`.
- `MAX_TRANSLATE_CHARS = 500_000`, `MAX_GLOSSARY_TERMS = 1000`,
  `MAX_GLOSSARY_TERM_CHARS = 200`.
- `project.json` ограничен 64 МБ до чтения.
- `export` использует `create_new` (JPEG/PNG/ZIP/CBZ/PSD); непустая папка
  отклоняется.
- `export scale` ограничен 0.1–4.0, защита от OOM по IPC.
- Архив: traversal/absolute/drive/ADS/duplicate/symlink запрещены; лимиты
  512 МБ архив, 64 МБ запись, 512 МБ суммарно, 4096 записей, 1000 страниц.
- OCR-координаты клампятся к странице; язык OCR не исполняется как shell.

## Внешние запросы

- Пользовательский текст уходит провайдеру только по явному действию
  (кнопка/команда).
- Offline MT не создаёт HTTP-клиент.
- `available_models` использует фиксированный индекс Argos; установка
  ограничена официальными хостами.

## Updater

- Updater не подписан production-ключом. **BLOCKED**, безопасным не
  заявляется.

## Зависимости

- `npm audit --audit-level=high`: 0 vulnerabilities.
- `cargo audit` в окружении отсутствует (`no such command: audit`) —
  **BLOCKED**; версии зафиксированы `Cargo.lock`.
- Новые тяжёлые OCR/MT зависимости не добавлялись; RapidOCR/tessdata_best не
  интегрированы.

## Ограничения

- Keyring-среда песочницы не гарантирует Secret Service; ошибки keyring
  показываются пользователю, ключ можно передать в памяти.
- Windows ACL/NSIS не проверялись.
