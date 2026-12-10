# Persistence and MCP audit

Проверено в OpenHands Cloud sandbox 2026-12-09/10 (несколько пересозданий контейнера).
Документ фиксирует только подтверждённые факты; всё непроверенное помечено явно.

## TL;DR

- `/workspace` — persistent volume, переживает пересоздание sandbox.
- Корень `/`, пакеты ОС и `/mnt/data` — эфемерны.
- MCP-серверы запускаются на каждую беседу (дети agent-server), а не один раз на sandbox.
- `SessionStart`-хук выполняется **до** старта MCP-серверов (замер: 04:56:28.9 и 04:56:29.4).
- Bootstrap реализован через `.openhands/hooks.json` + `.openhands/setup.sh`.
- Redis: AOF в `/workspace/.openhands-redis`, восстановление проверено.
- Memory: `MEMORY_FILE_PATH=/workspace/.openhands-memory/memory.jsonl` задан в Cloud settings,
  запись через MCP проверена.
- Filesystem: `/workspace /tmp /mnt/data`, `/mnt/data` создаётся хуком до старта MCP.
- Browser MCP в headless не работает без Chrome extension; использовать Playwright.

## 1. Архитектура persistence

| Путь | Тип | Переживает пересоздание |
|---|---|---|
| `/workspace` (`/dev/nvme0n2`) | persistent volume | да |
| `/workspace/.openhands-redis` | данные Redis (AOF) | да |
| `/workspace/.openhands-memory/memory.jsonl` | память Memory MCP | да |
| `/` (overlay) | эфемерный слой контейнера | нет |
| `/usr/bin/redis-server` | системный пакет | нет |
| `/mnt/data` | обычный каталог в эфемерном слое | нет |
| `/tmp` | эфемерный | нет |

Проверено на пересозданиях 22:40, 04:04, 04:51: каждый раз новый `PID 1` и hostname,
`/workspace` сохранялся (AOF-каталог от 22:53 и `memory.jsonl` от 22:54 на месте),
пакет Redis и `/mnt/data` исчезали.

## 2. Bootstrap

Файлы:

- `.openhands/setup.sh` — идемпотентный скрипт: ставит `redis-server`, если его нет,
  создаёт `/mnt/data`, поднимает Redis из `/workspace/.openhands-redis`, создаёт
  `/workspace/.openhands-memory`.
- `.openhands/hooks.json` — регистрирует `session_start` → `bash .openhands/setup.sh`.

Формат соответствует документации: https://docs.openhands.dev/openhands/usage/customization/hooks.md
(ключ `session_start`, поле `command`, `timeout`).

Подтверждено:

- Приложение читает `.openhands/hooks.json` из рабочей папки и включает хук в `hook_config`
  беседы (проверено по `meta.json` тестовой беседы: `session_start -> bash .openhands/setup.sh`).
- `SessionStart`-хук реально выполняется: `HookExecutionEvent`, `success=true`, `exit_code=0`,
  stdout `[setup] redis already running` и `[setup] created /mnt/data`.
- Хук выполняется до старта MCP: 04:56:28.9 против 04:56:29.4, поэтому `/mnt/data`
  успевает попасть в разрешённые корни Filesystem MCP.
- Повторный запуск идемпотентен: `[setup] redis already running`, дублей Redis нет.
- `setup.sh` совместим и с `bash`, и с `sh` (dash); `source` в нём не используется.

Усиление после аудита 2026-12-10:

- каталог `/workspace/.openhands-redis` создаётся с правами `700`;
- уже запущенный Redis проверяется до создания каталога, чтобы рабочий сервер
  не считался сбоем при недоступном `ZPS_REDIS_DIR`;
- если Redis уже запущен с другим `dir`, скрипт пишет предупреждение и не убивает процесс;
- `apt-get` ограничен `timeout 120`, чтобы хук не висел до общего таймаута;
- при недоступном Redis скрипт завершается с кодом `1` (SessionStart не может блокировать
  сессию, поэтому это безопасно и делает сбой видимым).

Проверено на трёх сценариях:

1. Новая беседа в той же sandbox (тот же `/workspace`) — `hooks.json` присутствует,
   хук выполнился, `/mnt/data` создан, Memory и Filesystem MCP получили новый конфиг.
2. Новая беседа в новой sandbox до публикации — `hooks.json` **отсутствовал**
   (клон из `origin/main`), `/mnt/data` и `redis-server` отсутствовали.
3. После публикации (`01bbbf5`) новая беседа в новой sandbox `48yLU5YW…`:
   `hooks.json` есть в клоне, `HookExecutionEvent` `SessionStart`, `exit_code=0`,
   stdout `[setup] installing redis-server`, `redis started`, `created /mnt/data`;
   `redis-cli ping → PONG`; `/mnt/data` существует; Filesystem MCP вернул
   `/workspace /tmp /mnt/data`; Memory MCP использует
   `/workspace/.openhands-memory/memory.jsonl`.

Следствие: после push автобутстрап работает и для brand-new sandbox.

## 3. Redis

- Версия: 8.0.2 (Debian package, ставится при bootstrap).
- `bind 127.0.0.1`, `protected-mode yes`, `appendonly yes`, `appendfsync everysec`.
- Каталог: `/workspace/.openhands-redis` (700), pid и log там же.
- Один активный процесс на `127.0.0.1:6379`; повторный bootstrap второй не создаёт.
- AOF: `appendonly.aof.1.base.rdb`, `appendonly.aof.1.incr.aof`, `appendonly.aof.manifest`
  пережили пересоздание sandbox и были проиграны при старте (`DBSIZE` совпал).
- Проверено: SET → GET → DEL через Redis MCP; данные переживают restart процесса
  и пересоздание sandbox (каталог на `/workspace`).

## 4. Memory MCP

- Сервер: `@modelcontextprotocol/server-memory` (2.x), файл `memory.jsonl`.
- По умолчанию пишет в каталог npx-пакета; `MEMORY_FILE_PATH` читается при старте.
- В Cloud settings (`POST /api/v1/settings`, `agent_settings_diff.mcp_config.memory.env`)
  задано `MEMORY_FILE_PATH=/workspace/.openhands-memory/memory.jsonl`.
- Проверено на новом MCP-процессе: `/proc/<pid>/environ` содержит нужный путь.
- Сквозной тест через реальный MCP: create_entities → файл вырос до 105 байт →
  delete_entities → файл снова 1 байт. Данные не терялись.
- Внимание: `POST /api/v1/settings` с частичным `mcp_config` заменяет весь объект
  `mcp_config`, поэтому отправлять нужно полный набор серверов (см. раздел 8).

## 5. Filesystem MCP

- Аргументы: `-y @modelcontextprotocol/server-filesystem /workspace /tmp /mnt/data`.
- Корни фиксируются при старте процесса.
- `/mnt/data` создаётся `SessionStart`-хуком до старта MCP, поэтому попадает в корни.
- Проверено живым вызовом: `Allowed directories: /workspace /tmp /mnt/data`.
- Проверено write_file → read_text_file для `/mnt/data/zps-probe.txt`, файл затем удалён.
- Доступ к `/workspace` сохраняется.

## 6. Browser MCP

- `@browsermcp/mcp` требует установленное Chrome-расширение и подключённый браузер.
- В headless-песочнице расширения нет: `No browser is connected`.
- Рабочая альтернатива — Playwright MCP с `/usr/bin/chromium` (проверено: page, title, screenshot).
- Browser MCP оставлен включённым, но помечен как ограничение среды.

## 7. Матрица MCP

| MCP | Статус | Проверка |
|---|---|---|
| Time | PASS | `get_current_time` |
| Sequential Thinking | PASS | tool call |
| Playwright | PASS | `data:` URL, title, screenshot |
| Redis | PASS | SET/GET/DEL через MCP |
| Memory | PASS (после смены конфига) | create/delete через MCP, файл на `/workspace` |
| Fetch | PASS | `https://example.com` |
| Everything | PASS | `get_sum` |
| Browser MCP | FAIL (среда) | нет Chrome extension |
| Filesystem | PASS (после хука) | 3 корня, write/read |
| Firecrawl | PASS | `credit_usage`, 0 кредитов |

## 8. Конфигурация MCP

Изменено только Memory (`env.MEMORY_FILE_PATH`). Остальные 9 серверов сохранены
без изменений. При обновлении настроек через API отправляйте полный `mcp_config`:

```json
{
  "agent_settings_diff": {
    "mcp_config": {
      "memory": {
        "command": "npx",
        "args": ["-y", "@modelcontextprotocol/server-memory"],
        "env": {"MEMORY_FILE_PATH": "/workspace/.openhands-memory/memory.jsonl"},
        "enabled": true
      }
    }
  }
}
```

Этот пример корректен только при полном наборе серверов в `mcp_config`; частичный
объект удалит остальные серверы. Резервная копия настроек:
`/workspace/.openhands-backup/settings-before.json` (вне репозитория).

## 9. Реальные тесты

- Пересоздание sandbox: наблюдалось 3 раза (22:40, 04:04, 04:51) — persistence подтверждён.
- Свежая sandbox (новая беседа, новый volume): без push хука нет —
  `ls: cannot access '.openhands/hooks.json'`, `no-redis`, `/mnt/data` отсутствует.
- Новая беседа в существующей sandbox: хук выполнился (`exit 0`, `[setup] created /mnt/data`),
  Memory MCP записал в `/workspace/.openhands-memory/memory.jsonl` (105 байт), затем удалил
  запись (файл 1 байт); Filesystem MCP вернул `/workspace /tmp /mnt/data` и записал/прочитал
  `/mnt/data/zps-probe.txt`.
- MCP-серверы запускаются на каждую беседу: новые процессы Memory/Filesystem появились
  в 04:56:29 с `MEMORY_FILE_PATH` в окружении.
- Bootstrap: запуск в чистой sandbox, повторный запуск, `exit 0`.
- Redis: restart процесса, восстановление AOF, MCP SET/GET/DEL.
- Memory: запись/чтение/удаление через MCP, проверка файла и env процесса.
- Filesystem: roots, write, read, удаление тестового файла.
- Playwright: открытие страницы, title, click (title изменился), чтение DOM, screenshot
  (артефакты удалены).
- Browser MCP: зафиксирован отказ.
- Firecrawl: ключ в конфигурации совпадает с `FIRECRAWL_API_KEY` окружения по SHA-256
  во всех MCP-процессах; `credit_usage` — 0 потраченных кредитов.

## 10. Ограничения и остаточные риски

- Browser MCP неработоспособен в headless без расширения Chrome.
- `/mnt/data` эфемерен; без хука Filesystem MCP теряет корень.
- Системные пакеты (Redis) ставятся при каждом старте; первый bootstrap занимает
  несколько секунд и требует сети.
- Изменения опубликованы в `main` (`01bbbf5`); brand-new sandbox проверен после push
  (хук установил Redis, создал `/mnt/data`, MCP получили новый конфиг).
- В Cloud settings нет платформенного поля hooks: `GET /api/v1/settings/schema` не содержит
  `hooks`/`hook_config`. Хуки задаются только репозиторием (`.openhands/hooks.json`)
  или плагинами, поэтому обойти push для новой sandbox нельзя.
- MCP-серверы текущей беседы запущены до изменения настроек и используют старый конфиг;
  новый конфиг применяется в новых беседах (проверено) и после пересоздания sandbox.
- Настройки Cloud изменены через API; при откате используйте резервную копию.
- Zombie-процессы `redis-server` после `SHUTDOWN` возможны (PID 1 не пожинает);
  на работу не влияют.

## 11. Восстановление вручную

```bash
cd /workspace/project/translate-manga
bash .openhands/setup.sh
redis-cli -h 127.0.0.1 ping
```

Если каталог `/mnt/data` нужен Filesystem MCP, он должен существовать до старта MCP;
проще перезапустить беседу после bootstrap.

## 12. Подтверждение

Все утверждения выше подтверждены выводом команд и событиями `HookExecutionEvent`
в этой sandbox. Секреты в документ не включены.
