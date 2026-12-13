# Отчёт о разработке v1.4.6 — независимый аудит v1.4.5

Дата: 2026-12-12. База: опубликованный v1.4.5 (`519a685`) +
verification addendum (`3e0f8cb`). Ветка `feature/v1.4.6-full-audit`.

## A. Git

| Параметр | Значение |
| --- | --- |
| Repository | `https://github.com/Pavel1778/translate-manga` |
| Path | `/workspace/project/eb049c7d6fdb46d496854954a0155e34/translate-manga` |
| Исходный main/origin/main | `c185611` / `3e0f8cb` (локальный main отставал на coverage-коммит) |
| Рабочая ветка | `feature/v1.4.6-full-audit` |
| Backup bundle | `/workspace/backups/translate-manga-pre-v1.4.6.bundle` (318 МБ) |
| Опубликованный v1.4.5 | тег `v1.4.5` → `62c6e94` → `519a685`; не изменялся |
| Новый релиз | v1.4.6 (этот проход) |

Проверено: `git fetch`, `git status` (чисто), теги v1.4.1–v1.4.5,
GitHub Releases (v1.4.0–v1.4.5), отсутствие v1.4.6. Обнаружен один новый
coverage-коммит `3e0f8cb` после `c185611`; работа начата поверх него, ничего не
потеряно.

## B. Release reconciliation

- v1.4.5 опубликован (`519a685`, assets DEB/AppImage/SHA256SUMS).
- После релиза в `main` добавлен `3e0f8cb`: только tests/evidence (Unicode
  metrics, outlined fixture, OCR benchmark, GUI screenshots), без изменения
  production-кода.
- Локальный `main` был `c185611`; ветка v1.4.6 создана от `origin/main`
  `3e0f8cb`.
- Артефакты v1.4.5 не пересобирались и не перезаписывались.

## C. Аудит

Проверены:

- Rust backend, Tauri commands, IPC, project save/open, recovery, offline MT,
  OCR, archive, exporter, PSD, secrets, AI errors.
- React/TS: App orchestration, history coalescing, dirty, OCR regions,
  translator panel, export preflight, settings.
- Release scripts, CI, dependencies, model delivery.

Матрица функций и статусы — `docs/acceptance-v1.4.6/FULL_AUDIT.md`.

## D. Новые дефекты и исправления

| ID | Компонент | Sev | Проблема | Исправление | Проверка | Статус |
| --- | --- | --- | --- | --- | --- | --- |
| 1.4.6-01 | Undo/Redo | P1 | coalescing могла перезаписать `after` чужой записи | `CoalesceMark.index` + сброс на save/open | 6 unit-тестов | FIXED_VERIFIED |
| 1.4.6-02 | save/open | P1 | clean.png заменялся до кодирования original.jpg | оба слоя кодируются, clean — после; manifest последним | real save/open 82 стр. | FIXED_TESTED_PARTIALLY |
| 1.4.6-03 | project.rs | P2 | project.json читался без лимита | 64 МБ до чтения | sparse 65 МБ тест | FIXED_VERIFIED |
| 1.4.6-04 | export | P1 | scale из IPC мог вызвать OOM | clamp 0.1–4.0 | scale=100 тест | FIXED_VERIFIED |
| 1.4.6-05 | offline MT | P2 | glossary payload не ограничен | 1000 терминов / 200 символов | unit | FIXED_VERIFIED |
| 1.4.6-06 | dirty | P2 | dirty после open | не воспроизведено чисто | — | OPEN |
| 1.4.6-07 | OCR UI | P2 | batch/cancel GUI | — | — | PARTIAL |
| 1.4.6-08 | Windows | P2 | GUI/NSIS | — | CI только | BLOCKED |
| 1.4.6-09 | IME | P3 | composition | — | — | BLOCKED |
| 1.4.6-10 | OCR | P2 | outlined `抬头` | — | ignored fixture | OPEN |
| 1.4.6-11 | updater | P1 | signing | — | — | BLOCKED |
| 1.4.6-12 | deps | P2 | cargo audit недоступен | — | npm 0 | BLOCKED |

## E. Тесты

| Проверка | Результат |
| --- | --- |
| `npm test` | **322 PASS** (44 файла) |
| `npx tsc --noEmit` | PASS |
| `npm run build` | PASS |
| `npm audit --audit-level=high` | 0 vulnerabilities |
| `cargo fmt --check` | PASS |
| `cargo clippy --locked --all-targets` | 0 warnings |
| `cargo test --locked` | **224 PASS**, 31 ignored |
| OCR CER benchmark | воспроизведён: title auto 0.393, bubble 0.167, credits 0.000 |
| Offline MT real | 7 PASS, 0 FAIL (159,9 с) |
| Real export 6 форматов | PASS (159,6 с) |
| page_ops_bench 20/50/100 | импорт 165/342/696 мс, export 338/843/1743 мс, RSS 202/458/793 МБ |
| Real save/open | PASS (24,8 / 12,6 с) |
| `verify_release.py --config-only` | 15/15 |

Ignored: вертикальный JP/CN, outlined caption, реальные главы, offline MT,
save/open, export — запускаются с env (см. отчёт).

## F. Release

Заполняется после сборки и публикации: tag v1.4.6, DEB/AppImage, SHA256,
скачивание ассетов, CI Linux/Windows, статус.

## G. Handoff

- Windows GUI/NSIS, IME, updater signing — BLOCKED (нет среды/ключей).
- Batch multi-region GUI — PARTIAL.
- Dirty-after-open — OPEN; нужен GUI-тест с изоляцией кликов.
- Outlined/decorative CJK — OPEN; RapidOCR/tessdata_best не оправдали
  интеграцию.

## F. Release (заполнено)

- `main`: `3e0f8cb..9438937`.
- Тег: `v1.4.6` → `f4b53c0` → `9438937`.
- GitHub Release: https://github.com/Pavel1778/translate-manga/releases/tag/v1.4.6
- DEB 4 481 052 Б (`fd9308ea…`), AppImage 97 212 920 Б (`a5019421…`).
- Ассеты скачаны и проверены `sha256sum -c` → OK.
- CI `main` run `49043497202`: Linux, Windows, frontend, config — success.
- DEB и AppImage запущены под Xvfb (v1.4.6, 82 стр.).
- Статус: **RELEASED — WITH LIMITATIONS**.
