# Отчёт о разработке v1.3.2

## 1. Git и интеграция

Итог: `main` содержит post-release docs-коммиты; тег `v1.3.2` → `93d9504`, релиз
https://github.com/Pavel1778/translate-manga/releases/tag/v1.3.2.
Локальная `feature/v1.3.2-development` и удалённые `fix/ux-ocr-offline-1.3.1`,
`fix/openhands-mcp-environment` удалены после проверки; осталась `main`.

Исходное состояние перед интеграцией:

- `main` / `origin/main`: `41d99c1` (v1.3.0 + инфраструктура OpenHands).
- `feature/v1.3.2-development`: `149f5f1`, 14 уникальных коммитов от `v1.3.1`.
- `origin/fix/ux-ocr-offline-1.3.1`: `6374310` (`v1.3.1`), полностью входила
  в ветку разработки.
- `origin/fix/openhands-mcp-environment`: уже полностью влита в `main`.
- Других веток не было; незавершённых merge/rebase/cherry-pick и stash нет.
- Коммит аудита `a0f8079` отсутствовал; zip-bomb fix реализован заново.

Перед изменениями создана резервная копия:

- `/workspace/backups/pre-v1.3.2-release-20261211/repo-all-refs.bundle` (258 МБ);
- `worktree-feature-v1.3.2.tar.gz`;
- `git-dir.tar.gz`;
- `refs.txt`, `status.txt`, `log-all.txt`, `stash.txt`.

Интеграция:

- `git merge --no-ff feature/v1.3.2-development` в `main`;
- merge-коммит `fd9d77f`;
- конфликтов не было (`git merge-tree` чистый);
- сохранены обе линии: OCR/офлайн-перевод 1.3.1, ZIP/CBZ 1.3.2 и
  инфраструктура OpenHands из `main`.

Секреты:

- в истории Git не найдено `sk-oh-`, `ghp_`, `github_pat_`, `AKIA`,
  приватных ключей и файлов `.env`/`*.key`/`*.pem`;
- `OpenHands.wps` содержит ключ, но не отслеживается и исключён локально через
  `.git/info/exclude`; ключ не копировался в репозиторий и артефакты.

## 2. Найденные и исправленные дефекты

### 2.1. Stale active page при прокрутке (P1)

- **Симптом:** `Home`/`End`/`PageUp`/`PageDown` двигали холст, но
  `activePage` оставался прежним. Статус показывал «Страница: 1/3», хотя на
  экране была страница 3; OCR/Crop/операции страницы применялись к старой
  странице.
- **Причина:** клавиатурная навигация вызывала `goToPage()`, не меняя
  `activePage`; прокрутка мышью тоже не синхронизировала страницу.
- **Исправление:** `src/lib/pageViewport.ts` + эффект в `App.tsx` выбирают
  страницу по центру viewport с учётом zoom.
- **Тест:** `pageViewport.test.ts` (4 кейса).
- **GUI:** `End` → статус 3/3 · 800×508, `Home` → 1/3.

### 2.2. AltGr/Alt запускал команды редактора (P2)

- **Симптом:** на раскладках, где AltGr приходит как Ctrl+Alt, `Ctrl+Alt+I`
  мог открыть импорт, `Ctrl+Alt+Z` — Undo.
- **Исправление:** `shortcutFor()` игнорирует события с `altKey`.
- **Тест:** блок «AltGr and Alt combinations» в `shortcuts.test.ts`.

### 2.3. Скрытые каталоги в архиве (P2)

- Файлы из `.hidden/` и `part/.secret/` попадали в главу.
- Теперь пропускается любой компонент пути, начинающийся с `.`, вместе с
  `__MACOSX`, `.DS_Store`, `Thumbs.db`, `desktop.ini`.

### 2.4. Приватность temp-каталога и очистка staging (P2)

- `zps-import-*` теперь создаётся с правами `0700` на Unix.
- `StagingGuard` в `offline_mt.rs` удаляет частично распакованную модель на
  любой ошибке, включая zip-bomb; тест проверяет отсутствие `.staging_*`.

### 2.5. Остальные улучшения

- Unicode-имена и каталоги в ZIP/CBZ покрыты тестом.
- `Ctrl+Shift+I` добавлен как импорт архива и не перехватывает `Ctrl+I`.
- Windows CI: `ct2rs-sys` собирает C++ с `/MT`, а `sentencepiece-sys` и Rust std
  использовали `/MD`, из-за чего `cargo test` падал на LNK2038/LNK2005. Для
  Windows check/tests/NSIS добавлен `RUSTFLAGS=-C target-feature=+crt-static`;
  CI `windows-latest` теперь проходит (176 PASS, 11 ignored).
- Clippy: 24 → 6 warnings (остались `too_many_arguments`).

## 3. ZIP/CBZ

Backend `src-tauri/src/archive.rs`:

- `.zip`/`.cbz` без учёта регистра;
- natural sorting с вложенными каталогами;
- только поддерживаемые изображения, служебные файлы и скрытые каталоги
  пропускаются;
- повреждённые изображения — в отчёт, полный отказ — понятная ошибка;
- `TempDir` удаляется через `Drop` на успехе и ошибке;
- `page_infos[].path` переписывается в `<архив>::<путь>`;
- команда `open_archive` зарегистрирована в Tauri.

Безопасность:

| Проверка | Поведение |
| --- | --- |
| Абсолютный путь / UNC | ошибка |
| `../`, `a/../../b` | ошибка |
| Windows `..\`, `C:\` | ошибка |
| Симлинк | ошибка |
| Дубликат имени без учёта регистра | ошибка |
| Зарезервированные имена Windows, ADS, точка/пробел в конце | ошибка |
| Скрытые/служебные файлы | пропуск |
| Запись > 64 МБ (заявленная/фактическая) | ошибка |
| Суммарно > 512 МБ | ошибка |
| Записей > 4096 | ошибка |
| Страниц > 1000 | ошибка |
| Архив > 512 МБ | ошибка |
| Temp-каталог | `0700`, удаляется |

Frontend:

- «Файл → Импорт ZIP/CBZ…», `Ctrl+Shift+I`, кнопка стартового экрана;
- архив можно передать аргументом командной строки;
- диалог с фильтрами `.zip`/`.cbz` и проверкой расширения.

## 4. OCR, экспорт, сохранение, перевод

Реально выполнено на главе 69 (82 страницы, WebP с расширением `.jpg`):

- мультиязычный OCR-фикстурный тест: chi_sim, eng, jpn, kor, rus — PASS;
- OCR всей главы: 394 региона, 0 ошибок, 0 выходов за границы, 52,2 с;
- экспорт 6 форматов (jpg-parts, jpg-long, png, zip, cbz, folder) — PASS;
- сохранение/открытие `.zpproj` 800×41240 — PASS (24,2 с / 12,4 с);
- offline pivot zh→ru через en — PASS:
  `zh→en: Hello.`, `zh→ru: Добрый день, это комический разговор.`

Не проверено:

- AI LLM-провайдеры с реальными ключами (нет ключа в приложении);
- качество вертикального CJK отдельно от общего OCR;
- Windows GUI/NSIS;
- production updater signing.

## 5. Тесты

| Проверка | Результат |
| --- | --- |
| Frontend | 287 PASS (39 файлов) |
| Rust | 177 PASS, 11 ignored |
| Реальные ignored | 5 PASS |
| `tsc --noEmit` | PASS |
| `npm run build` | PASS |
| `cargo fmt --check` | PASS |
| `cargo clippy --all-targets` | 6 warnings |
| `npm audit` | 0 vulnerabilities |
| `verify_release.py --config-only` | 15/15 PASS |

Новые regression-тесты:

- `pageViewport.test.ts` — синхронизация активной страницы;
- AltGr/Alt в `shortcuts.test.ts`;
- Unicode и приватность temp в `tests.rs`;
- очистка staging в `offline_mt.rs`;
- расширенный natural-тест скрытыми каталогами.

## 6. GUI

Xvfb 1600×1000, реальная debug-сборка, ZIP из 3 страниц:

- импорт ZIP и лента — PASS;
- `End` → 3/3 · 800×508, `Home` → 1/3 — PASS;
- Split View `Ctrl+Shift+D` — PASS;
- диалог экспорта `Ctrl+E` открывается — PARTIAL;
- OCR/Crop/Undo/текст/сохранение — PARTIAL (backend-эквиваленты проверены).

Скриншоты: `docs/acceptance-v1.3.2/final-*.jpg`.

## 7. Релизные артефакты

Опубликованы в GitHub Release v1.3.2:

- `zato-pereveli-studio_1.3.2_amd64.deb` (6 235 142 байт);
- `zato-pereveli-studio_1.3.2_amd64.AppImage` (97 176 056 байт);
- `SHA256SUMS.txt`;
- `RELEASE_NOTES.md`, `KNOWN_LIMITATIONS.md`.

SHA256 скачанных обратно файлов проверен: `sha256sum -c` — оба `OK`.

## 8. Ограничения

- Windows GUI/NSIS — BLOCKED: нет Windows VM; CI-компиляция проверяется
  отдельно.
- AI LLM-провайдеры — NOT TESTED: нет ключа в приложении.
- Вертикальный CJK — PARTIAL: общий OCR проверен, отдельного замера нет.
- Updater signing — PARTIAL: production-секреты не настроены; релиз
  Linux-only и без updater-feed.
- Полный интерактивный GUI-регресс — PARTIAL.

---

## Пост-релизная проверка 2026-12-11 (сессия 1.4.0)

Репозиторий восстановлен из GitHub: `HEAD`/`origin/main` = `d617429`, тег
`v1.3.2` → `93d9504`. Ветка `feature/v1.3.2-development` уже влита, удалена.
Повторно прогнаны тесты и GUI: 287 frontend и 177 Rust на базе 1.3.2
подтверждены; дальнейшие улучшения вынесены в
[DEVELOPMENT_REPORT_V1.4.0.md](DEVELOPMENT_REPORT_V1.4.0.md).
