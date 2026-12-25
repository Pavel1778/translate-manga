# Persistence release readiness

Локальная подготовка к публикации инфраструктурных изменений OpenHands.
Публикация (push) **не выполнялась** и требует отдельного разрешения.

## 1. Что публикуется

Пять коммитов в `main` (четыре инфраструктурных и документация результатов):

| Коммит | Содержание |
|---|---|
| `91dc30c` | `.openhands/hooks.json` (SessionStart → setup.sh), `setup.sh` (persistent Redis dir), `docs/PERSISTENCE_AND_MCP_AUDIT.md` |
| `4954472` | Уточнение документации по свежей sandbox |
| `b423bed` | Усиление `setup.sh` и раздел release readiness |
| `01bbbf5` | Проверка запущенного Redis до создания каталога |
| текущий | Результаты публикации и проверки новой sandbox |

Файлы, входящие в публикацию:

- `.openhands/hooks.json` — новый, 14 строк.
- `.openhands/setup.sh` — persistent Redis dir и hardening
  (права `700`, проверка `dir`, `timeout` для apt, код возврата 1 при недоступном Redis,
  проверка уже запущенного Redis до создания каталога).
- `docs/PERSISTENCE_AND_MCP_AUDIT.md` — фактическая архитектура и тесты.
- `docs/PERSISTENCE_RELEASE_READINESS.md` — этот документ.

## 2. Что не публикуется

Вне репозитория и в коммиты не попадает:

- `/workspace/.openhands-backup/settings-before.json` — резервная копия настроек Cloud.
- `/workspace/.openhands-memory/memory.jsonl` — пользовательская память.
- `/workspace/.openhands-redis/` — AOF и pid/log.
- `/mnt/data` — временный каталог.
- Любые токены, ключи, `session_api_key`.

Проверка перед push: `git status` чист, `git diff origin/main..HEAD` содержит только
перечисленные файлы, secret-scan пуст.

## 3. Почему нужен push

Новый sandbox создаёт новый volume и клонирует `origin/main`. Пока коммиты не в
`origin/main`, в новой sandbox нет `.openhands/hooks.json`, поэтому bootstrap не
запускается. Платформенного поля hooks нет (`/api/v1/settings/schema` не содержит
`hooks`/`hook_config`), а repository customization в этой сборке не срабатывает.
Единственный поддерживаемый и проверенный механизм — репозиторный `hooks.json`.

## 4. Риски публикации

- `SessionStart`-хук запускает `setup.sh` в каждой беседе: при отсутствии Redis
  выполняется `apt-get install` (несколько секунд, нужна сеть).
- Скрипт использует `sudo` для установки пакета и создания `/mnt/data`.
- При недоступном Redis хук вернёт код 1; `SessionStart` не блокирует сессию,
  но событие будет помечено как неуспешное.
- Хук не удаляет данные и не перезаписывает AOF; при уже запущенном Redis с другим
  `dir` только предупреждает.
- Изменения затрагивают только dev-инфраструктуру; код приложения не меняется.

## 5. Проверка перед push

```bash
cd /workspace/project/translate-manga
git status -sb                      # clean, ahead N
git diff --stat origin/main..HEAD   # только ожидаемые файлы
bash -n .openhands/setup.sh && sh -n .openhands/setup.sh
python3 -c "import json;json.load(open('.openhands/hooks.json'))"
grep -rInE 'ghp_[A-Za-z0-9]{20,}|github_pat_[A-Za-z0-9_]{20,}|sk-[A-Za-z0-9]{20,}' \
  .openhands docs/PERSISTENCE_AND_MCP_AUDIT.md docs/PERSISTENCE_RELEASE_READINESS.md
```

## 6. Проверка после push

1. Создать новую беседу с репозиторием `Pavel1778/translate-manga`, ветка `main`.
2. Убедиться, что в новой sandbox есть `.openhands/hooks.json`.
3. Проверить событие `HookExecutionEvent` типа `SessionStart` с командой
   `bash .openhands/setup.sh` и `exit_code=0`.
4. `redis-cli -h 127.0.0.1 ping` → `PONG`.
5. `ls -ld /mnt/data` → каталог существует.
6. Filesystem MCP: `list_allowed_directories` → `/workspace /tmp /mnt/data`.
7. Memory MCP: `/proc/<pid>/environ` содержит
   `MEMORY_FILE_PATH=/workspace/.openhands-memory/memory.jsonl`.
8. Повторный запуск `bash .openhands/setup.sh` → `redis already running`, rc=0.

## 7. Откат

- Достаточно revert-коммита в `main`; данные Redis и Memory не затрагиваются.
- Ручное восстановление окружения: `bash .openhands/setup.sh`.
- Настройки Cloud восстанавливаются из
  `/workspace/.openhands-backup/settings-before.json` (не публиковать).

## 8. Статус публикации (2026-12-10)

- Push выполнен: `77f31ea..01bbbf5 main -> main`, без force.
- `HEAD` = `origin/main` = `01bbbf5`; рабочее дерево чистое; blob SHA файлов
  совпадают с GitHub.
- Проверка после push в новой sandbox `48yLU5YW…` (новая беседа):
  - `.openhands/hooks.json` есть в клоне;
  - `HookExecutionEvent` `SessionStart`, `exit_code=0`, stdout
    `[setup] installing redis-server`, `redis started`, `created /mnt/data`;
  - `redis-cli ping` → `PONG`;
  - `/mnt/data` существует;
  - Filesystem MCP: `/workspace /tmp /mnt/data`;
  - Memory MCP: `MEMORY_FILE_PATH=/workspace/.openhands-memory/memory.jsonl`.
- Остаётся: Browser MCP требует Chrome extension; системные пакеты и `/mnt/data`
  по-прежнему эфемерны и пересоздаются хуком при каждом старте.
- Готовность: PUSHED AND VERIFIED.
