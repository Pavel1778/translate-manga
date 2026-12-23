# Зато Перевели Studio

Кроссплатформенная студия сканлейта маньхуа и манхвы для **Debian Linux** и **Windows 10/11**.
Собирает главу из папки со сканами, очищает фон, позволяет рисовать фигуры и текст,
переводит реплики через локальный ИИ и готовит страницы для ReadManga.

Интерфейс полностью на русском языке, тёмная и светлая темы в духе Figma / Linear.

## Актуальный статус — 1.6.1 (Release Candidate, ветка `release/v1.6.1-quality-closure`)

Единый `main` (база `v1.6.0`, `d21d29a`) + ветка 1.6.1. Вся разработка сведена в одну
линию; перевод движка, GUI, качество и распространение закрыты по факту проверок.

**Что умеет приложение**
- Импорт главы (папка / ZIP / CBZ), склейка ленты, проект `.zpproj`, автосейв и
  восстановление (`session.json`), несколько документов во вкладках.
- OCR (локальный Tesseract `chi_sim`/`jpn`/`kor`), классификация реплик, порядок чтения,
  межстраничные пузыри; ручная правка OCR.
- Перевод: Gemini / OpenAI / OpenRouter / Anthropic / Ollama и офлайн (CTranslate2/Argos);
  глоссарий, контекст, QA; статусы source/translation.
- Очистка/inpainting (Magic Wand, Telea), слои, история (undo/redo), вертикальный текст,
  автоподгонка шрифта (Balsamiq Sans, полная кириллица).
- Split View, панель «Глава», «Анализ главы», smart crop (предложения), visual QA.
- Экспорт: PNG / JPEG / WebP / PDF / CBZ / PSD, постраничный диапазон.

**Готовые переводы (в репозитории)**
- Папка **`translate-all/`**: `Глава_69` (82 стр., автоматический OCR+Gemini, 24/28 реплик)
  и `Глава_70` (85 стр., курируемый манифест, 23/23, visual QA 0 damage). В каждой —
  `pages/`, PDF, длинный PNG, `glossary.md`, `translations.json`, `ocr.json`, QA.
  Это все главы, исходники которых есть в репозитории (исходники глав 71+ отсутствуют).

**Skill для агентов**
- **`skill-translate/`** — переносимый Agent Skill (`SKILL.md` + `references/`): по папке
  главы агент выполняет OCR → фрагменты → глоссарий → перевод → QA → очистку → типы →
  PNG/PDF с честными гейтами качества.

**Установка (Linux x86_64)**
```bash
sudo dpkg -i zato-pereveli-studio_1.6.1_amd64.deb   # deb
./zato-pereveli-studio_1.6.1_amd64.AppImage          # AppImage (FUSE) или APPIMAGE_EXTRACT_AND_RUN=1
```

**Проверка 1.6.1**
- Rust: `cargo fmt/check/clippy/test` — зелёные (450 passed, 38 ignored, clippy `-D warnings`).
- Frontend: `tsc` + `vite build` + **466** тестов (63 файла).
- GUI (собранные артефакты): запуск, импорт главы 70 (85 стр.), переключение «До/После»,
  навигация до страницы 85/85, сохранённый `session.json`.
- Безопасность: реального GCP-ключа в репозитории нет; импорт ZIP защищён от path traversal.
- RC: `artifacts/delivery/release-1.6.1/` (deb + AppImage + SHA256SUMS + manifest + docs).

Подробности: `docs/release/FINAL_1_6_1_CLOSURE_REPORT.md`, `artifacts/delivery/reports/`,
`docs/security/SECURITY_CLOSURE_1_6_1.md`. v1.6.1 **не опубликован** без разрешения владельца.

## История (архив): статус релиза 1.4.9 (Linux)

- **Профили манги:** язык OCR, целевой язык, уровень контекста, инструкции для
  ИИ, глоссарий и стиль текста сохраняются одним профилем и применяются в один
  клик из «Настроек ИИ».
- **Уровень контекста перевода:** «Без контекста / Низкий / Средний / Высокий»
  передают модели 0/1/2/4 соседних OCR-реплики.
- **Инструкции для ИИ:** до 2000 символов свободного текста в системном
  промпте AI-перевода; передаются через `ai_translate_batch`.
- **Настройки версии 5:** старые настройки мигрируют без потери данных;
  профили переживают перезапуск, повреждённое хранилище не роняет приложение.
- **Тесты:** frontend **333** (45 файлов); Rust **227** + 32 ignored; Clippy 0;
  `cargo fmt --check` PASS; production-сборка Vite успешна.
- **Артефакты:** DEB 6,06 МиБ, AppImage 83,35 МиБ; SHA256, установка DEB и
  запуск AppImage — [docs/RELEASE_1.4.9_AUDIT.md](docs/RELEASE_1.4.9_AUDIT.md).
- GUI-скриншоты — `docs/acceptance-v1.4.9/`.
- Релизы 1.4.8 и старше не перезаписываются:
  https://github.com/Pavel1778/translate-manga/releases/tag/v1.4.8

## Multi-Document и надёжный экспорт (Stage 3, версия 1.4.9)

- **Несколько документов одновременно.** Каждая глава/проект открывается в
  собственной вкладке; переключение сохраняет незаконченные правки, текст,
  OCR-регионы, переводы, историю и флаг «не сохранено». Открытие второго
  документа больше не заменяет первый; повторное открытие уже загруженного пути
  переключает на существующую вкладку. Подробности —
  `docs/MULTI_DOCUMENT_IMPLEMENTATION_REPORT.md`.
- **Вкладки документов** с индикатором несохранённых изменений, закрытием с
  защитой от потери данных и усечением длинных названий.
- **Надёжный экспорт.** Файлы пишутся атомарно (temp + rename): при ошибке,
  нехватке места или отмене не остаётся усечённых файлов. Экспорт можно
  отменить кнопкой «Отменить экспорт»; частично записанные файлы удаляются.
  Подробности — `docs/EXPORT_RELIABILITY_REPORT.md`.

## Multi-Window UX (следующая версия, ветка `feature/multi-window-ux`)

- **Несколько окон:** «Оригинал», «Перевод», «Сравнение» и «Страница»
  открываются отдельными OS-окнами; есть список окон, фокус, закрытие и
  «Закрыть все».
- **Split View:** рядом или сверху/снизу, смена сторон, скрытие панели, сброс
  компоновки, независимые страницы и раздельная синхронизация масштаба,
  панорамирования, прокрутки и страниц. Сравнивать можно оригинал, текущий
  перевод и сохранённые версии.
- **Рабочие пространства:** состав окон и настройки представления сохраняются,
  восстанавливаются, переименовываются и удаляются.
- **Безопасность данных:** редактор — единственный источник истины, спутники
  read-only; при закрытии с несохранёнными изменениями предлагается сохранить,
  закрыть без сохранения или отменить. Открытие окна не запускает OCR/AI и не
  сбрасывает профиль манги, контекст и инструкции.
- **Горячие клавиши:** `Ctrl+Shift+N` (сравнение), `Ctrl+Shift+P` (страница),
  `Ctrl+Shift+M` (оригинал), `Ctrl+Shift+T` (перевод), `Ctrl+Shift+W`
  (закрыть окно), `Ctrl+Tab` (переключить), `Ctrl+Shift+0/9` (sync
  масштаба/панорамирования). `Ctrl+Shift+D` и `Ctrl+Shift+G` не изменены.
- **Надёжность:** снимки версионируются, окно само перезапрашивает состояние;
  geometry окон сохраняется и корректируется, если монитор отключён; при запуске
  предлагается восстановить последний workspace; закрытие с несохранёнными
  изменениями ждёт решения, ошибка сохранения не закрывает окно.
- Подробности, архитектура и ограничения —
  [docs/MULTI_WINDOW_UX.md](docs/MULTI_WINDOW_UX.md), отчёт стабилизации —
  [docs/MULTI_WINDOW_STABILIZATION_REPORT.md](docs/MULTI_WINDOW_STABILIZATION_REPORT.md).

## Статус релиза 1.4.3 (Linux)

- **OCR:** авто-выбор китайского письма `chi_auto` — упрощённая модель, затем
  традиционная только при явном выигрыше. Исправлен дефект `畫→书/另`: CER
  традиционного титула главы 69 снизился с 1.107 до 0.393, `本漫畫…免費`
  читается правильно. Preprocessing, вертикальный CJK и очистка мусора
  сохранены.
- **Несколько OCR-рамок:** выбор, перетаскивание, изменение размера, удаление,
  распознавание одной/всех выбранных рамок с прогрессом и отменой.
- **Экспорт подтверждён реальными файлами:** PNG, JPEG, ZIP, CBZ; проверены
  сигнатуры, порядок страниц и неизменность исходной ленты.
- **Офлайн-перевод:** реальные Argos `zh_en` 1.9, `en_ru` 1.9, `ja_en` 1.1;
  zh→ru, ja→ru, абзацы, длинный диалог и глоссарий PASS.
- **Стресс-тесты 20/50/100 страниц:** импорт 153/364/704 мс, экспорт PNG
  344/881/1702 мс, пик RAM 196/442/790 МБ.
- Frontend: **313** тестов PASS; Rust: **206** PASS + 26 ignored; Clippy 0;
  release config 15/15.
- Приёмка — [docs/acceptance-v1.4.3/ACCEPTANCE_TEST_V1.4.3.md](docs/acceptance-v1.4.3/ACCEPTANCE_TEST_V1.4.3.md),
  benchmark — [docs/acceptance-v1.4.3/OCR_BENCHMARK.md](docs/acceptance-v1.4.3/OCR_BENCHMARK.md),
  ограничения — [releases/1.4.3/KNOWN_LIMITATIONS.md](releases/1.4.3/KNOWN_LIMITATIONS.md).
- **Linux-only релиз.** Windows GUI/NSIS не проверялся; декоративные шрифты
  всё ещё ограничены моделью; GUI-экспорт до папки — PARTIAL; updater не
  подписан.
- Релизы 1.4.2 и старше не перезаписываются:
  https://github.com/Pavel1778/translate-manga/releases/tag/v1.4.2

Что нового в 1.4.3 — см. [CHANGELOG.md](CHANGELOG.md) и
[releases/1.4.3/RELEASE_NOTES.md](releases/1.4.3/RELEASE_NOTES.md).

## Статус релиза 1.4.4 (Linux)

Follow-up к опубликованному 1.4.3; тег 1.4.3 не перезаписывается.

- **OCR:** вертикальные модели (`jpn_vert`, `chi_sim_vert`, `chi_tra_vert`,
  `kor_vert`) используются в page OCR; исправлен фильтр CJK, который
  отбрасывал корректный вертикальный текст; полное вертикальное чтение больше
  не проигрывает частичному.
- **Offline-перевод:** длинный абзац режется по предложениям (400 симв.) и не
  обрезается моделью; глоссарий и абзацы v1.4.3 сохранены.
- **Dirty flag:** commit текста без правок больше не делает документ грязным.
- **UI:** исправлена обрезка текста в select/input панели «Переводчик».
- Frontend: **316** тестов PASS; Rust: **211** PASS + 29 ignored; Clippy 0;
  release config 15/15.
- Релиз 1.4.4: https://github.com/Pavel1778/translate-manga/releases/tag/v1.4.4
- Приёмка — [docs/ACCEPTANCE_TEST_V1.4.4.md](docs/ACCEPTANCE_TEST_V1.4.4.md),
  готовность — [docs/RELEASE_READINESS_V1.4.4.md](docs/RELEASE_READINESS_V1.4.4.md),
  отчёт — [docs/DEVELOPMENT_REPORT_V1.4.4.md](docs/DEVELOPMENT_REPORT_V1.4.4.md).

Что нового в 1.4.4 — см. [CHANGELOG.md](CHANGELOG.md) и
[releases/1.4.4/RELEASE_NOTES.md](releases/1.4.4/RELEASE_NOTES.md).

## Статус релиза 1.4.7 (Linux)

- **OCR scoring:** пунктуация больше не считается содержимым; чистое короткое
  чтение не проигрывает `格 | 头 ，`.
- **chi_auto:** читаемая упрощённая вертикаль (`中国文字`) не переписывается в
  традиционную; benchmark CER 0.250 → 0.000.
- **IME:** реальная композиция IBus Pinyin (**你好**), Hangul (**한글**), Mozc
  (**日本語**) в inline-редакторе; Escape/Ctrl+Enter/Ctrl+Z проверены.
- **Безопасность:** `zip` 2.6.1 → 9.9.0, `serde_json` → 1.0.157;
  `cargo audit` — 0 vulnerabilities (остались unmaintained/yanked warnings).
- **Windows:** CI workflow NSIS build + silent install/uninstall smoke; GUI
  по-прежнему BLOCKED (нет Windows desktop).
- **Проверено:** frontend **322**; Rust **225** + 32 ignored; Clippy 0;
  реальные 82 страницы OCR/save/open/export 6 форматов; offline MT 8 PASS;
  стресс 20/50/82/100.
- Приёмка — [docs/acceptance-v1.4.7/ACCEPTANCE_TEST_V1.4.7.md](docs/acceptance-v1.4.7/ACCEPTANCE_TEST_V1.4.7.md),
  OCR — [docs/acceptance-v1.4.7/OCR_BENCHMARK.md](docs/acceptance-v1.4.7/OCR_BENCHMARK.md),
  IME — [docs/acceptance-v1.4.7/IME.md](docs/acceptance-v1.4.7/IME.md),
  security — [docs/acceptance-v1.4.7/SECURITY_AUDIT.md](docs/acceptance-v1.4.7/SECURITY_AUDIT.md).
- Релизы 1.4.5 и старше не перезаписываются:
  https://github.com/Pavel1778/translate-manga/releases/tag/v1.4.5

## Статус релиза 1.4.5 (Linux)

Аудит чувствительных компонентов и сохранности данных.

- **OCR-рамки в истории:** перемещение, resize и удаление отменяются через
  Ctrl+Z; batch OCR — одна запись истории, частичные результаты сохраняются.
- **Отмена offline-перевода:** backend реально останавливается между чанками
  (проверено: 8,47 с), а не только игнорирует результат.
- **Ключи MT в OS keyring:** LibreTranslate/DeepL больше не в localStorage;
  старые ключи мигрируют.
- **Экспорт не перезаписывает файлы:** существующие файлы защищены, непустая
  папка отклоняется.
- **Безопасность IPC:** валидация кодов языков, URL моделей и длины текста;
  HTTP 402 объясняется; секреты редактируются.
- **Сохранность:** `original.jpg` не перекодируется при неизменном оригинале;
  старые проекты загружаются.
- Frontend: **317** тестов PASS; Rust: **221** PASS + 30 ignored; Clippy 0;
  release config 15/15.
- Релиз 1.4.5: https://github.com/Pavel1778/translate-manga/releases/tag/v1.4.5
  (DEB, AppImage, SHA256SUMS; скачанные ассеты проверены)
- Приёмка — [docs/ACCEPTANCE_TEST_V1.4.5.md](docs/ACCEPTANCE_TEST_V1.4.5.md),
  готовность — [docs/RELEASE_READINESS_V1.4.5.md](docs/RELEASE_READINESS_V1.4.5.md),
  отчёт — [docs/DEVELOPMENT_REPORT_V1.4.5.md](docs/DEVELOPMENT_REPORT_V1.4.5.md).
- Ограничения: Windows GUI/NSIS и IME — BLOCKED; batch multi-region GUI —
  PARTIAL; dirty-after-open — OPEN.

Что нового в 1.4.5 — см. [CHANGELOG.md](CHANGELOG.md) и
[releases/1.4.5/RELEASE_NOTES.md](releases/1.4.5/RELEASE_NOTES.md).

## Статус релиза 1.4.6 (Linux)

Независимый аудит v1.4.5 и hardening.

- **Undo/Redo:** coalescing не может перезаписать чужую запись истории;
  сохранение/открытие сбрасывают незавершённую транзакцию.
- **Сохранность:** clean.png заменяется только после кодирования original.jpg;
  `project.json` читается с лимитом 64 МБ.
- **Экспорт:** scale из IPC ограничен 0.1–4.0 (OOM-защита); перезапись файлов
  по-прежнему запрещена.
- **Offline MT:** лимиты glossary payload.
- Frontend: **322** теста PASS; Rust: **224** PASS + 31 ignored; Clippy 0;
  config 15/15.
- Релиз 1.4.6: https://github.com/Pavel1778/translate-manga/releases/tag/v1.4.6
- Приёмка — [docs/ACCEPTANCE_TEST_V1.4.6.md](docs/ACCEPTANCE_TEST_V1.4.6.md),
  готовность — [docs/RELEASE_READINESS_V1.4.6.md](docs/RELEASE_READINESS_V1.4.6.md),
  отчёт — [docs/DEVELOPMENT_REPORT_V1.4.6.md](docs/DEVELOPMENT_REPORT_V1.4.6.md).

Что нового в 1.4.6 — см. [CHANGELOG.md](CHANGELOG.md) и
[releases/1.4.6/RELEASE_NOTES.md](releases/1.4.6/RELEASE_NOTES.md).

Подробности: [docs/RELEASE_NOTES.md](docs/RELEASE_NOTES.md),
[docs/V2-REPORT.md](docs/V2-REPORT.md), [docs/AUDIT-V2.md](docs/AUDIT-V2.md),
[docs/RELEASE.md](docs/RELEASE.md), [docs/WINDOWS.md](docs/WINDOWS.md),
[docs/UPDATER.md](docs/UPDATER.md), [docs/TESTING.md](docs/TESTING.md).

## Возможности

### Соло-перевод главы

- **OCR** локальным Tesseract: страница и вся глава, прогресс, отмена, повторный
  запуск без дублирования, пропуск уже распознанных страниц, confidence и bbox.
- **AI-перевод** пакетами по 6 блоков: контекст, глоссарий, повторы, отмена,
  защита ручных правок.
- **Split View**: оригинал и OCR слева, клин и перевод справа; независимые
  viewport, синхронный зум/пан, сравнение версий.
- **Панель «Глава»**: готовность перевода по страницам, поиск и замена по
  всему тексту и переводам, массовые стили, глоссарий, вставка всех готовых
  переводов в текст.
- **Сравнение «до/после»**: перетаскиваемая граница оригинала и результата
  прямо на холсте (`\`).
- **Пресеты текста**: встроенные и пользовательские шаблоны реплик,
  сохраняются между запусками.
- **Очистка OCR-блоков**: выбранные, страница, глава, исключение отдельных
  регионов, прогресс пакетной очистки, Undo/Redo.
- **Мультивыбор и группы**, полная панель объектов, выравнивание и распределение.
- **Autosave Recovery** с проверкой целостности, резервной копией проекта
  (`<проект>.backup`) и восстановлением после аварийного завершения.
- **Экспорт**: JPEG части, JPEG long image, PNG, ZIP, CBZ, папка, PSD со
  слоями (фон + отдельный слой на каждый текст/фигуру); вся глава или
  текущая страница; качество, масштаб, максимальная высота.

### Импорт главы
- **Папка или архив:** JPG, JPEG, PNG, WEBP, GIF, BMP, TIFF, AVIF.
- **ZIP/CBZ импортируются** через «Файл → Импорт ZIP/CBZ…» (Ctrl+Shift+I) или
  кнопку на стартовом экране. Расширения `.zip`/`.cbz` распознаются без учёта
  регистра. Архив распаковывается в приватный временный каталог, который
  удаляется после склейки; за пределы каталога ничего не записывается.
- **Безопасность архивов:** отклоняются абсолютные пути, `../`, Windows-разделители
  и пути с буквой диска, символические ссылки, дубликаты имён и архивы с
  превышением лимитов (512 МБ на архив/распаковку, 64 МБ на файл, 4096 записей,
  1000 страниц).
- **Формат по сигнатуре:** WebP с расширением `.jpg` декодируется корректно и
  помечается предупреждением; HTML/неполный файл не ломает главу.
- **Повреждённые страницы пропускаются:** итог показывает загруженные страницы,
  ошибки и предупреждения.
- **Рекурсивный импорт** подпапок по желанию.
- **Естественная сортировка:** `1, 2, 10, 42, 109`.
- **Панель страниц:** ленивые миниатюры и переход к выбранной странице.

### Сборка главы
- **Auto-Stitcher:** натуральная сортировка файлов (`1, 2, … 109`), приведение к самой
  частой ширине с фильтром Lanczos3 и склейка в бесшовную вертикальную ленту.
- **Тайловый холст:** лента хранится в памяти Rust и отдаётся в интерфейс тайлами по
  640 px, поэтому холст высотой 100 000+ px плавно прокручивается и масштабируется.
- **Обрезка шапок и подвалов:** срез N пикселей сверху/снизу или удаление выделенной
  горизонтальной полосы со схлопыванием пустоты.
- **Умный inpainting:** удаление текста, логотипов и полупрозрачных вотермарок
  прямоугольником или кистью-маской. Реализован быстрый многомасштабный алгоритм
  диффузии на Rust (Telea / Navier–Stokes), с умной маской «только текст».
- **Умный экспорт:** нарезка по однотонным горизонтальным пробелам между кадрами
  (анализ дисперсии строк), куски до 4000 px, JPEG 92%, нумерация `001.jpg`, `002.jpg`,
  упаковка в `.zip`.

### Редактор
- Плавный зум `Ctrl + колесо`, панорамирование `Space + ЛКМ` или средней кнопкой.
- **Пипетка (`I`)**, **кисть (`B`)** с диаметром, жёсткостью и прозрачностью,
  **штамп (`S`)** с источником по `Alt + клик`, **умный ластик / inpainting (`E`)**.
- **Фигуры:** прямоугольник, скруглённая плашка, овал (пустой бабл), линия — с заливкой,
  обводкой, толщиной и прозрачностью.
- **Тайпсеттинг (`T`):** текстовые блоки поверх баблов, перетаскивание, масштабирование,
  поворот. Подгружаются системные шрифты Linux и Windows. Пресеты «Обычный диалог»,
  «Мысли», «Звук / Крик» с обводкой и тенью.
- **Слои:** «Оригинал», «Клин», «Фигуры», «Текст» с независимым включением.
- **История:** отмена/повтор `Ctrl+Z` / `Ctrl+Y` до 50 шагов.
- **Проект `.zpproj`:** папка с `clean.png`, `original.jpg` и `project.json`
  (текст, стили, фигуры, слои, группы, OCR, переводы, глоссарий, версии).
  Автосохранение каждые 3 минуты; перед перезаписью создаётся резервная копия.
- **FPS-счётчик** в статусной строке для проверки плавности.

### ИИ-ассистент
- Чат в правой панели. Провайдеры:
  - локальная **Ollama** (`http://127.0.0.1:11434`) без API-ключа;
  - **OpenAI**, **OpenRouter**, **Anthropic**, **Google Gemini**;
  - собственный **OpenAI-совместимый** endpoint.
- Можно добавить несколько подключений и переключаться между ними.
- Модель выбирается вручную или из списка, который отдаёт API.
- **Модели для задач:** отдельно для чата, перевода текста и перевода по изображению.
- **API-ключи** хранятся в системном хранилище секретов (Windows Credential Manager,
  macOS Keychain, Linux Secret Service), а не в `localStorage` и не в проекте.
- **Проверка подключения** — реальный запрос списка моделей с понятными ошибками
  (401, 403, 404, 429, 5xx, таймаут).
- **Режим агента (Tool Calling):** Ollama и OpenAI-совместимые провайдеры могут
  вызывать `crop_banner`, `translate_selection`, `insert_text_bubble`,
  `export_chapter`. Для Anthropic и Gemini режим агента явно отклоняется.
- Без ИИ приложение полностью работает: OCR/перевод — опциональная функция.
- Подробности: [docs/AI.md](docs/AI.md).

## Горячие клавиши

| Клавиши | Действие |
| --- | --- |
| `V` | Выбор и перемещение |
| `I` | Пипетка |
| `B` | Кисть |
| `S` | Штамп (`Alt+клик` — источник) |
| `E` | Умный ластик / inpainting-маска |
| `R` | Прямоугольное выделение |
| `T` | Текст |
| `1 / 2 / 3 / 4` | Прямоугольник / скругление / овал / линия |
| `Ctrl + колесо` | Масштаб холста |
| `Space + ЛКМ` / `СКМ` | Панорамирование |
| `Ctrl+Z` / `Ctrl+Y` | Отменить / повторить |
| `Ctrl+O` | Открыть папку с главой |
| `Ctrl+S` | Сохранить проект |
| `Ctrl+E` | Экспортировать главу |
| `\` | Сравнить оригинал и результат |
| `Ctrl+Shift+D` | Включить / выключить Split View |
| `Ctrl+Shift+L` | Переключить светлую / тёмную тему |
| `Ctrl+G` / `Ctrl+Shift+G` | Сгруппировать / разгруппировать |
| `Ctrl+D` | Дублировать выделенные объекты |
| `Ctrl+C` / `Ctrl+V` | Копировать / вставить объекты |
| `Ctrl+A` | Выделить все объекты |
| `Delete` | Удалить выделенный объект |
| `Esc` | Снять выделение и маску |

## Установка

### Debian Linux

```bash
sudo apt install ./releases/1.2.1/zato-pereveli-studio_1.2.1_amd64.deb
```

или

```bash
sudo dpkg -i releases/1.2.1/zato-pereveli-studio_1.2.1_amd64.deb
sudo apt -f install
```

После установки приложение появится в меню GNOME («Зато Перевели Studio») и запускается
командой `zato-pereveli-studio`.

Зависимости: GTK 3, WebKitGTK 4.1, librsvg. На Debian 13 они ставятся автоматически.

### AppImage

```bash
chmod +x releases/1.2.0/zato-pereveli-studio_1.2.0_amd64.AppImage
./releases/1.2.0/zato-pereveli-studio_1.2.0_amd64.AppImage
```

AppImage нужен для самообновления на Linux. В текущем наборе `releases/` файл
появится после сборки workflow или `SKIP_WINDOWS=1 ./scripts/build_all.sh`.

### Windows 10/11

Запустите `releases/1.2.0/zato-pereveli-studio_1.2.0_x64-setup.exe` и следуйте инструкциям
установщика. Установщик использует WebView2 download bootstrapper: на Windows 11
Runtime уже установлен, на Windows 10 он скачивается при установке (нужен интернет).

## Сборка из исходников

Требования: Node.js 20+, Rust 1.92+, для Debian — `libwebkit2gtk-4.1-dev`,
`libgtk-3-dev`, `libayatana-appindicator3-dev`, `librsvg2-dev`, `libssl-dev`,
`build-essential`.

```bash
npm ci
npm run tauri dev                # режим разработки
npx tauri build --bundles deb,appimage   # Debian + AppImage
```

В контейнере без `/dev/fuse` AppImage собирается по частям (нужны `patchelf`,
`file`, `squashfs-tools`, `desktop-file-utils`):

```bash
npx tauri build --bundles deb
bash scripts/package_appimage_container.sh
```

Windows-установщик рекомендуется собирать на Windows-раннере:

```bash
npx tauri build --bundles nsis
```

Кросс-компиляция из Linux возможна, но не является основным путём:

```bash
rustup target add x86_64-pc-windows-msvc
cargo install cargo-xwin
npx tauri build --runner cargo-xwin --target x86_64-pc-windows-msvc --bundles nsis
```

Готовые файлы складываются в `releases/`:

- `releases/1.2.1/zato-pereveli-studio_1.2.1_amd64.deb` — актуальный Debian-пакет;
- `releases/1.2.0/zato-pereveli-studio_1.2.0_amd64.deb` — предыдущий Debian-пакет;
- `releases/1.2.0/zato-pereveli-studio_1.2.0_amd64.AppImage` — AppImage для Linux updater (1.2.0);
- `releases/1.2.0/zato-pereveli-studio_1.2.0_x64-setup.exe` — установщик Windows (NSIS, 1.2.0).

## Архитектура

- `src-tauri/src/stitcher.rs` — натуральная сортировка, Lanczos3, склейка.
- `src-tauri/src/cleaner.rs` — кисть, штамп, умная маска, inpainting-диффузия.
- `src-tauri/src/exporter.rs` — поиск пробелов по дисперсии строк, JPEG, ZIP,
  PSD-экспорт по страницам.
- `src-tauri/src/psd.rs` — минимальный layered PSD writer (RGB/8-bit, raw
  channel data), без внешних зависимостей. PSD поддерживается только для
  экспорта; импорт явно отклоняется.
- `src/lib/chapterText.ts` — поиск/замена по главе, глоссарий, готовность
  перевода, контекст батча.
- `src/lib/textPresets.ts` — встроенные и пользовательские пресеты текста.
- `src/lib/history.ts` — состояние Undo/Redo, включая смешанные
  растрово-векторные шаги.
- `src/lib/contentShift.ts` — перенос объектов и OCR-регионов после
  вертикальной обрезки и удаления полосы.
- `src/lib/projectMeta.ts` — единая сборка `meta` проекта (включая
  `page_infos`, группы, слои, OCR, переводы и версии).
- `src/components/editor/ChapterPanel.tsx` — панель массовых операций главы.
- `src-tauri/src/render.rs` — рендер фигур и текста системными шрифтами при экспорте.
- `src-tauri/src/project.rs` — сохранение и загрузка `.zpproj`.
- `src-tauri/src/stitcher.rs` — импорт, определение формата по сигнатуре, ошибки страниц.
- `src-tauri/src/ai.rs` — Ollama, OpenAI, OpenRouter, Anthropic, Gemini, vision-перевод.
- `src-tauri/src/ai_settings.rs` — провайдеры, роли моделей, атомарные настройки.
- `src-tauri/src/secrets.rs` — API-ключи в системном хранилище.
- `src/components/CanvasStage.tsx` — Konva-холст, тайлы, инструменты, трансформации.
- `src/App.tsx` — состояние, история, слои, чат, экспорт.

## Готовые установочные пакеты

В папке `releases/` лежат артефакты с проверенными метаданными и контрольными суммами:

| Файл | Платформа | Размер | Статус |
| --- | --- | --- | --- |
| `releases/1.2.1/zato-pereveli-studio_1.2.1_amd64.deb` | Debian 13 / amd64 | 5,2 МБ | метаданные, содержимое, SHA256 и запуск в GUI (Xvfb) проверены |
| `zato-pereveli-studio_1.2.0_amd64.deb` | Debian 13 / amd64 | 3,9 МБ | предыдущий релиз, метаданные и SHA256 проверены |
| `zato-pereveli-studio_1.2.0_x64-setup.exe` | Windows 10/11 / x64 | 3,8 МБ | предыдущий релиз; payload и WebView2 проверены, запуск не выполнялся |
| `zato-pereveli-studio_1.2.0_amd64.AppImage` | Linux / amd64 | 92 МБ | предыдущий релиз; ELF и запуск в GUI (Xvfb) проверены |

Контрольные суммы — в `releases/1.2.1/SHA256SUMS.txt` и
`releases/1.2.0/SHA256SUMS.txt`.

Полная пересборка Linux-артефактов:

```bash
SKIP_WINDOWS=1 ./scripts/build_all.sh
```

Проверка релиза:

```bash
python3 scripts/verify_release.py
```

## Обновления

Приложение поддерживает Tauri updater. Production-ключ и endpoint задаёт владелец
проекта вне репозитория; без них сборка остаётся неподписанной, а обновления
отключены. Инструкции: [docs/UPDATER.md](docs/UPDATER.md).

## Документация

- [docs/RELEASE.md](docs/RELEASE.md) — порядок выпуска;
- [docs/WINDOWS.md](docs/WINDOWS.md) — проверки Windows и smoke-test;
- [docs/UPDATER.md](docs/UPDATER.md) — ключи, подпись, latest.json;
- [docs/TESTING.md](docs/TESTING.md) — тесты и результаты;
- [docs/SCREENSHOTS.md](docs/SCREENSHOTS.md) — как снимать скриншоты;
- [docs/PRO_EDITOR_ROADMAP_1.3.md](docs/PRO_EDITOR_ROADMAP_1.3.md) — что
  сделано и приоритеты для масок, перспективы и настраиваемых хоткеев;
- [docs/AUDIT_PRO_EDITOR_2026-12-07.md](docs/AUDIT_PRO_EDITOR_2026-12-07.md) —
  предыдущий независимый аудит;
- [docs/FINAL_AUDIT_PRO_EDITOR.md](docs/FINAL_AUDIT_PRO_EDITOR.md) — финальный
  аудит 1.2.1: восстановление, исправления, PSD, проверки и ограничения.

## Лицензия

Проект распространяется как свободное программное обеспечение. Сторонние библиотеки
(Tauri, WebKitGTK, React, Konva, Rust-крейты) сохраняют свои лицензии.

## Multi-Document Persistence (Stage 4, 1.4.9)

- Каждый документ автосохраняется отдельно (`autosave-<docId>.zpproj`); при
  аварийном завершении сессия восстанавливается модальным окном. AI/OCR-результаты
  применяются только к исходному документу (docId + epoch), а не к активному.
  Подробности — `docs/STAGE4_ACCEPTANCE_REPORT.md`.
