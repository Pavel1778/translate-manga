# Финальный отчёт о релизе 1.0.0

- Дата: 2026-12-05
- Исходный HEAD: `9b4a3f2` (`chore(release): add chapter 69 translated artifacts`)
- Релизная ветка: `release/final-integration`
- Итоговый commit: коммит, содержащий этот отчёт; на него указывает тег `v1.0.0`
- Основной репозиторий: `https://github.com/Pavel1778/translate-manga`

## 1. Git-аудит

Проверено фактическое состояние, а не старые отчёты:

| Ref | SHA | Состояние |
|---|---|---|
| `origin/main` | `9b4a3f2` | актуален |
| `origin/release/final-integration` | `9b4a3f2` | база релиза |
| `origin/feat/chapter69-scanlation-qa` | `9b4a3f2` | полностью влита (0 уникальных коммитов) |
| `origin/release/v1.0.0-hardening` | `221ccf4` | полностью влита (0 уникальных коммитов) |
| `origin/feat/pro-editor-hardening` | `b0d18f0` | параллельная разработка, не входит в 1.0.0 |

Незакоммиченные изменения другого агента в `feat/pro-editor-layers-typography`
(`src-tauri/src/cleaner.rs`, `render.rs`, `lib.rs`, `state.rs`, `src/App.tsx`,
`CanvasStage.tsx`, `VectorNode.tsx`, `types.ts`, новые `src/lib/layers.ts`,
`positioning.ts`, `settings.ts`, `verticalText.ts`, `LayersPanel.tsx`) не
затронуты, не сброшены и не включены в релиз. Работа велась в отдельном
worktree `/workspace/release-work` от `9b4a3f2`.

Backup refs сохранены:

```
backup/final-integration-main-20261203-2215        9b4a3f2
backup/final-integration-feat-ch69-20261203-2215   9b4a3f2
backup/release-hardening-221ccf4                   221ccf4
backup/main-pre-ch69-20261203-190847               ed2587b
```

## 2. Интегрированные изменения

В 1.0.0 вошли коммиты рабочей ветки главы 69 (уже в `main`):

```
5fb1cd5 fix(editor, split-view): restore object editing and add mobile multiview
a1e71c4 feat(backend): harden OCR, AI transport, cleaning and export
0d92996 test(qa): add chapter 69 headless pipeline harness
09bcb6a docs: chapter 69 scanlation QA report
81fbb0e feat(qa): export the whole chapter as one long JPEG
9b4a3f2 chore(release): add chapter 69 translated artifacts
```

История не переписывалась, force push не использовался.

## 3. Решение по `feat/pro-editor-hardening` (`b0d18f0`)

В ветке 4 коммита с новыми функциями: стрелка, многоугольник, ластик, заливка,
`letterSpacing`, перемещение клавишами, защита от закрытия с несохранёнными
изменениями, оптимизация копирования тайлов и новые тесты.

**Решение: не включать в 1.0.0.** Причины:

1. Изменения не входят в подтверждённый baseline `9b4a3f2`.
2. Затрагивают формат проекта (`TextItem.letterSpacing` становится обязательным),
   рендерер (`src-tauri/src/render.rs`, +178 строк), очистку (`cleaner.rs`, +129),
   canvas и панель инструментов.
3. Новые `kind` (`arrow`, `polygon`) должны поддерживаться всеми форматами
   экспорта (JPEG/PNG/ZIP/CBZ/mobile/long), но полный матричный прогон экспорта
   для них не выполнялся.
4. Для безопасной интеграции нужны: миграция/дефолт для `letterSpacing`,
   тесты экспорта новых фигур, roundtrip старых проектов, полный GUI-прогон и
   визуальная проверка. Это отдельный релизный цикл.

Ветки `feat/pro-editor-hardening` и `feat/pro-editor-layers-typography` сохранены.

## 4. Тесты

Выполнено на итоговом коде (`9b4a3f2`):

| Проверка | Результат |
|---|---|
| `cargo fmt --check` | PASS |
| `cargo check --locked` | PASS |
| `cargo test --locked` | PASS: 76 passed, 0 failed, 4 ignored |
| `npm test` | PASS: 60 passed (11 файлов) |
| `npm run build` | PASS |
| `npm audit --audit-level=high` | PASS: 0 vulnerabilities |
| `verify_release.py --releases-dir releases/1.0.0` | 32 PASS, 0 FAIL, 1 BLOCKED (нет `.sig` updater) |
| GitHub Actions CI, `main` (`9b4a3f2`) | PASS (Frontend, Rust Ubuntu, Rust Windows, Release config) |
| GitHub Actions CI, `release/final-integration` (`9b4a3f2`) | PASS |

## 5. GUI-проверка (Xvfb + openbox)

Проверено на установленном DEB и на AppImage:

| Сценарий | Результат |
|---|---|
| Запуск установленного DEB | PASS |
| Запуск AppImage (`--appimage-extract-and-run`, FUSE недоступен) | PASS |
| Импорт главы 69, 82 страницы, 800×41 240 | PASS |
| Переключение страниц | PASS |
| Создание и редактирование текста | PASS |
| Undo | PASS |
| Split View | PASS |
| Экспорт главы из GUI | PASS: 12 JPEG + ZIP |
| Сохранение и повторное открытие проекта | PASS на `9b4a3f2` (Rust roundtrip-тест + GUI-прогон ранее); на пересобранном бинаре повторно не запускалось |
| Светлая/тёмная тема | PASS на `9b4a3f2` (GUI-прогон ранее) |

Скриншоты: `docs/release-screenshots/` (`deb-launch.png`,
`appimage-launch.png`, `split-view.png`, `export-complete.png`).

Кисть и inpainting проверялись в GUI на `9b4a3f2` ранее в этой сессии (PASS).

## 6. Установщики

Собраны из `9b4a3f2`:

| Файл | Размер | SHA256 |
|---|---:|---|
| `zato-pereveli-studio_1.0.0_amd64.AppImage` | 96 254 456 байт (91.80 MiB) | `d31e0109691afce20862bd232d2e4d24ffc07ac99383b2e6d9e5da8e97990cda` |
| `zato-pereveli-studio_1.0.0_amd64.deb` | 3 737 724 байт (3.56 MiB) | `a2cabd0e706d91738f71c3c4bd01abeef48fda7c2dff81393a818771140d628e` |
| `zato-pereveli-studio_1.0.0_x64-setup.exe` | 3 673 890 байт (3.50 MiB) | `6dc187c1bdd6a781bde2af6d2387c67067e4c0236a14de173c7e1eebd89a42b6` |

- DEB: установлен через `dpkg -i`, приложение запущено, импорт главы работает.
- AppImage: ELF, запуск проверен через `--appimage-extract-and-run`.
- EXE: NSIS, payload x86-64, WebView2 reference присутствует. Собран
  кросс-сборкой `cargo-xwin` + NSIS на Linux.
- Windows runtime **не проверялся** — нет Windows-среды.

## 7. Глава 69

Финальный прогон из кэшированных OCR/переводов (без затрат на API):

| Этап | Результат |
|---|---|
| Импорт | 82 страницы, 800×41 240, 0 ошибок |
| OCR | 143 региона (кэш) |
| Перевод | 137/143 (кэш) |
| Очистка | 143/143 |
| Проект | roundtrip OK, 137 items |
| Экспорт original | 82 файла + ZIP |
| Экспорт translated | 82 файла + ZIP |
| PNG | 82 файла |
| CBZ | 82 файла + CBZ |
| Mobile | 82 файла + ZIP |
| Long JPEG | 1 файл, 800×41 240 |
| Время | 88.9 с (кэш) |

Пустых файлов нет, архивы валидны, нумерация `001…082` сохранена.

## 8. Известные ограничения

- Windows-установщик не запускался на Windows; не подписан Authenticode.
- macOS не собирался: нет macOS-таргета в конфигурации и runner’а.
- MSI не включён в `bundle.targets`.
- Production updater не подписан, `.sig`/`latest.json` не публикуются.
- AppImage проверялся без FUSE (extract-and-run).
- OCR не идеален; AI-перевод зависит от лимитов провайдера.
- Расширенные инструменты из `feat/pro-editor-hardening` в релиз не входят.

## 9. Секреты

`verify_release.py` проверил git-индекс: ключей `*.key`, `*.pem`, `id_rsa`
и высокоточных секретов не найдено (PASS).

## 10. Статус

Локально релиз полностью собран и проверен. Публикация в GitHub
(`push`, тег `v1.0.0`, GitHub Release) зависит от доступности GitHub-write
credentials в среде выполнения; при отсутствии прав публикация не выполняется
и не подменяется фиктивным отчётом.
