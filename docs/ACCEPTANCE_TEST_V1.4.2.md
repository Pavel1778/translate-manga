# Приёмочные проверки v1.4.2

Дата: 2026-12-12. Ветка `feature/v1.4.2-functional-quality`, база `ef08d5e`.

## Сводка

| Проверка | Результат |
| --- | --- |
| Frontend tests | **306 PASS**, 42 файла |
| Rust tests Linux | **201 PASS**, 23 ignored |
| `cargo fmt --check` | PASS |
| Clippy `--all-targets` | **0 warnings** |
| TypeScript `tsc --noEmit` | PASS |
| Production build | PASS |
| `npm audit --audit-level=high` | 0 vulnerabilities |
| `verify_release.py --config-only` | 15/15 PASS |
| OCR: 20 реальных страниц | PASS, 14 с, 0 падений |
| OCR: бабл стр. 010 | PASS |
| OCR: credits стр. 003 | PASS |
| OCR: титул стр. 001 | PARTIAL (画→另/书) |
| OCR: vertical JP/CN | PASS |
| OCR: inverted fixture | PASS |
| Offline zh→ru | PASS |
| Offline ja→ru | PASS |
| Offline абзацы | PASS |
| Offline без сети (`unshare -n`) | PASS |
| Установка реального ja_en | PASS |
| LibreTranslate без ключа | PASS (понятное сообщение) |
| GUI: ZIP-импорт | PASS |
| GUI: OCR + «В регионы» | PASS |
| GUI: офлайн-перевод | PASS |
| GUI: inline-редактор | PASS |
| GUI: Split View | PASS |
| GUI: экспорт до файлов | PARTIAL (диалог) |
| Windows Rust CI | **PASS** — 200 PASS, 23 ignored (runs 48991074377, 48991686962) |
| Windows GUI/NSIS | BLOCKED |
| Updater signing | BLOCKED |
| Linux DEB/AppImage | см. раздел ниже |
| SHA256 | см. раздел ниже |

## OCR: реальные страницы

Использован `Глава_69.zip` из репозитория (82 страницы WebP);
`ZPS_OCR_CHAPTER=/tmp/ch69/Глава_69`.

- page 010 bubble: `没什么， / 多谢你了。`
- page 003 credits: `根据爱奇艺阅读APP畅销榜top1同名小说改编`,
  `爱奇艺漫画 爱奇艺文学联合出品`, `原著: 八寻`.
- page 001 title: `包子漫画` найден; вторая строка содержит `本漫另由包子漫书`
  — модель путает `画` с `另/书`.
- 20 страниц: 14 с, 0 падений, 3 пустых (без текста), предупреждения о
  расширении `.jpg` при реальном WebP — ожидаемо.
- Вертикальный JP: `こんにちは`; CN: `中国文字`.
- Инвертированный fixture: `你好世界 / 这是漫画对话`.

## Перевод

Модели Argos: zh_en, en_ru, ja_en.

- zh→en: `Hello.`
- zh→ru: `Добрый день, это комический разговор.`
- ja→ru: `Здравствуй, мир. Это комический разговор.`
- абзацы: `Здравствуйте, весь мир.\n\nЭто комический разговор.`
- `unshare -n`: zh→ru PASS — сеть не требуется.
- Реальный `ja_en-1_1.argosmodel`: установка PASS (ZIP-каталоги, default
  config, shared_vocabulary.txt).

## GUI

Скриншоты: `docs/acceptance-v1.4.2/`.

- `v142_launch.jpg` — v1.4.2, ZIP 3 страницы.
- `v142_ocr.jpg` — OCR 95 %, 330×175.
- `v142_region_added.jpg` — тост «OCR-регион добавлен».
- `v142_offline_translation.jpg` — `Здравствуйте, мир. Это комический разговор.`
- `v142_insert_editor.jpg` — inline-редактор открыт.
- `v142_models_ready.jpg` — «Китайский → русский готов».
- `v142_split.jpg` — Split View.

## Windows CI

CI `windows-latest` (run 48991074377): **200 PASS, 23 ignored**. Установщик
NSIS и GUI не запускались.

## Артефакты

| Файл | Размер | SHA256 |
| --- | ---: | --- |
| `zato-pereveli-studio_1.4.2_amd64.deb` | 6 254 704 | `2e29fcec…32ed2c` |
| `zato-pereveli-studio_1.4.2_amd64.AppImage` | 97 200 632 | `3b3d5685…c53e88` |

DEB установлен и запущен; AppImage запущен; ZIP открывается. Скриншоты:
`v142_deb.jpg`, `v142_appimage.jpg`. `sha256sum -c` → оба OK.
