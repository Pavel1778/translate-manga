# Persistence stress test

Дата: 2026-12-10. Commit: `a9b56b6` (== `origin/main`). Все проверки выполнены
на опубликованной конфигурации; push в рамках этой задачи не выполнялся.

## 1. Исходное состояние

- Ветка `main`, HEAD `a9b56b6`, `origin/main` `a9b56b6`, рабочее дерево чистое.
- Persistent: `/workspace`, `/workspace/.openhands-redis`, `/workspace/.openhands-memory`.
- Redis: `PONG`, AOF `appendonly.aof.1.*`, один активный процесс.
- `/mnt/data` присутствует; Memory-файл 1 байт.

## 2. Циклы пересоздания

Проведено 3 независимых цикла на новых sandbox (каждый — новый volume, свежий клон
`origin/main`), плюс отдельная новая беседа в существующей sandbox для проверки корней
Filesystem. Дополнительно зафиксировано пересоздание основной sandbox в 12:44.

| Цикл | Sandbox | Hook | Redis | `/mnt/data` | Memory env | Memory create+delete | `/mnt/data` после теста | AOF |
|---|---|---|---|---|---|---|---|---|
| 1 | `76nAVYTG3neIC1wwj4EwHL` | выполнился (по артефактам) | PONG | создан 13:03 | `MEMORY_FILE_PATH` | файл 1 байт | пусто | 3 файла |
| 2 | `6DkYbUl6zHyzqdg5A6uIxk` | выполнился (по артефактам) | PONG | создан 13:08 | `MEMORY_FILE_PATH` | файл 1 байт | пусто | 3 файла |
| 3 | `5OCRP4TnfvrCxzeGXzT1X2` | JSON-событие, exit 0 | PONG | создан 13:12 | `MEMORY_FILE_PATH` | файл 1 байт | пусто | 3 файла |

Для циклов 1–2 JSON события хука не был захвачен из-за ограничения скрипта сбора
(запрашивались не те поля), но артефакты (`/mnt/data`, Redis, Memory env, AOF) могли
появиться только после выполнения хука. Цикл 3 подтверждён полным событием.

### Событие хука (цикл 3)

```json
{"timestamp":"2026-12-10T13:12:43.675169","source":"hook","hook_event_type":"SessionStart",
 "hook_command":"bash .openhands/setup.sh","success":true,"exit_code":0,
 "stdout":"[setup] installing redis-server\n[setup] redis started (dir: /workspace/.openhands-redis)\n[setup] created /mnt/data\n[setup] created /workspace/.openhands-memory\n",
 "stderr":""}
```

### Порядок запуска

- Hook: `13:12:43.675`
- Процесс `mcp-server-memory`: старт `13:12:50` (по `ps -o lstart=`)

Хук выполняется раньше MCP-серверов примерно на 6 секунд; `/mnt/data` создаётся до
старта Filesystem MCP, поэтому сервер включает третий корень.

## 3. Filesystem

Новая беседа в существующей sandbox (`38adb7d3…`): `list_allowed_directories` вернул
`/workspace /tmp /mnt/data`. Тестовый файл в `/mnt/data` создавался и удалялся.
Беседа после проверки удалена.

## 4. Redis и AOF

- `PING` → `PONG`, `DBSIZE 0`.
- AOF: `appendonly.aof.1.base.rdb` (22:53), `appendonly.aof.1.incr.aof`, `appendonly.aof.1.manifest`.
- Контролируемый restart: `SET zps:prepush:persist v1` → `SHUTDOWN` → `setup.sh` →
  `GET` вернул `v1` → ключ удалён. Повторено в этой сессии.
- Один активный сервер; zombie-процессов, влияющих на порт, нет.

## 5. Memory

- `MEMORY_FILE_PATH=/workspace/.openhands-memory/memory.jsonl` в окружении MCP.
- Файл на persistent-томе; после create+delete — 1 байт.
- Файл от 12:03 пережил пересоздание основной sandbox в 12:44.

## 6. `/mnt/data`

- Эфемерен, создаётся хуком при каждом старте (13:03, 13:08, 13:12).
- После удаления sandbox исчезает; это ожидаемое поведение.

## 7. MCP regression (текущая беседа, 12:52)

| MCP | Статус |
|---|---|
| Time | PASS |
| Sequential Thinking | PASS |
| Playwright | PASS (навигация, click, screenshot) |
| Redis | PASS (SET/GET/DEL) |
| Memory | PASS (read; запись проверена в новых sandbox) |
| Fetch | PASS |
| Everything | PASS |
| Filesystem | PASS в новых беседах (3 корня); в текущей — 2 корня (старый конфиг) |
| Firecrawl | PASS (0 кредитов) |
| Browser MCP | FAIL: `No browser is connected` |

## 8. Failure-path (изолированно)

| Сценарий | Результат |
|---|---|
| Нет sudo / установка не удалась | `install failed`, `rc=1` |
| Redis остановлен, `ZPS_REDIS_DIR=/proc/...` | `cannot create`, `rc=1` |
| Redis работает, чужой `ZPS_REDIS_DIR` | warning, `rc=0`, сервер не тронут |
| Повторный запуск | `redis already running`, `rc=0` |
| Установка с нуля | 4.4 с, `rc=0`, AOF восстановлен |

## 9. Безопасность

- Secret-scan: чисто.
- Diff не менялся в рамках задачи (кроме этого документа).
- Setup не содержит `rm -rf`, `git`, сетевых загрузок, wildcard-удалений.
- Пользовательские данные, AOF и Memory не удалялись; тестовые сущности удалены.

## 10. Ограничения и NOT TESTED

- **NOT TESTED**: три пересоздания *одной и той же* беседы подряд; платформа пересоздала
  основную sandbox один раз (12:44), остальные циклы — новые sandbox.
- **LIMITATION**: Browser MCP без Chrome extension.
- **LIMITATION**: в циклах 1–2 JSON хука не сохранён (только артефакты).
- Текущая беседа использует старый MCP-конфиг до новой беседы.

## 11. Вердикт

**PASSED WITH LIMITATIONS** — основные механизмы (хук, Redis/AOF, Memory, Filesystem,
`/mnt/data`, идемпотентность, failure-path) подтверждены в трёх независимых sandbox;
Browser MCP остаётся ограничением среды, а полный JSON хука зафиксирован для одного
из трёх циклов.
