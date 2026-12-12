# Интеграция v1.4.1

## Состояние GitHub на момент начала

- `origin/main` = `04c6b085427d57cb161e383e55f8b3082a3399cf`
  (v1.4.0 + docs поверх `78f8c80`).
- Тег `v1.4.0` → `4b84f24`; теги `v1.0.0 … v1.4.0` на месте.
- Ветка `feature/v1.4.1-integration` **отсутствует**:
  `gh api .../branches` и `git ls-remote --heads origin` вернули только `main`.
- Ветка `feature/v1.3.3-functional-completion` существует только локально
  (`eaa9694`) и не была опубликована.

## Решение

Так как интеграционная ветка не опубликована, нельзя было выполнить требование
«базироваться на точном HEAD `feature/v1.4.1-integration`». Создана
**fallback-ветка**:

- branch: `feature/v1.4.1-functional-completion`
- base: `origin/main` = `04c6b08` (v1.4.0)
- base SHA записан здесь и в PR/отчёте.

На эту ветку перенесены изменения v1.3.3:

- `aba4ab8` — OCR panel auto-open + TextOverlay insertion guard;
- `05ab3e2` — Gemini/OpenRouter/vertical CJK tests + fixture.

Затем добавлен dirty-flag fix и документация v1.4.1.

## Ограничения

- PR в `feature/v1.4.1-integration` технически невозможен, пока ветка не создана.
- Integration Owner должен либо создать её и перенацелить PR, либо принять
  fallback-ветку. Ничего в `main`, `v1.3.2`, `v1.4.0` не изменялось.
