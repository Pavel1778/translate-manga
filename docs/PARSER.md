# Парсер глав (twmanga)

Rust-порт Python-скрипта (Playwright + Pillow) для скачивания глав с
`twmanga.com`. Python в бандл не входит и не вызывается: браузером управляет
`chromiumoxide` через CDP, изображения качает `reqwest`, постобработка — `image`.

## CLI

```bash
# discovery по slug + выбор глав
tmanga parse --slug shaoshuaimeitianduzaichicu-bianyuewenhua \
  --chapters 70-80,85 --out ~/Загрузки/Перевод --profile ~/.twmanga-profile --headless

# одна глава по прямому URL
tmanga parse --url "https://www.twmanga.com/comic/chapter/<slug>/0_70.html" \
  --out ~/Загрузки/Перевод --headless

# только показать, что будет скачано
tmanga parse --slug <slug> --chapters latest:5 --out /tmp/x --dry-run
```

Флаги: `--slug`/`--url` (взаимоисключающие), `--chapters`, `--out`,
`--profile` (по умолчанию `.twmanga-profile`), `--headed`/`--headless`
(по умолчанию видимый браузер — для логина/капчи), `--workers` (6),
`--dry-run`, `--json`, `--split-tall`, `--max-height` (4000), `--merge-full`.

Селектор глав: `70-80`, `70-80,85,90-92`, `70..80:2`, `latest:5`, `latest`,
`all`. Номер главы берётся из `data-chapter`, затем из текста ссылки, затем из
`0_N(_M).html`; жёсткого `range(70, 81)` больше нет.

## Как работает

1. **Discovery** (`parser::discover`): открыть страницу манги, разобрать ссылки
   `a[href*='/comic/chapter/']`, сгруппировать части одной главы
   (`0_70.html` + `0_70_2.html`) по номеру, отсортировать URL.
2. **Сбор изображений** (`parser::collect_part`), три уровня:
   - DOM уже содержит `img`/`amp-img` с `naturalWidth/Height` — не скроллим;
   - иначе скроллим контейнер `.comic-contain, .chapter-main` (или страницу) до
     стабилизации `scrollHeight` (3 раунда, шаг 80% высоты, до 200 итераций);
   - иначе regex по HTML (`src`/`data-src`/`data-original`/`data-lazy-src`) —
     fallback для AMP.
   Фильтр: `naturalWidth/Height >= 450`, либо путь содержит `/comic/`,
   `scomic`, `chapter` (AMP-эвристика). Дубликаты URL удаляются.
3. **Кэш** (`parser::cache`): `chapter_N.json` в `<profile>/cache`; повторный
   запуск не открывает страницу заново.
4. **Скачивание** (`parser::download`): `reqwest` с куками из браузера и
   `Referer` того же origin, до 6 воркеров, 3 ретрая с задержкой
   `1.5 с × попытка`, лимит 200 МБ на изображение, атомарная запись
   (`NNN.ext` + rename), resume по существующим файлам с ненулевым размером.
5. **Постобработка** (`parser::postprocess`): `split_tall` режет страницы выше
   `max_height` на `NNN_1.ext`, `NNN_2.ext`; `merge_full` склеивает главу в
   `full_chapter.jpg` (ширина = максимум, узкие страницы по центру на белом).

## Chromium

Бандл Chromium не включает: используется установленный Chrome/Chromium
(`/usr/bin/chromium`, `chromium-browser`, `google-chrome`) или `CHROME`.
Профиль постоянный (`--user-data-dir`), поэтому логин и куки переживают
перезапуск. Видимый режим по умолчанию — пользователь проходит проверку/вход;
`--headless` подходит для уже авторизованного профиля (капчу в headless не
пройти). Автоскачивание Chromium при первом запуске не реализовано.

## Безопасность

- только `http`/`https`; `file:`, `javascript:`, `data:` отклоняются;
- имена файлов генерируются по индексу (`001.jpg`), имена от сайта не
  используются — обход `../` невозможен;
- лимит размера изображения и таймауты; количество страниц ограничено
  селектором;
- `Referer` уходит только на origin изображения;
- куки и профиль остаются локально, ничего не логируется и не отправляется.

## Тесты

- юнит: селектор глав, разбор ссылок/номеров, фильтр изображений,
  расширения, `Referer`, split/merge/normalize, кэш;
- интеграция скачивания: локальный `tiny_http` — параллельность, resume
  (повторный запуск не качает), ретраи (500×2 → 200), 404, лимит размера;
- браузерный E2E: `ZPS_PARSER_BROWSER=1` — локальный HTTP-сервер + локальный
  Chromium, проверка сбора изображений;
- реальный `twmanga.com` **не проверялся**: нужен вход/капча и сеть.

## Ограничения

- Селекторы `a[href*='/comic/chapter/']` и контейнер `.comic-contain,
  .chapter-main` нужно сверить с реальным DOM сайта (в песочнице нет доступа).
- Generic-адаптер для других сайтов не реализован; `twmanga` — единственный.
- Стадии `download` в TOML пока нет — только CLI.
- GUI-диалог не подключён: следующий шаг — команда Tauri + прогресс/отмена.
- Отмена в CLI по Ctrl+C не перехватывается (скачивание прервётся процессом).
- Дробные главы (`70.5`) сводятся к целому номеру.

## Зависимости

- `chromiumoxide` 0.9 (MIT/Apache-2.0) — CDP-клиент, Chromium не бандлит;
- `regex` 1, `url` 2, `futures` 0.3 — уже были в дереве транзитивно.
