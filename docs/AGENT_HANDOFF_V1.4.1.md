# Handoff агенту №2 — v1.4.1

Дата: 2026-12-12. От: интеграционного агента №1.

## 1. Репозиторий и база

| Параметр | Значение |
| --- | --- |
| Repo | `https://github.com/Pavel1778/translate-manga` |
| Integration branch | `feature/v1.4.1-integration` |
| Base SHA | `167139b97c67920282c5fe0c5585cdbb3571ca13` |
| Base version | `1.4.1` |
| Main (не трогать) | `04c6b08` |

Ветка будет опубликована на GitHub. Работай **только** от `167139b` или от
более позднего коммита integration-ветки, если он появится. Не используй
`main` как базу.

## 2. Что уже интегрировано

- Вся история `main` и v1.4.0 (`04c6b08`).
- Восстановленные изменения v1.3.3:
  - OCR-панель открывается при выборе инструмента OCR;
  - вставка текста из OCR/перевода/буфера открывает inline-редактор и не
    закрывает его сразу; история — одна запись на commit, отмена чистая;
  - вертикальный китайский OCR + фикстура;
  - реальные тесты Gemini/OpenRouter (ignored);
  - OCR-скоринг с нижним порогом уверенности.
- Все изменения v1.4.0 сохранены (вертикальный CJK, целевой язык, повторы,
  форматирование, SentencePiece, Clippy, Disk Guard).

Трассировка: `docs/INTEGRATION_V1.4.1.md`.

## 3. Что нужно от агента №2

Функциональный аудит и исправления пользовательских сценариев **без**
переписывания уже интегрированного. Приоритеты:

1. Dirty-флаг после Undo до сохранённого состояния (1.4.0-14).
2. OCR → правка → офлайн-перевод → вставка на страницу: регресс после
   изменения inline-редактора.
3. Экспорт из GUI до конца (JPEG/ZIP), открытие результата сторонним
   просмотрщиком.
4. Сохранение/открытие `.zpproj`, повторное открытие, page_infos.
5. Split View, горячие клавиши (включая русскую раскладку), фигуры/Crop/Undo.
6. Ошибки AI-провайдеров в UI (без реальных ключей в тестах).
7. Любые найденные race conditions/stale state с regression-тестом.

Для каждого исправления — regression-тест. Не отключай существующие тесты.

## 4. Файлы, которые нельзя менять без согласования

- `package.json`, `src-tauri/tauri.conf.json`, `src-tauri/Cargo.toml`,
  `src-tauri/Cargo.lock` — версия и release-конфигурация;
- `releases/**`, теги, GitHub Releases;
- `docs/INTEGRATION_V1.4.1.md`, `docs/AGENT_HANDOFF_V1.4.1.md`;
- `.github/workflows/**` — только по согласованию;
- `openhands-disk-guard/**` — вне scope функционального аудита.

Если без изменения этих файлов нельзя — опиши причину в PR.

## 5. Как передавать изменения

1. Создай ветку от точного base SHA:
   ```bash
   git fetch origin
   git checkout -b agent-2/v1.4.1-functional 167139b97c67920282c5fe0c5585cdbb3571ca13
   ```
2. Коммить небольшими логическими изменениями с тестами.
3. Push **своей** ветки (без force push):
   ```bash
   git push -u origin agent-2/v1.4.1-functional
   ```
4. Открой PR в `feature/v1.4.1-integration` (не в `main`).
5. В PR укажи: base SHA, что изменено, какие тесты запущены, что не проверено.

Не передавай изменения через локальные каталоги, архивы или незакоммиченные
файлы: у агента №1 нет доступа к твоей файловой системе.

## 6. Обязательные проверки перед PR

```bash
npm ci
npm test
npx tsc --noEmit
npm run build
npm audit --audit-level=high

cd src-tauri
CARGO_TARGET_DIR=/tmp/target cargo fmt --check
CARGO_TARGET_DIR=/tmp/target cargo test --locked
CARGO_TARGET_DIR=/tmp/target cargo clippy --locked --all-targets
```

Дополнительно, если доступно: `ocr_region_reads_vertical_*`,
`real_gemini_translation`, GUI-сценарии.

## 7. Что уже проверено (не переделывать без причины)

- Frontend 294 PASS; Rust 193 PASS + 15 ignored (до работы агента №2).
- Реальный Gemini PASS (`gemini-3.5-flash-lite`).
- OpenRouter: запрос дошёл, **402 Insufficient credits** — не считается
  успешным переводом.
- Вертикальный японский и китайский OCR PASS.
- v1.4.0 GUI: ZIP, OCR, офлайн-перевод, вставка, Split View, фигуры.
- Linux DEB/AppImage v1.4.0 опубликованы; для 1.4.1 будут пересобраны.

## 8. Статус

Ожидается PR агента №2. Релиз v1.4.1 не выпускается до его завершения или до
явной фиксации, что агент №2 недоступен.
