# Master issue registry

Единый реестр всех известных проблем, требований и ограничений Manga Translation Studio.

Источники: `docs/KNOWN_ISSUES_AND_FIXES.md`, `AGENTS.md`, `README.md`, `CHANGELOG.md`, `docs/MULTI_WINDOW_*.md`, `docs/RELEASE_1.4.9_AUDIT.md`, release acceptance/report files, tests, TODO/ignored tests и история Git. Старые документы не удалялись.

> Проблемы OCR, понимания текста, перевода, очистки и вёрстки scanlation-пайплайна ведутся отдельно в `docs/MASTER_TRANSLATION_ISSUE_REGISTRY.md` (ID `TR-###`). Общепроектные проблемы остаются в этом файле.

Статусы: **OPEN** — не решено; **FIXED** — исправлено (исторический фикс/текущий suite); **VERIFIED** — проверено в этом аудите; **PARTIAL** — частично; **NOT TESTED** — среда/ключ; **DEFERRED** — backlog; **WONTFIX** — осознанно не делаем.

| ID | P | Проблема | Источник | Статус | Проверка 2026-12-13 | Комментарий |
| --- | --- | --- | --- | --- | --- | --- |
| 1.2.1-01 | P0 | Undo перезагружает всю страницу | KNOWN_ISSUES_AND_FIXES.md | FIXED | Исторический фикс; код и тесты присутствуют, suite PASS; отдельный сценарий не перепрогонялся. |  |
| 1.2.1-02 | P0 | Undo сбрасывал выделение, слои и инструменты | KNOWN_ISSUES_AND_FIXES.md | FIXED | Исторический фикс; код и тесты присутствуют, suite PASS; отдельный сценарий не перепрогонялся. |  |
| 1.2.1-03 | P0 | Crop: координаты и экспорт | KNOWN_ISSUES_AND_FIXES.md | FIXED | Исторический фикс; код и тесты присутствуют, suite PASS; отдельный сценарий не перепрогонялся. |  |
| 1.2.1-04 | P0 | «Ножницы» рисовали линию, но не резали | KNOWN_ISSUES_AND_FIXES.md | FIXED | Исторический фикс; код и тесты присутствуют, suite PASS; отдельный сценарий не перепрогонялся. |  |
| 1.2.1-05 | P1 | Escape не снимал выделение фигур | KNOWN_ISSUES_AND_FIXES.md | FIXED | Исторический фикс; код и тесты присутствуют, suite PASS; отдельный сценарий не перепрогонялся. |  |
| 1.2.1-06 | P1 | Стрелки не листали страницу | KNOWN_ISSUES_AND_FIXES.md | FIXED | Исторический фикс; код и тесты присутствуют, suite PASS; отдельный сценарий не перепрогонялся. |  |
| 1.2.1-07 | P1 | Ctrl+Y | KNOWN_ISSUES_AND_FIXES.md | FIXED | Исторический фикс; код и тесты присутствуют, suite PASS; отдельный сценарий не перепрогонялся. |  |
| 1.2.1-08 | P1 | Скроллбар страницы | KNOWN_ISSUES_AND_FIXES.md | FIXED | Исторический фикс; код и тесты присутствуют, suite PASS; отдельный сценарий не перепрогонялся. |  |
| 1.2.1-09 | P1 | Настройки инструментов спрятаны в правой панели | KNOWN_ISSUES_AND_FIXES.md | FIXED | Исторический фикс; код и тесты присутствуют, suite PASS; отдельный сценарий не перепрогонялся. |  |
| 1.2.1-10 | P1 | Правая панель сама переключалась | KNOWN_ISSUES_AND_FIXES.md | FIXED | Исторический фикс; код и тесты присутствуют, suite PASS; отдельный сценарий не перепрогонялся. |  |
| 1.2.1-11 | P1 | WebP с расширением .jpg | KNOWN_ISSUES_AND_FIXES.md | FIXED | Исторический фикс; код и тесты присутствуют, suite PASS; отдельный сценарий не перепрогонялся. |  |
| 1.2.1-12 | P1 | Копирование и вставка | KNOWN_ISSUES_AND_FIXES.md | FIXED | Исторический фикс; код и тесты присутствуют, suite PASS; отдельный сценарий не перепрогонялся. |  |
| 1.2.1-13 | P1 | Текстовый редактор сбрасывал историю | KNOWN_ISSUES_AND_FIXES.md | FIXED | Исторический фикс; код и тесты присутствуют, suite PASS; отдельный сценарий не перепрогонялся. |  |
| 1.2.1-14 | P2 | Панель переводчика | KNOWN_ISSUES_AND_FIXES.md | FIXED | Исторический фикс; код и тесты присутствуют, suite PASS; отдельный сценарий не перепрогонялся. |  |
| 1.2.1-15 | P2 | Градиент | KNOWN_ISSUES_AND_FIXES.md | FIXED | Исторический фикс; код и тесты присутствуют, suite PASS; отдельный сценарий не перепрогонялся. |  |
| 1.3.1-A | P1 | Инструмент сбрасывается после создания объекта | KNOWN_ISSUES_AND_FIXES.md | FIXED | Исторический фикс; код и тесты присутствуют, suite PASS; отдельный сценарий не перепрогонялся. |  |
| 1.3.1-B | P1 | Ctrl+Z не работает (критично) | KNOWN_ISSUES_AND_FIXES.md | FIXED | Исторический фикс; код и тесты присутствуют, suite PASS; отдельный сценарий не перепрогонялся. |  |
| 1.3.1-C | P1 | Горячие клавиши на русской раскладке | KNOWN_ISSUES_AND_FIXES.md | FIXED | Исторический фикс; код и тесты присутствуют, suite PASS; отдельный сценарий не перепрогонялся. |  |
| 1.3.1-D | P1 | Шрифт по умолчанию 40 | KNOWN_ISSUES_AND_FIXES.md | FIXED | Исторический фикс; код и тесты присутствуют, suite PASS; отдельный сценарий не перепрогонялся. |  |
| 1.3.1-E | P1 | ПКМ по инструменту — параметры | KNOWN_ISSUES_AND_FIXES.md | FIXED | Исторический фикс; код и тесты присутствуют, suite PASS; отдельный сценарий не перепрогонялся. |  |
| 1.3.1-F | P1 | Crop: два режима (оставить / удалить выделенное) | KNOWN_ISSUES_AND_FIXES.md | FIXED | Исторический фикс; код и тесты присутствуют, suite PASS; отдельный сценарий не перепрогонялся. |  |
| 1.3.1-G | P1 | OCR: переделать workflow | KNOWN_ISSUES_AND_FIXES.md | FIXED | Исторический фикс; код и тесты присутствуют, suite PASS; отдельный сценарий не перепрогонялся. |  |
| 1.3.1-H | P1 | Переводчик без обязательного API-ключа (offline) | KNOWN_ISSUES_AND_FIXES.md | FIXED | Исторический фикс; код и тесты присутствуют, suite PASS; отдельный сценарий не перепрогонялся. |  |
| 1.3.1-I | P2 | Правая панель не должна самопроизвольно переключаться (#10) | KNOWN_ISSUES_AND_FIXES.md | NOT TESTED | Не проверено в текущей среде. | Целенаправленный автотест переключения правой панели не проводился; визуально не воспроизводилось. |
| 1.3.1-J | P2 | Прошлые проблемы — повторная проверка | KNOWN_ISSUES_AND_FIXES.md | PARTIAL | Частично подтверждено; см. комментарий. | Повторная проверка всех 23 пунктов 1.3.1 не выполнялась полностью. |
| 1.3.1-K | P1 | Офлайн-переводчик предлагает «авто» без модели автоопределения | KNOWN_ISSUES_AND_FIXES.md | FIXED | Исторический фикс; код и тесты присутствуют, suite PASS; отдельный сценарий не перепрогонялся. |  |
| 1.3.1-L | P1 | OCR: отредактированный текст терялся при переключении вкладки | KNOWN_ISSUES_AND_FIXES.md | FIXED | Исторический фикс; код и тесты присутствуют, suite PASS; отдельный сценарий не перепрогонялся. |  |
| 1.3.1-N | P1 | Установка модели могла уничтожить рабочую модель при сбое | KNOWN_ISSUES_AND_FIXES.md | FIXED | Исторический фикс; код и тесты присутствуют, suite PASS; отдельный сценарий не перепрогонялся. |  |
| 1.3.1-P | P1 | Устаревшее OCR/Crop-выделение при смене страницы | KNOWN_ISSUES_AND_FIXES.md | FIXED | Исторический фикс; код и тесты присутствуют, suite PASS; отдельный сценарий не перепрогонялся. |  |
| 1.3.2-01 | P1 | Импорт ZIP/CBZ | KNOWN_ISSUES_AND_FIXES.md | FIXED | Исторический фикс; код и тесты присутствуют, suite PASS; отдельный сценарий не перепрогонялся. |  |
| 1.3.2-02 | P1 | Безопасность распаковки архивов | KNOWN_ISSUES_AND_FIXES.md | FIXED | Исторический фикс; код и тесты присутствуют, suite PASS; отдельный сценарий не перепрогонялся. |  |
| 1.3.2-03 | P1 | Zip-bomb в offline_mt.rs | KNOWN_ISSUES_AND_FIXES.md | FIXED | Исторический фикс; код и тесты присутствуют, suite PASS; отдельный сценарий не перепрогонялся. |  |
| 1.3.2-04 | P1 | Регрессия Ctrl+Shift+D / Ctrl+Shift+G | KNOWN_ISSUES_AND_FIXES.md | FIXED | Исторический фикс; код и тесты присутствуют, suite PASS; отдельный сценарий не перепрогонялся. |  |
| 1.3.2-05 | P2 | Вертикальный CJK OCR | KNOWN_ISSUES_AND_FIXES.md | VERIFIED | 2026-12-13 повтор: установлены `_vert` пакеты; 5 ignored vertical-тестов PASS (jpn/chi_sim auto), outlined caption PASS. | synthetic fixtures; реальные главы — см. real_chapter_* ignored. |
| 1.3.2-06 | P2 | Качество pivot-перевода | KNOWN_ISSUES_AND_FIXES.md | PARTIAL | Частично подтверждено; см. комментарий. | Pivot-перевод работоспособен, литературное качество не гарантировано. |
| 1.3.2-07 | P2 | Остаточные clippy warnings | KNOWN_ISSUES_AND_FIXES.md | VERIFIED | Проверено в этом аудите / текущий suite PASS. | Текущий clippy 0 warnings. |
| 1.3.2-08 | P2 | Windows GUI и установщик | KNOWN_ISSUES_AND_FIXES.md | NOT TESTED | Не проверено в текущей среде. | Windows GUI/NSIS в этой среде недоступны; Rust CI отдельно. |
| 1.3.2-09 | P2 | Updater signing | KNOWN_ISSUES_AND_FIXES.md | DEFERRED | Отложено; не блокирует основные workflow, нужен отдельный этап. | Updater signing требует production-ключей. |
| 1.3.2-10 | P2 | Linux-only release | KNOWN_ISSUES_AND_FIXES.md | DEFERRED | Отложено; не блокирует основные workflow, нужен отдельный этап. | Linux-only release — осознанное ограничение, не дефект кода. |
| 1.3.2-11 | P1 | Реальный GUI-импорт ZIP | KNOWN_ISSUES_AND_FIXES.md | FIXED | Исторический фикс; код и тесты присутствуют, suite PASS; отдельный сценарий не перепрогонялся. |  |
| 1.3.2-12 | P1 | Переключение страниц в GUI | KNOWN_ISSUES_AND_FIXES.md | PARTIAL | Частично подтверждено; см. комментарий. | Базовая навигация проверена; часть GUI-сценариев не автоматизирована. |
| 1.3.2-13 | P2 | Реальные OCR/MT сценарии | KNOWN_ISSUES_AND_FIXES.md | VERIFIED | Проверено в этом аудите / текущий suite PASS. | Реальные OCR/MT сценарии прогонялись в 1.4.x. |
| 1.3.2-14 | P1 | Активная страница не следовала за прокруткой | KNOWN_ISSUES_AND_FIXES.md | FIXED | Исторический фикс; код и тесты присутствуют, suite PASS; отдельный сценарий не перепрогонялся. |  |
| 1.3.2-15 | P1 | AltGr/Alt запускал команды редактора | KNOWN_ISSUES_AND_FIXES.md | FIXED | Исторический фикс; код и тесты присутствуют, suite PASS; отдельный сценарий не перепрогонялся. |  |
| 1.3.2-16 | P1 | Скрытые каталоги, приватность temp и staging | KNOWN_ISSUES_AND_FIXES.md | FIXED | Исторический фикс; код и тесты присутствуют, suite PASS; отдельный сценарий не перепрогонялся. |  |
| 1.4.0-01 | P2 | Пробелы между CJK-глифами в OCR | KNOWN_ISSUES_AND_FIXES.md | FIXED | Исторический фикс; код и тесты присутствуют, suite PASS; отдельный сценарий не перепрогонялся. |  |
| 1.4.0-02 | P2 | Вертикальный CJK-OCR | KNOWN_ISSUES_AND_FIXES.md | FIXED | Исторический фикс; код и тесты присутствуют, suite PASS; отдельный сценарий не перепрогонялся. |  |
| 1.4.0-03 | P2 | Целевой язык AI-перевода был жёстко русским | KNOWN_ISSUES_AND_FIXES.md | FIXED | Исторический фикс; код и тесты присутствуют, suite PASS; отдельный сценарий не перепрогонялся. |  |
| 1.4.0-04 | P2 | Нет повторов запросов переводчика | KNOWN_ISSUES_AND_FIXES.md | FIXED | Исторический фикс; код и тесты присутствуют, suite PASS; отдельный сценарий не перепрогонялся. |  |
| 1.4.0-05 | P2 | Нарезка длинного текста вставляла пустые строки | KNOWN_ISSUES_AND_FIXES.md | FIXED | Исторический фикс; код и тесты присутствуют, suite PASS; отдельный сценарий не перепрогонялся. |  |
| 1.4.0-06 | P2 | Маркер SentencePiece `▁` в офлайн-переводе | KNOWN_ISSUES_AND_FIXES.md | FIXED | Исторический фикс; код и тесты присутствуют, suite PASS; отдельный сценарий не перепрогонялся. |  |
| 1.4.0-07 | P2 | Остаточные Clippy warnings | KNOWN_ISSUES_AND_FIXES.md | FIXED | Исторический фикс; код и тесты присутствуют, suite PASS; отдельный сценарий не перепрогонялся. |  |
| 1.4.0-08 | P2 | Жёсткая версия `v1.3.2` в интерфейсе | KNOWN_ISSUES_AND_FIXES.md | FIXED | Исторический фикс; код и тесты присутствуют, suite PASS; отдельный сценарий не перепрогонялся. |  |
| 1.4.0-09 | P2 | Windows GUI/NSIS | KNOWN_ISSUES_AND_FIXES.md | NOT TESTED | Не проверено в текущей среде. | Windows GUI/NSIS недоступны. |
| 1.4.0-10 | P1 | AI LLM-провайдеры | KNOWN_ISSUES_AND_FIXES.md | VERIFIED | GUI: полный chapter-translation через OCR-панель → Gemini `gemini-3.1-flash-lite` PASS (2 региона, batch, insert, undo/redo, save/reopen, keyring, error 404 + recovery, смена языка). Rust `real_gemini_translation` PASS. | OpenRouter 402/blocked, Anthropic не проверялся — вне Gemini. |
| 1.4.0-11 | P2 | Updater signing | KNOWN_ISSUES_AND_FIXES.md | DEFERRED | Отложено; не блокирует основные workflow, нужен отдельный этап. | Updater signing отсутствует. |
| 1.4.0-12 | P2 | Полный экспорт из GUI | KNOWN_ISSUES_AND_FIXES.md | VERIFIED | GUI 2026-12-13: PNG, JPEG parts, JPEG-long, ZIP, CBZ, mobile, folder-only, PSD; page/pages/chapter/range; scale 50% + quality 60; non-empty guard; disk-full surfaced. Файлы проверены (identify/zip/PSD header). | Отмена экспорта не поддерживается — см. EXPORT-CANCEL-01. |
| 1.4.0-13 | P2 | Качество pivot на длинных текстах | KNOWN_ISSUES_AND_FIXES.md | PARTIAL | Частично подтверждено; см. комментарий. | Длинный pivot проверен ограниченно. |
| 1.4.0-14 | P2 | Dirty-флаг не сбрасывается после Undo до сохранённого состояния | KNOWN_ISSUES_AND_FIXES.md | FIXED | Исторический фикс; код и тесты присутствуют, suite PASS; отдельный сценарий не перепрогонялся. |  |
| 1.4.0-15 | P2 | Постоянная установка Disk Guard | KNOWN_ISSUES_AND_FIXES.md | DEFERRED | Отложено; не блокирует основные workflow, нужен отдельный этап. | Disk Guard daemon в песочнице без systemd. |
| 1.4.0-16 | P2 | Правая панель не должна самопроизвольно переключаться (1.3.1-09) | KNOWN_ISSUES_AND_FIXES.md | NOT TESTED | Не проверено в текущей среде. | См. 1.3.1-I; код не менялся. |
| 1.4.1-01 | P2 | Ветка v1.3.3 отсутствует в GitHub и локально | KNOWN_ISSUES_AND_FIXES.md | FIXED | Исторический фикс; код и тесты присутствуют, suite PASS; отдельный сценарий не перепрогонялся. |  |
| 1.4.1-02 | P2 | OCR-панель не открывалась при выборе инструмента | KNOWN_ISSUES_AND_FIXES.md | FIXED | Исторический фикс; код и тесты присутствуют, suite PASS; отдельный сценарий не перепрогонялся. |  |
| 1.4.1-03 | P2 | Inline-редактор после вставки закрывался/не открывался | KNOWN_ISSUES_AND_FIXES.md | FIXED | Исторический фикс; код и тесты присутствуют, suite PASS; отдельный сценарий не перепрогонялся. |  |
| 1.4.1-04 | P2 | Вертикальный китайский OCR | KNOWN_ISSUES_AND_FIXES.md | FIXED | Исторический фикс; код и тесты присутствуют, suite PASS; отдельный сценарий не перепрогонялся. |  |
| 1.4.1-05 | P2 | Реальные Gemini/OpenRouter | KNOWN_ISSUES_AND_FIXES.md | PARTIAL | Частично подтверждено; см. комментарий. | Gemini VERIFIED; OpenRouter без кредитов. |
| 1.4.1-06 | P2 | Dirty-флаг после Undo | KNOWN_ISSUES_AND_FIXES.md | FIXED | Исторический фикс; код и тесты присутствуют, suite PASS; отдельный сценарий не перепрогонялся. |  |
| 1.4.1-07 | P2 | Агент №2 не опубликовал ветку/PR | KNOWN_ISSUES_AND_FIXES.md | DEFERRED | Отложено; не блокирует основные workflow, нужен отдельный этап. | Организационный пункт, не дефект приложения. |
| 1.4.1-08 | P2 | Windows GUI/NSIS, updater, GUI-экспорт | KNOWN_ISSUES_AND_FIXES.md | DEFERRED | Отложено; не блокирует основные workflow, нужен отдельный этап. | Windows GUI/NSIS, updater и GUI-экспорт ограничены. |
| 1.4.2-01 | P2 | OCR не имел preprocessing | KNOWN_ISSUES_AND_FIXES.md | FIXED | Исторический фикс; код и тесты присутствуют, suite PASS; отдельный сценарий не перепрогонялся. |  |
| 1.4.2-02 | P2 | Page OCR выдавал один шумный регион | KNOWN_ISSUES_AND_FIXES.md | FIXED | Исторический фикс; код и тесты присутствуют, suite PASS; отдельный сценарий не перепрогонялся. |  |
| 1.4.2-03 | P2 | Публичный LibreTranslate без ключа давал HTTP 400 | KNOWN_ISSUES_AND_FIXES.md | FIXED | Исторический фикс; код и тесты присутствуют, suite PASS; отдельный сценарий не перепрогонялся. |  |
| 1.4.2-04 | P2 | Реальный Argos ja_en не устанавливался | KNOWN_ISSUES_AND_FIXES.md | FIXED | Исторический фикс; код и тесты присутствуют, suite PASS; отдельный сценарий не перепрогонялся. |  |
| 1.4.2-05 | P2 | Offline-перевод терял абзацы | KNOWN_ISSUES_AND_FIXES.md | FIXED | Исторический фикс; код и тесты присутствуют, suite PASS; отдельный сценарий не перепрогонялся. |  |
| 1.4.2-06 | P2 | Ручной OCR не сохранялся как регион | KNOWN_ISSUES_AND_FIXES.md | FIXED | Исторический фикс; код и тесты присутствуют, suite PASS; отдельный сценарий не перепрогонялся. |  |
| 1.4.2-07 | P2 | Повторный OCR затирал правки без подтверждения | KNOWN_ISSUES_AND_FIXES.md | FIXED | Исторический фикс; код и тесты присутствуют, suite PASS; отдельный сценарий не перепрогонялся. |  |
| 1.4.2-08 | P2 | Декоративные шрифты | KNOWN_ISSUES_AND_FIXES.md | OPEN | Проблема остаётся открытой. | Произвольные декоративные шрифты остаются model-limited. |
| 1.4.2-09 | P2 | Внешний OCR-движок | KNOWN_ISSUES_AND_FIXES.md | PARTIAL | Частично подтверждено; см. комментарий. | RapidOCR проверялся, но не интегрирован. |
| 1.4.2-10 | P2 | Windows GUI/NSIS, updater, GUI-экспорт | KNOWN_ISSUES_AND_FIXES.md | DEFERRED | Отложено; не блокирует основные workflow, нужен отдельный этап. | Windows GUI/updater/GUI-экспорт ограничены. |
| 1.4.3-01 | P2 | Традиционный китайский распознавался упрощённой моделью | KNOWN_ISSUES_AND_FIXES.md | FIXED | Исторический фикс; код и тесты присутствуют, suite PASS; отдельный сценарий не перепрогонялся. |  |
| 1.4.3-02 | P2 | Несколько OCR-рамок: перемещение, размер, удаление | KNOWN_ISSUES_AND_FIXES.md | FIXED | Исторический фикс; код и тесты присутствуют, suite PASS; отдельный сценарий не перепрогонялся. |  |
| 1.4.3-03 | P2 | Альтернативный OCR-движок (RapidOCR/PaddleOCR/ONNX) | KNOWN_ISSUES_AND_FIXES.md | PARTIAL | Частично подтверждено; см. комментарий. | Альтернативный OCR исследован, не интегрирован. |
| 1.4.3-04 | P2 | GUI-экспорт до реальных файлов | KNOWN_ISSUES_AND_FIXES.md | VERIFIED | GUI создал 001.png 800×1200, ZIP с 001.jpg 800×3600 и CBZ 001–003.jpg; файлы открыты. |  |
| 1.4.3-05 | P2 | Стресс-тест 50/100 страниц | KNOWN_ISSUES_AND_FIXES.md | FIXED | Исторический фикс; код и тесты присутствуют, suite PASS; отдельный сценарий не перепрогонялся. |  |
| 1.4.3-06 | P2 | Качество длинного pivot-перевода | KNOWN_ISSUES_AND_FIXES.md | PARTIAL | Частично подтверждено; см. комментарий. | Качество длинного pivot не гарантировано. |
| 1.4.3-07 | P2 | Полная изоляция сети для offline-перевода | KNOWN_ISSUES_AND_FIXES.md | DEFERRED | Отложено; не блокирует основные workflow, нужен отдельный этап. | Полная сетевая изоляция в песочнице не проверена. |
| 1.4.3-08 | P2 | Windows GUI/NSIS и updater signing | KNOWN_ISSUES_AND_FIXES.md | DEFERRED | Отложено; не блокирует основные workflow, нужен отдельный этап. | Windows GUI/NSIS и updater. |
| 1.4.3-09 | P2 | IME/Unicode в GUI | KNOWN_ISSUES_AND_FIXES.md | PARTIAL | Частично подтверждено; см. комментарий. | Linux IME проверен в 1.4.7; Windows/macOS нет. |
| 1.4.4-01 | P2 | Commit без изменений делал документ грязным | KNOWN_ISSUES_AND_FIXES.md | FIXED | Исторический фикс; код и тесты присутствуют, suite PASS; отдельный сценарий не перепрогонялся. |  |
| 1.4.4-02 | P2 | Валидный вертикальный CJK отбрасывался как шум | KNOWN_ISSUES_AND_FIXES.md | FIXED | Исторический фикс; код и тесты присутствуют, suite PASS; отдельный сценарий не перепрогонялся. |  |
| 1.4.4-03 | P2 | Page OCR не использовал вертикальную модель | KNOWN_ISSUES_AND_FIXES.md | FIXED | Исторический фикс; код и тесты присутствуют, suite PASS; отдельный сценарий не перепрогонялся. |  |
| 1.4.4-04 | P2 | Полное вертикальное чтение проигрывало частичному | KNOWN_ISSUES_AND_FIXES.md | FIXED | Исторический фикс; код и тесты присутствуют, suite PASS; отдельный сценарий не перепрогонялся. |  |
| 1.4.4-05 | P2 | Длинный offline-перевод обрезался | KNOWN_ISSUES_AND_FIXES.md | FIXED | Исторический фикс; код и тесты присутствуют, suite PASS; отдельный сценарий не перепрогонялся. |  |
| 1.4.4-06 | P2 | Real offline-тесты гонялись за ZPS_DATA_DIR | KNOWN_ISSUES_AND_FIXES.md | FIXED | Исторический фикс; код и тесты присутствуют, suite PASS; отдельный сценарий не перепрогонялся. |  |
| 1.4.4-07 | P2 | Текст в select «Переводчика» обрезан | KNOWN_ISSUES_AND_FIXES.md | FIXED | Исторический фикс; код и тесты присутствуют, suite PASS; отдельный сценарий не перепрогонялся. |  |
| 1.4.4-08 | P2 | Batch multi-region OCR | KNOWN_ISSUES_AND_FIXES.md | FIXED | Исторический фикс; код и тесты присутствуют, suite PASS; отдельный сценарий не перепрогонялся. |  |
| 1.4.4-09 | P2 | Отмена offline-перевода не прерывает backend | KNOWN_ISSUES_AND_FIXES.md | FIXED | Исторический фикс; код и тесты присутствуют, suite PASS; отдельный сценарий не перепрогонялся. |  |
| 1.4.4-10 | P2 | Windows GUI/NSIS | KNOWN_ISSUES_AND_FIXES.md | DEFERRED | Отложено; не блокирует основные workflow, нужен отдельный этап. | Windows GUI/NSIS. |
| 1.4.5-01 | P1 | Перемещение/размер/удаление OCR-рамки не отменялись | KNOWN_ISSUES_AND_FIXES.md | VERIFIED | Проверено в этом аудите / текущий suite PASS. |  |
| 1.4.5-02 | P1 | Batch OCR: история на каждый регион, потеря частичных результатов | KNOWN_ISSUES_AND_FIXES.md | VERIFIED | Проверено в этом аудите / текущий suite PASS. |  |
| 1.4.5-03 | P1 | Отмена offline-перевода не останавливала backend | KNOWN_ISSUES_AND_FIXES.md | VERIFIED | Проверено в этом аудите / текущий suite PASS. |  |
| 1.4.5-04 | P1 | Долгий cancel из-за крупного чанка | KNOWN_ISSUES_AND_FIXES.md | VERIFIED | Проверено в этом аудите / текущий suite PASS. |  |
| 1.4.5-05 | P1 | Ключи MT-провайдеров в localStorage | KNOWN_ISSUES_AND_FIXES.md | VERIFIED | Linux secret-service keyring: ключ Gemini сохранён и использован приложением; в localStorage не найден. |  |
| 1.4.5-06 | P1 | Экспорт молча перезаписывал файлы | KNOWN_ISSUES_AND_FIXES.md | VERIFIED | GUI в непустую папку: toast, экспорт не выполнен, файлы не перезаписаны. |  |
| 1.4.5-07 | P1 | Ошибка автосохранения была не видна | KNOWN_ISSUES_AND_FIXES.md | PARTIAL | Частично подтверждено; см. комментарий. | Инъекция ошибки диска не проводилась. |
| 1.4.5-08 | P1 | Offline MT IPC: path traversal / SSRF / размер текста | KNOWN_ISSUES_AND_FIXES.md | VERIFIED | Проверено в этом аудите / текущий suite PASS. |  |
| 1.4.5-09 | P1 | HTTP 402 и redaction | KNOWN_ISSUES_AND_FIXES.md | VERIFIED | Проверено в этом аудите / текущий suite PASS. |  |
| 1.4.5-10 | P1 | original.jpg перекодировался при каждом save | KNOWN_ISSUES_AND_FIXES.md | VERIFIED | Проверено в этом аудите / текущий suite PASS. |  |
| 1.4.5-11 | P1 | Совместимость старого manifest | KNOWN_ISSUES_AND_FIXES.md | VERIFIED | Проверено в этом аудите / текущий suite PASS. |  |
| 1.4.5-12 | P1 | Dirty после открытия проекта | KNOWN_ISSUES_AND_FIXES.md | FIXED | Исторический фикс; код и тесты присутствуют, suite PASS; отдельный сценарий не перепрогонялся. | Исправлено в этом аудите: AUDIT-01/AUDIT-02. |
| 1.4.5-13 | P1 | Multi-region batch/cancel GUI | KNOWN_ISSUES_AND_FIXES.md | PARTIAL | Частично подтверждено; см. комментарий. | Batch/cancel GUI не полностью автоматизирован. |
| 1.4.5-14 | P1 | Windows GUI/NSIS | KNOWN_ISSUES_AND_FIXES.md | DEFERRED | Отложено; не блокирует основные workflow, нужен отдельный этап. | Windows GUI/NSIS. |
| 1.4.5-15 | P1 | IME | KNOWN_ISSUES_AND_FIXES.md | PARTIAL | Частично подтверждено; см. комментарий. | Linux IME проверен; Windows/macOS нет. |
| 1.4.6-01 | P1 | Coalescing могла влить правку в чужую запись истории | KNOWN_ISSUES_AND_FIXES.md | FIXED | Исторический фикс; код и тесты присутствуют, suite PASS; отдельный сценарий не перепрогонялся. |  |
| 1.4.6-02 | P1 | clean.png заменялся до кодирования original.jpg | KNOWN_ISSUES_AND_FIXES.md | FIXED | Исторический фикс; код и тесты присутствуют, suite PASS; отдельный сценарий не перепрогонялся. |  |
| 1.4.6-03 | P1 | Неограниченное чтение project.json | KNOWN_ISSUES_AND_FIXES.md | FIXED | Исторический фикс; код и тесты присутствуют, suite PASS; отдельный сценарий не перепрогонялся. |  |
| 1.4.6-04 | P1 | Export scale из IPC мог вызвать OOM | KNOWN_ISSUES_AND_FIXES.md | FIXED | Исторический фикс; код и тесты присутствуют, suite PASS; отдельный сценарий не перепрогонялся. |  |
| 1.4.6-05 | P1 | Неограниченный glossary payload offline MT | KNOWN_ISSUES_AND_FIXES.md | FIXED | Исторический фикс; код и тесты присутствуют, suite PASS; отдельный сценарий не перепрогонялся. |  |
| 1.4.6-06 | P1 | Dirty после открытия проекта | KNOWN_ISSUES_AND_FIXES.md | FIXED | Исторический фикс; код и тесты присутствуют, suite PASS; отдельный сценарий не перепрогонялся. | Исправлено в этом аудите: AUDIT-01/AUDIT-02. |
| 1.4.6-07 | P1 | Batch multi-region OCR/cancel GUI | KNOWN_ISSUES_AND_FIXES.md | PARTIAL | Частично подтверждено; см. комментарий. | Batch/cancel GUI. |
| 1.4.6-08 | P1 | Windows GUI/NSIS | KNOWN_ISSUES_AND_FIXES.md | DEFERRED | Отложено; не блокирует основные workflow, нужен отдельный этап. | Windows GUI/NSIS. |
| 1.4.6-09 | P1 | IME composition | KNOWN_ISSUES_AND_FIXES.md | PARTIAL | Частично подтверждено; см. комментарий. | Linux IME проверен; Windows/macOS нет. |
| 1.4.6-10 | P1 | Decorative / outlined CJK | KNOWN_ISSUES_AND_FIXES.md | WONTFIX | Ограничение модели Tesseract, не дефект кода. | Улучшится с manga-OCR (фаза 4 плана). |
| 1.4.6-11 | P1 | Updater signing | KNOWN_ISSUES_AND_FIXES.md | DEFERRED | Отложено; не блокирует основные workflow, нужен отдельный этап. | Updater signing. |
| 1.4.6-12 | P1 | Rust dependency audit | KNOWN_ISSUES_AND_FIXES.md | VERIFIED | Проверено в этом аудите / текущий suite PASS. | cargo audit: 0 vulnerabilities. |
| 1.4.7-01 | P1 | OCR scoring награждал пунктуационный мусор | KNOWN_ISSUES_AND_FIXES.md | VERIFIED | Проверено в этом аудите / текущий suite PASS. |  |
| 1.4.7-02 | P1 | `chi_auto` переписывал упрощённую вертикаль в традиционную | KNOWN_ISSUES_AND_FIXES.md | VERIFIED | Проверено в этом аудите / текущий suite PASS. |  |
| 1.4.7-03 | P1 | Уязвимые Rust-зависимости | KNOWN_ISSUES_AND_FIXES.md | VERIFIED | Проверено в этом аудите / текущий suite PASS. |  |
| 1.4.7-04 | P1 | Настоящая IME-композиция | KNOWN_ISSUES_AND_FIXES.md | VERIFIED | Проверено в этом аудите / текущий suite PASS. |  |
| 1.4.7-05 | P1 | Обводочная подпись `抬头` | KNOWN_ISSUES_AND_FIXES.md | VERIFIED | Проверено в этом аудите / текущий suite PASS. | Закрыто 1.4.8; benchmark CER 0.000. |
| 1.4.7-06 | P1 | Windows GUI/NSIS | KNOWN_ISSUES_AND_FIXES.md | DEFERRED | Отложено; не блокирует основные workflow, нужен отдельный этап. | Windows GUI/NSIS. |
| 1.4.7-07 | P1 | Качество pivot-перевода | KNOWN_ISSUES_AND_FIXES.md | PARTIAL | Частично подтверждено; см. комментарий. | Качество pivot. |
| 1.4.7-08 | P1 | Unmaintained/yanked зависимости | KNOWN_ISSUES_AND_FIXES.md | DEFERRED | Отложено; не блокирует основные workflow, нужен отдельный этап. | Unmaintained/yanked warnings без patched-релизов. |
| 1.4.7-09 | P1 | Updater signing | KNOWN_ISSUES_AND_FIXES.md | DEFERRED | Отложено; не блокирует основные workflow, нужен отдельный этап. | Updater signing. |
| 1.4.8-01 | P1 | Обводочная подпись `抬头` | KNOWN_ISSUES_AND_FIXES.md | VERIFIED | Проверено в этом аудите / текущий suite PASS. |  |
| 1.4.8-02 | P1 | Регрессии обычного OCR | KNOWN_ISSUES_AND_FIXES.md | VERIFIED | Проверено в этом аудите / текущий suite PASS. |  |
| 1.4.8-03 | P1 | Произвольные декоративные шрифты | KNOWN_ISSUES_AND_FIXES.md | WONTFIX | Ограничение модели Tesseract, не дефект кода. | Улучшится с manga-OCR (фаза 4 плана); см. также 1.4.6-10. |
| 1.4.8-04 | P1 | Windows GUI / IME / updater | KNOWN_ISSUES_AND_FIXES.md | DEFERRED | Отложено; не блокирует основные workflow, нужен отдельный этап. | Windows GUI, IME, updater. |
| 1.4.9-01 | P1 | Профили манги, contextLevel и AI instructions | v1.4.9 release/audit | VERIFIED | Проверено: code + tests (mangaProfiles, settings v5, ai.rs). | Профили применяются, инструкции/контекст уходят в prompt. |
| 1.4.9-02 | P1 | Релиз v1.4.9: DEB/AppImage/тег | docs/RELEASE_1.4.9_AUDIT.md | VERIFIED | Релиз опубликован; тег v1.4.9 не менялся. | Не перезаписывать. |
| MW-D01 | P0 | Устаревший snapshot мог перезаписать новый | MULTI_WINDOW_STABILIZATION_REPORT | VERIFIED | seq + atomic accept + viewer tests PASS. |  |
| MW-D02 | P1 | Гонка начального snapshot и события | MULTI_WINDOW_STABILIZATION_REPORT | VERIFIED | applySnapshot + tests. |  |
| MW-D03 | P1 | Потеря события оставляла viewer stale | MULTI_WINDOW_STABILIZATION_REPORT | VERIFIED | focus/visibility + retry tests. |  |
| MW-D04 | P0 | Быстрая правка + закрытие обходили dirty | MULTI_WINDOW_STABILIZATION_REPORT | VERIFIED | always-defer close + GUI. |  |
| MW-D05 | P1 | Ошибка Save при закрытии | MULTI_WINDOW_STABILIZATION_REPORT | VERIFIED | save failure GUI: окно осталось. |  |
| MW-D06 | P1 | Discard оставлял recovery dirty | MULTI_WINDOW_STABILIZATION_REPORT | VERIFIED | markSessionClean. |  |
| MW-D07 | P2 | Нет auto-offer workspace | MULTI_WINDOW_STABILIZATION_REPORT | VERIFIED | RestoreWorkspaceModal + GUI. |  |
| MW-D08 | P1 | Offer брался из localStorage до backend | MULTI_WINDOW_STABILIZATION_REPORT | VERIFIED | offer by id после workspacesLoaded. |  |
| MW-D09 | P2 | Geometry не сохранялась | MULTI_WINDOW_STABILIZATION_REPORT | VERIFIED | x/y/maximized + GUI. |  |
| MW-D10 | P2 | Окно за экраном | MULTI_WINDOW_STABILIZATION_REPORT | VERIFIED | position_is_visible + GUI offscreen. |  |
| MW-D11 | P1 | Удалённая страница ломала restore | MULTI_WINDOW_STABILIZATION_REPORT | VERIFIED | clampPageIndex + tests. |  |
| MW-D12 | P1 | Ошибка одного окна отменяла restore | MULTI_WINDOW_STABILIZATION_REPORT | VERIFIED | partial restore. |  |
| MW-D13 | P2 | Лишние snapshot/неверный порядок items | MULTI_WINDOW_STABILIZATION_REPORT | VERIFIED | publish only with viewers + renderItems. |  |
| MW-D14 | P3 | Активное окно не обновлялось | MULTI_WINDOW_STABILIZATION_REPORT | VERIFIED | viewer-focused + main focus. |  |
| MW-D15 | P2 | Лимиты окон/workspace только в TS | MULTI_WINDOW_STABILIZATION_REPORT | VERIFIED | Rust limits + tests. |  |
| MW-D16 | P3 | Панель показывала старую geometry | MULTI_WINDOW_STABILIZATION_REPORT | VERIFIED | openWindowsPanel refresh. |  |
| MW-D17 | P2 | Старые payload без geometry | MULTI_WINDOW_STABILIZATION_REPORT | VERIFIED | serde default + test. |  |
| MW-D18 | P1 | Inline text draft не помечал dirty | MULTI_WINDOW_FINAL_AUDIT | VERIFIED | dirtyRef+setDirty; GUI draft close prompt. |  |
| AUDIT-01 | P0 | Открытие другой главы/проекта/new не проверяло dirty и могло потерять изменения | этот аудит | FIXED | UnsavedChangesModal + guardDirty; modal tests PASS; GUI: Ctrl+N при dirty показал модал. | Коммит этого аудита. |
| AUDIT-02 | P1 | savedStateRef не обновлялся при open/new с тем же path | этот аудит | FIXED | documentEpoch effect; dirty tests PASS. | Коммит этого аудита. |
| AUDIT-03 | P0 | Recovery мог стать «saved» после Undo | этот аудит | FIXED | savedOnLoadRef=false для recovery. | Коммит этого аудита. |

| LIM-01 | P2 | PSD-импорт отсутствует | AGENTS.md | DEFERRED | Stitcher предупреждает и пропускает `.psd`; UI не обещает импорт. | Отдельный этап. |
| LIM-02 | P3 | Advanced AI image editing отсутствует | AGENTS.md | WONTFIX | Не заявляется как функция; фиктивный endpoint не добавлялся. | Вне scope. |
| LIM-03 | P3 | Rich-text по отдельным словам не реализован | AGENTS.md | DEFERRED | Форматирование применяется к блоку; выделение нативное. | Отдельный этап. |
| LIM-04 | P3 | Пользовательская настройка горячих клавиш не реализована | AGENTS.md | DEFERRED | Есть централизованная карта и справочник. | Backlog. |
| LIM-05 | P3 | Произвольный поворот изображения (не 90/180/270) | AGENTS.md | DEFERRED | Не реализован. | Backlog. |
| LIM-06 | P3 | PSD-текст растровый, не редактируется в Photoshop | AGENTS.md | PARTIAL | Экспорт PSD работает, текст растеризуется. | Ограничение формата. |
| MW-L01 | P1 | Multi-Document (разные главы одновременно) | MULTI_WINDOW_FINAL_AUDIT | DEFERRED | Один документ на процесс; план — `docs/MULTI_DOCUMENT_ARCHITECTURE_PLAN.md` (MD-PLAN-01). | Следующий крупный этап; не начинать без плана. |
| MW-L02 | P2 | Спутники read-only, редактирование только в main | MULTI_WINDOW_UX.md | WONTFIX | Осознанная single-writer модель для защиты данных. | Не менять без CRDT/OT. |
| MW-L03 | P3 | Отдельного окна настроек нет | MULTI_WINDOW_UX.md | WONTFIX | Модальное окно настроек уже покрывает сценарий. | — |
| MW-L04 | P2 | Позиция/maximized geometry восстанавливается частично | MULTI_WINDOW_STABILIZATION_REPORT | PARTIAL | x/y/maximized сохраняются; позиция до максимизации Tauri не отдаёт. | Документировано. |
| MW-L05 | P3 | Окна не восстанавливаются автоматически после перезапуска | MULTI_WINDOW_UX.md | DEFERRED | Есть auto-offer workspace с согласием пользователя. | Backlog. |
| MW-L06 | P1 | OCR GUI в спутнике проверен | MULTI_WINDOW_FINAL_AUDIT | VERIFIED | GUI: выделение, распознавание (94 %), «В регионы», рамка в Original. | AI-перевод из OCR-панели не проверен. |
| MW-L07 | P2 | AI-перевод GUI | MULTI_WINDOW_FINAL_AUDIT | VERIFIED | GUI 2026-12-13: OCR-панель → Gemini chapter translation завершён (2 региона, batch, error/recovery), сохранение/переоткрытие сохраняет переводы и привязку. | Остаётся: пустой текст, timeout, отмена перевода — см. AUDIT-09. |
| MW-L08 | P2 | Windows/macOS GUI не проверены | MULTI_WINDOW_FINAL_AUDIT | NOT TESTED | Нет окружения; Linux GUI проверен. | Отдельный этап. |
| MW-L09 | P3 | Формальное RSS/heap-профилирование и mixed-DPI не проведены | MULTI_WINDOW_FINAL_AUDIT | PARTIAL | Повторные циклы окон прошли; профилировщик и mixed-DPI недоступны. | Backlog. |
| MW-L10 | P2 | Workspace восстанавливается только для открытого документа | MULTI_WINDOW_UX.md | PARTIAL | При отсутствии документа показывается причина, окна не открываются. | Осознанное ограничение. |
| MW-L11 | P3 | Snapshot передаёт полный vector/OCR/translation payload | MULTI_WINDOW_UX.md | PARTIAL | Debounce и публикация только при спутниках; большие главы требуют замера. | Оптимизировать при необходимости. |

| AUDIT-04 | P2 | Ошибка открытия диалога сохранения не показывалась и оставляла flow без результата | этот аудит | FIXED | saveProject ловит ошибку dialog и возвращает false; close/open modal остаётся | Коммит этого аудита. |

| AUDIT-05 | P1 | Первое OCR-выделение не запускало OCR из-за устаревшего cropRect в mouseup | этот аудит | FIXED | cropRectRef в CanvasStage; GUI: выделение → OCR 94 % → регион → спутник | final-ocr-fixed.png, final-ocr-region-satellite.png |

| AUDIT-06 | P2 | Режим агента был доступен для Gemini и давал ошибку | этот аудит | FIXED | supportsAgentMode + disabled checkbox; ChatPanel tests | final-ai-chat-response2.png |
| AUDIT-07 | P3 | ExportResultModal писал «JPEG» для PNG-экспорта | этот аудит | FIXED | Формат-нейтральный текст + test | final-export-page-png.png |

| AUDIT-08 | P2 | Запуск приложения с путём `.zpproj` открывал проект как папку с картинками | этот аудит | FIXED | Стартовый путь всегда шёл в `openChapterAt`; теперь `resolveStartupAction` распознаёт `.zpproj` и вызывает `openProjectAt`. GUI: запуск с `.zpproj` → 3 стр., перевод на месте (не 2 стр. из clean/original). Тесты `startupPath.test.ts`. | v1.4.9 startup-fix.png |

| AUDIT-09 | P3 | AI-перевод: часть граничных сценариев не проверена в GUI отдельно | этот аудит | PARTIAL | Проверены: ошибка провайдера (404), повторный запрос/восстановление, смена целевого языка, 2 региона batch, отсутствие дублей. Не проверены отдельно: пустой текст, timeout (отличать от 404), кнопка отмены перевода, смена Manga Profile. | |

| EXPORT-DF-01 | P3 | При нехватке места на диске остаётся усечённый файл экспорта | этот аудит | FIXED | Атомарная запись (temp+rename) в exporter.rs для JPEG/PNG/ZIP/CBZ и в psd.rs (TempGuard). GUI tmpfs 256K: ошибка ENOSPC показана, файлов не осталось. Тесты `encode_image_is_atomic_and_leaves_no_temp_files`, `cancel_guard_removes_partial_output_only_when_cancelled`. | v3-stage3 |

| EXPORT-CANCEL-01 | P3 | У экспорта нет кнопки отмены | ExportPanel | FIXED | `exporter::request_cancel` + команда `export_cancel` + кнопка «Отменить экспорт». Проверки по страницам удаляют частичный вывод. GUI: 24-стр. PSD, отмена → toast «Экспорт отменён», 0 файлов, UI разблокирован. | v3-stage3 |

| MD-PLAN-01 | P2 | Multi-Document: архитектурный план | этот аудит | VERIFIED | `docs/MULTI_DOCUMENT_ARCHITECTURE_PLAN.md`: текущее состояние, точки изменения, целевая архитектура, потоки, миграция, совместимость, этапы, риски, тесты. Реализация не выполнялась. | |

| MD-01 | P1 | Multi-Document: реестр документов в Rust | этот аудит | VERIFIED | `src-tauri/src/documents.rs` (active-slot swap), команды `doc_open_project/chapter/archive`, `doc_new_document`, `doc_list/activate/close`; 5 unit-тестов. GUI: два документа одновременно. | Живой документ — в `AppState.doc`; остальные в реестре. |

| MD-02 | P1 | Multi-Document: вкладки документов | этот аудит | VERIFIED | `DocumentTabs` + `lib/docTabs.ts` (тесты), dirty-индикатор, закрытие с защитой. GUI: 2 вкладки, переключение. | Длинные названия усекаются. |

| MD-03 | P1 | Multi-Document: изоляция состояния и Undo/Redo | этот аудит | VERIFIED | Снимки vector/OCR/переводов/истории/dirty на `docId`; сохранённая сигнатура восстанавливается. GUI: правка в A не меняет B, независимые Undo/Redo и dirty. | Растр/история — в Rust Document. |

| MD-L01 | P2 | Спутники привязаны к активному документу | этот аудит | PARTIAL | Read-only спутники продолжают работать для активного документа; у неактивного сохраняется только JS-состояние. | Расширить на `docId`-спутники — следующий этап. |

| MD-L02 | P2 | Autosave/recovery остаются однодокументными | этот аудит | FIXED | `autosave.zpproj`/`session.json` — один на процесс. | Per-document autosave + recovery implemented (Stage 4) and GUI-restored for 3 docs. |

| MD-L03 | P3 | Workspace восстанавливает один документ | этот аудит | PARTIAL | `workspaces.json` описывает один документ. | Per-document view workspace (page/zoom/split/compare) added to session; workspaces.json still single-doc. |

| MD-PERSIST-01 | P1 | Независимый per-document autosave | этот аудит | VERIFIED | `doc_autosave` пишет `autosave-<docId>.zpproj` для активного и неактивного документа; `recovery::mark_doc_dirty`. GUI: правка pa → autosave-файл с объектом → kill -9 → рестарт → восстановление. | Сессия v2 + autosave на диске проверены. |
| MD-SESSION-01 | P1 | Многодокументная сессия и восстановление | этот аудит | VERIFIED | session.json v2 (docs, clean, active, order), `load_document_session`, `doc_recovery_list`, `doc_recover`, модальное восстановление. GUI восстановил 1 документ; одновременное восстановление 2+ в GUI не прогнано (native folder chooser в headless). | GUI: 3 dirty docs restored after kill -9 (a/b/c with TXT-A/B/C, page restored). |
| MD-SAVE-ISO-01 | P1 | Независимое сохранение документов | этот аудит | VERIFIED | Каждый docId имеет свой project path (восстанавливается при activate); `save_project` пишет активный документ, `doc_autosave`/`save_inactive_to` — конкретный. `save_project` обновляет только совпадающий session entry. | Saving A не меняет B. |
| AI-ISO-01 | P1 | Изоляция AI/OCR-запросов по docId | этот аудит | FIXED | `lib/aiIsolation.ts` (RequestContext + planRequestApply), встроено в translateRegions и OCR; результат применяется только к исходному docId/epoch и неизменённым регионам. 7 unit-тестов. | GUI race не воспроизводился детерминированно. |
| AI-ISO-02 | P2 | Отклонение результата закрытого/переключённого документа | этот аудит | FIXED | planRequestApply → doc-closed/doc-switched/epoch-changed/duplicate; частично устаревшие регионы отбрасываются. Unit-тесты. | |
| MEM-LRU-01 | P2 | Ограничение резидентных документов (LRU) | этот аудит | PARTIAL | `MAX_RESIDENT_INACTIVE=6`; выгружаются только чистые документы с существующим project path, растры восстанавливаются из проекта при activate. Нет выгрузки несохранённых. Тест безопасности (не выгружает unknown/dirty). | Eviction доказана в GUI (resident 7→6, evicted 0→1) после фикса EVICT-SWITCH-01; reload именно выгруженного документа отдельно не изолирован (переключение на документы рендерится, но выгруженный id не идентифицирован). |
| MEM-PROF-01 | P3 | Инструментация памяти реестра | этот аудит | VERIFIED | `doc_registry_stats` → open/live/residentInactive/evicted/maxResidentInactive; unit-тест. | Формальный RSS/heap профилировщик недоступен. |

| PROD-REC-01 | P1 | Бесконечная рекурсия при очистке autosave-каталога (stack overflow) | этот аудит | FIXED | `recovery::remove_dir_if_present` рекурсивно вызывал себя для `<name>.backup` → неограниченная рекурсия; любой save вызывал stack overflow в тестах. Заменено на однократное удаление каталога и его `.backup`. `cargo test` 245 passed. | Обнаружено существующими save-тестами. |

| MD-MULTIPATH-01 | P1 | Открытие нескольких документов через startup args | этот аудит | VERIFIED | `startup_paths` + boot loop; GUI: `a b c` → 3 вкладки в порядке, без phantom/duplicate. | docs/acceptance-stage5/01. |
| MD-WORKSPACE-01 | P2 | Per-document workspace (page/zoom/split) | этот аудит | PARTIAL | Snapshot+session workspace, `sanitizeDocWorkspace` (tests); GUI: page restored; zoom/split не менялись в GUI. | page restore GUI PASS; zoom/split реализованы+unit-тест, не менялись в GUI. |
| PAGE-INFO-01 | P2 | Проект без page_infos открывался с 0 страниц | этот аудит | FIXED | `open_project` возвращает `document.page_infos` после ensure_pages; compile+fmt, покрыто загрузкой легаси-проектов. | |
| RENDER-TILE-01 | P2 | IndexSizeError загрузки тайлов при переключении/восстановлении | этот аудит | FIXED | На switch/restore canvas логирует `sh value is not equal to height`, тост «Ошибка загрузки тайлов»; контент рисуется, но тайл может быть пустым. | get_tile возвращает фактические w/h; ImageData по фактическим размерам; docKey (docId:epoch) в инвалидации/guard. GUI: 51 переключение без ошибки, canvas корректный. |
| MEM-RSS-01 | P3 | RSS-замеры multi-doc | этот аудит | PARTIAL | 8 saved docs: VmRSS 191 856→197 908 kB; 2/5/10 матрица и heap NOT TESTED. | |

| EVICT-SWITCH-01 | P1 | Eviction не запускалась при переключении вкладок | этот аудит | FIXED | `activate()` сташил документ инлайн без evict; вызов `evict_locked` после активации. GUI: resident 7→6, evicted 0→1. | см. RENDER-TILE/MEM-LRU evidence |
| TILE-HEADER-01 | P2 | get_tile возвращал данные без фактических размеров (clamp) → IndexSizeError | этот аудит | FIXED | Заголовок w/h + ImageData по фактическим размерам; degenerate→1x1. | покрыто RENDER-TILE-01 |

| TILE-NOTOPEN-01 | P3 | Транзиентный тост «Глава не открыта» при первоначальном multi-open | этот аудит | OPEN | Тайл запрашивается до установки live-документа при быстром multi-open; контент затем рисуется. Косметика. | Не исправлено. |
| PROJECT-LIMIT-01 | P0 | Проект сохранялся с изображением больше лимита загрузки и потом не открывался | этот аудит | FIXED | Единый `MAX_PROJECT_PIXELS` (250 МП) в `save_project`/`load_project`; save проверяет до записи; фикстуры `header-250m*.png`. | |
| CROP-FULLPAGE-01 | P0 | Crop: полное выделение страницы не удаляло её, а давало ошибку | этот аудит | FIXED | `delete_page_region` делегирует в `delete_page`; frontend `coversWholePage` → `api.deletePage`; `cropTargetForRect` считает пересечение и возвращает `null` при промахе. Rust 3 теста + `pageCrop.test.ts`. | docs/CROP_FULL_PAGE_FIX.md |

## Сводка

Всего пунктов: **211**. VERIFIED: **55**, FIXED: **95**, OPEN: **4**, PARTIAL: **26**, NOT TESTED: **5**, DEFERRED: **23**, WONTFIX: **3**.

## 2026-12-22 — smart localization modules

| ID | Статус | Проблема / решение |
| --- | --- | --- |
| LOCAL-01 | FIXED | Кириллица: Comic Neue без глифов; встроен Balsamiq Sans + coverage-aware выбор. |
| LOCAL-02 | VERIFIED | Глава 70: 23 облачка, 0 CJK, 0 missing glyphs, 85 PNG/PDF. |
| CROP-01 | IMPLEMENTED | Content-aware smart crop с проверкой удаляемых полос на рисунок. |
| CROP-02 | IMPLEMENTED | Blank/duplicate/split/page-kind эвристики. |
| CROP-03 | PARTIAL | Deskew ±3° и preview; ручной редактор границ в UI не готов. |
| VISION-01 | IMPLEMENTED | RegionKind + reading order; эвристика, не ML. |
| VISION-02 | DEFERRED | ML-детектор PR #15 не слит; UI-интеграция ONNX не выполнена. |
| DIALOG-01 | IMPLEMENTED | DialogueUnit, межстраничная склейка, speaker из глоссария. |
| TRANS-01 | IMPLEMENTED | Контекст + глоссарий + независимый review + quality issues. |
| TRANS-02 | PARTIAL | Provider fallback есть; Character context без распознавания лиц. |
| CLEAN-01 | VERIFIED | p20/36/43 главы 70 не изменены; локальная заливка вместо прямоугольного blur. |
| LETTER-01 | IMPLEMENTED | Реальные метрики, стили по типу, запрет разрыва слов. |
| QA-01 | IMPLEMENTED | Отдельные scores + qa/*.png диагностика. |
| QA-02 | PARTIAL | Нет ground-truth набора для детекции/перевода. |
| UI-01 | PARTIAL | Tauri-команды analyze_pages/apply_smart_crops есть; отдельный preview-экран не готов. |
| DOC-01 | FIXED | Добавлены PROJECT_ARCHITECTURE, SMART_PAGE_PROCESSING, OCR_AND_VISION, TRANSLATION_ENGINE, IMAGE_CLEANING_AND_LETTERING, EXPORT_AND_COMPOSITION, QUALITY_ASSURANCE, DEVELOPMENT_GUIDE. |

### Verification 2026-12-22 (independent chapter 69)

- Smart crop: 16/82 pages cropped, 4 exact duplicates detected, 0 blank,
  0 split candidates; all 82 pages present.
- OCR: 105 raw / 44 kept / 61 rejected; 28 logical bubbles; 2 cross-page,
  2 re-OCR.
- Translation: 26 units; 24 automatic translations cached; 12 rendered safely;
  16 bubbles restored untouched because OCR covered only part of the bubble or
  cleaning would damage the outline.
- QA: detection 0.81, translation 0.43, cleaning 1.0, lettering 0.43,
  composition 1.0; 0 CJK/truncated/fragments/missing glyphs in rendered items.
- PDF 82 pages; long PNG 800×40015.
- Rust 380 passed / 38 ignored; fmt PASS; tsc PASS; npm 463/464 (one flaky
  WindowViewer timing test, passes alone).
- Gemini free-tier quota exhausted during the final run; final pass reused the
  automatic OCR/translation cache, no manual coordinates/translations.
