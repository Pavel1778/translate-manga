# Отчёт о разработке v1.4.5 — полный аудит чувствительных компонентов

Дата: 2026-12-12. База: опубликованный v1.4.4 (`fe39751`, `main` `20cbc96`).
Ветка: `feature/v1.4.5-full-audit`.

## 1. Git и сохранность

- Repository: `https://github.com/Pavel1778/translate-manga`
- Path: `/workspace/project/eb049c7d6fdb46d496854954a0155e34/translate-manga`
- Исходный HEAD/`main`/`origin/main`: `20cbc96`
- Backup bundle: `/workspace/backups/translate-manga-pre-v1.4.5.bundle`
  (`git bundle verify` — complete history, 308 МБ)
- Теги v1.4.1–v1.4.4 и их релизы не перезаписывались.
- Рабочее дерево на старте: чистое.

## 2. Найденные и исправленные дефекты

Полные записи — `docs/KNOWN_ISSUES_AND_FIXES.md`, раздел «1.4.5».

| ID | Компонент | Sev | Проблема | Root cause | Исправление | Проверка | Статус |
| --- | --- | --- | --- | --- | --- | --- | --- |
| 1.4.5-01 | OCR UI / history | P1 | move/resize/delete OCR-рамки не попадали в Undo | `moveRegion`/`deleteRegion` меняли state и dirty без history | `commitContent` с OCR-снимками; coalescing текста | GUI: move + Ctrl+Z | FIXED_VERIFIED |
| 1.4.5-02 | OCR batch | P2 | batch recognition писал запись истории на каждый регион; cancel терял частичные результаты | `updateRegion` в цикле | один `commitContent` после цикла, частичные результаты сохраняются | code + tests | FIXED_TESTED_PARTIALLY |
| 1.4.5-03 | Offline MT | P1 | Cancel игнорировал результат, backend продолжал перевод | не было cancel-токена | `AtomicBool` + проверки между чанками + `offline_mt_cancel` + UI | real cancel test 8.47 с | FIXED_VERIFIED |
| 1.4.5-04 | Offline MT | P2 | долгий cancel ждал один большой чанк | `OFFLINE_CHUNK_CHARS=400` | 120 символов + проверка между этапами pivot | real cancel 8.47 с | FIXED_VERIFIED |
| 1.4.5-05 | Security / MT keys | P2 | ключи LibreTranslate/DeepL лежали в localStorage | прямой `localStorage` | OS keyring (`mt-*`), миграция старых ключей, backend fallback | code + tsc/tests | FIXED_TESTED_PARTIALLY |
| 1.4.5-06 | Export | P1 | экспорт молча перезаписывал файлы | `File::create`/`save` | `create_new` для JPEG/PNG/ZIP/CBZ/PSD + preflight пустой папки | Rust test + GUI export | FIXED_VERIFIED |
| 1.4.5-07 | Autosave | P2 | ошибка автосохранения только в console | `catch(console.error)` | toast пользователю | code | FIXED_TESTED_PARTIALLY |
| 1.4.5-08 | IPC security | P1 | offline MT принимал произвольные коды языков (пути) и URL модели | нет валидации | `[a-z]{2,3}`, только официальные https-хосты, лимит 500k символов | unit-тесты | FIXED_VERIFIED |
| 1.4.5-09 | AI errors | P3 | HTTP 402 показывался сырым | нет ветки | понятное сообщение; тест redaction секретов | unit | FIXED_VERIFIED |
| 1.4.5-10 | Data integrity | P1 | `original.jpg` перекодировался при каждом сохранении | безусловный JPEG encode | `original_hash` + переиспользование файла | unit test (mtime/bytes) | FIXED_VERIFIED |
| 1.4.5-11 | Project compat | P2 | нет теста старого manifest без новых полей | — | тест загрузки без `original_hash` | unit | FIXED_VERIFIED |
| 1.4.5-12 | Dirty after open | P2 | после открытия проекта в GUI один раз наблюдался «Не сохранено» | не локализовано; вероятен click-through после нативного диалога | — | не воспроизведено чисто | OPEN / NOT_TESTED |
| 1.4.5-13 | Multi-region batch GUI | P2 | batch/cancel для нескольких рамок не проверен в GUI | — | — | — | PARTIAL |
| 1.4.5-14 | Windows GUI/NSIS | P2 | GUI/NSIS не проверены | нет Windows desktop | CI Windows Rust | — | BLOCKED |
| 1.4.5-15 | IME | P3 | реальный IME не проверен | нет IME-среды | — | — | BLOCKED |

`1.4.4-09` (отмена offline) закрыт как `SUPERSEDED` записью `1.4.5-03`.

## 3. Security

- **Секреты:** AI-ключи уже в OS keyring; MT-ключи переведены туда же.
  Legacy-ключи `zps-mt-key-*` мигрируют при первом открытии панели и удаляются
  только после успешной записи в keyring. Если keyring недоступен, ключ
  остаётся в legacy-хранилище и передаётся только в памяти.
- **Redaction:** `redact_secrets` покрывает `gsk_`, `sk-`, `AIza`, `xoxb-`,
  `ghp_`, `github_pat_`; добавлен тест.
- **Filesystem/IPC:** offline MT валидирует коды языков (нельзя `../`),
  URL модели (только официальные https-хосты), длину текста 500k.
  `export_directory_is_empty` только читает каталог. Архивный импорт уже
  отклоняет traversal/symlink/duplicate/бомбы и ограничивает размеры.
- **Export:** существующие файлы не перезаписываются.
- **Updater:** по-прежнему без production-подписи — BLOCKED, не заявляется
  безопасным.

## 4. Data integrity

- **Save/open:** реальный тест 800×41240 (82 стр.): save 24,8 с,
  open 12,4 с; OCR/translations/glossary/page_infos сохраняются.
- **original.jpg:** повторное сохранение без изменения оригинала не
  перекодирует JPEG (manifest `original_hash`, тест проверяет байты и mtime).
- **Old manifest:** проект без `original_hash` загружается.
- **Undo/Redo:** OCR-рамки теперь входят в историю; текст OCR coalescing;
  batch recognition — одна запись.
- **Autosave:** ошибка теперь видна пользователю.
- **Export:** GUI-экспорт 82 страниц создал 12 JPEG + ZIP; размеры 800×N,
  JPEG-сигнатуры, ZIP `testzip()` — OK.

## 5. OCR

Изменения этого прохода касаются UI/истории, а не движка: Tesseract 5.5.0,
`chi_auto`, вертикальные модели, preprocessing v1.4.2–v1.4.4 сохранены.
Реальные проверки v1.4.5:

- OCR титула в GUI: `GC) 包子漫画`, авто-язык, confidence 79–92 %.
- Две рамки созданы, перемещение и Ctrl+Z вернули позицию.
- `ocr_region_reads_vertical_*`, `page_ocr_*` — PASS (v1.4.4 regression).
- Декоративные глифы (`画`→`另/书`) — по-прежнему PARTIAL.

## 6. Translation

- Offline CTranslate2/Argos, zh→ru pivot, glossary, абзацы — PASS.
- **Отмена:** реальный тест запускает длинный перевод, вызывает `cancel()`
  через 700 мс; поток завершается ошибкой «Перевод отменён» за **8,47 с**,
  следующий чанк не запускается (unit-тест считает вызовы).
- Ключи внешних MT-провайдеров — в keyring; backend читает их при пустом
  `apiKey`.
- 402/429/401/5xx — понятные сообщения; redaction.

## 7. GUI (Xvfb 1600×1000)

- Запуск главы 69 (82 стр.).
- OCR титула и кредитов, две OCR-рамки.
- Перемещение рамки → Ctrl+Z → позиция восстановлена.
- Сохранение проекта в `/tmp/gui145.zpproj`, 2 OCR-региона и 82 page_infos
  в `project.json`; повторное открытие показало обе рамки.
- GUI-экспорт в пустую папку: 12 JPEG + ZIP, проверены независимо.
- Повторный экспорт в непустую папку теперь отклоняется до записи.
- Split View и фигуры — без изменений (v1.4.4 evidence).
- Windows GUI/NSIS — BLOCKED. IME — BLOCKED.

## 8. Производительность

`page_ops_bench`, release-сборка, 800 px ширина:

| Страниц | Импорт | crop page end-to-end | export PNG | RSS |
| --- | --- | --- | --- | --- |
| 20 | 207 мс | 142 мс | 342 мс | 198 МБ |
| 50 | 568 мс | 341 мс | 853 мс | 455 МБ |
| 100 | 912 мс | 898 мс | 1713 мс | 793 МБ |

Ориентация: импорт 153/364/704 мс и RSS 196/442/790 МБ в v1.4.3; текущие
значения того же порядка с учётом 100 страниц (40 МП).

## 9. Тесты

| Проверка | Результат |
| --- | --- |
| `npm test` | **317 PASS** (43 файла) |
| `npx tsc --noEmit` | PASS |
| `npm run build` | PASS |
| `npm audit --audit-level=high` | 0 |
| `cargo fmt --check` | PASS |
| `cargo clippy --locked --all-targets` | 0 warnings |
| `cargo test --locked` | **221 PASS**, 30 ignored |
| `real_chapter_export_all_formats` | PASS (6 форматов, 159,7 с) |
| `real_project_save_and_open` | PASS (24,8/12,4 с) |
| Offline cancel real test | PASS (8,47 с) |
| `verify_release.py --config-only` | 15/15 |
| GUI export | PASS (файлы проверены) |

## 10. Ограничения

- Windows GUI/NSIS, IME, updater signing — BLOCKED.
- Декоративные шрифты — PARTIAL.
- Dirty-after-open — OPEN/NOT_TESTED (не воспроизведён чисто).
- Batch multi-region GUI — PARTIAL.
- Отмена offline-перевода ограничена текущим чанком (120 символов),
  латентность до ~10–30 с на CPU.

## 11. Артефакты 1.4.5

- DEB: `releases/1.4.5/zato-pereveli-studio_1.4.5_amd64.deb`,
  4 482 380 Б, SHA256 `2bc8582bb0d6d3c0dbb618e382a94d27d64474861fadb985377bcd8d202b20a8`.
- AppImage: `releases/1.4.5/zato-pereveli-studio_1.4.5_amd64.AppImage`,
  97 208 824 Б, SHA256 `d30167fdea70160c57755ce844760bcf646d0ebe7228372d4c76d96cf8da70ec`.
  В git не кладётся, заливается в Release.
- `SHA256SUMS.txt` проверен `sha256sum -c`.
- DEB распакован, `ldd` без отсутствующих библиотек, запущен под Xvfb с главой
  69 (82 стр.), версия `v1.4.5`.
- AppImage запущен под Xvfb, версия `v1.4.5`, 82 стр.
- Скриншоты: `docs/acceptance-v1.4.5/v145_deb.jpg`,
  `v145_appimage.jpg`.

## 12. Публикация

- `main`: `20cbc96..519a685` (push).
- Тег: `v1.4.5` → `62c6e94` → `519a685`.
- GitHub Release: https://github.com/Pavel1778/translate-manga/releases/tag/v1.4.5
- Ассеты скачаны и проверены `sha256sum -c` → оба OK.
- CI `main` run `49033709919`: Rust ubuntu, Rust windows-latest, frontend и
  release config — success.
- Статус релиза: **RELEASED — WITH LIMITATIONS**.
