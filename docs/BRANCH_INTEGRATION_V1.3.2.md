# Интеграция веток v1.3.2

## Исходное состояние

| Ветка | HEAD | Уникальные коммиты | Назначение |
| --- | --- | --- | --- |
| `main` / `origin/main` | `41d99c1` | 9 (инфраструктура OpenHands) | основная |
| `feature/v1.3.2-development` | `149f5f1` | 14 (v1.3.1 + v1.3.2) | разработка |
| `origin/fix/ux-ocr-offline-1.3.1` | `6374310` | 0 относительно feature | релиз 1.3.1 |
| `origin/fix/openhands-mcp-environment` | `21d0e5a` | 0 относительно main | окружение |

Незавершённых merge/rebase/cherry-pick, stash и незакоммиченных изменений не
было. Коммит аудита `a0f8079` отсутствовал.

## Интеграция

- `git merge --no-ff feature/v1.3.2-development` в `main`;
- merge-коммит `fd9d77f`;
- `git merge-tree` показал отсутствие конфликтов;
- сохранены обе линии: v1.3.1 (OCR/офлайн-перевод), v1.3.2 (ZIP/CBZ, hotkeys,
  release prep) и инфраструктура OpenHands.

Проверка после merge:

- версии `1.3.2` в `package.json`, `Cargo.toml`, `tauri.conf.json`;
- `archive.rs`, `offline_mt.rs`, `.openhands/setup.sh`, `docs/V1.3.2_PLAN.md`
  присутствуют;
- `main` содержит все коммиты feature-ветки.

## Дальнейшая очистка

После публикации релиза удаляются:

- локальная `feature/v1.3.2-development` (полностью в `main`);
- `origin/fix/ux-ocr-offline-1.3.1` (полностью в `main`);
- `origin/fix/openhands-mcp-environment` (полностью в `main`).

Остаётся `main`. Резервная копия:
`/workspace/backups/pre-v1.3.2-release-20261211/`.
