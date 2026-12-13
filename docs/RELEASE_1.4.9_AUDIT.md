# Аудит релиза v1.4.9

Дата: 2026-12-13. Ветка: `feature/v1.4.9-multi-window-ux`.
База функциональности: коммит `6c4212a` (профили манги и контекст перевода).

## Версия

- `package.json` — `1.4.9`
- `package-lock.json` — корневой пакет `1.4.9`
- `src-tauri/Cargo.toml` — `1.4.9`
- `src-tauri/Cargo.lock` — пакет `zato-pereveli-studio` `1.4.9`
- `src-tauri/tauri.conf.json` — `1.4.9`
- DEB control — `Package: zato-pereveli-studio`, `Version: 1.4.9`,
  `Architecture: amd64`

Версии зависимостей не менялись.

## Изменения релиза

- Профили манги (`src/lib/mangaProfiles.ts`): язык OCR, целевой язык, уровень
  контекста, инструкции, глоссарий и стиль текста; хранение в `localStorage`
  (`zps-manga-profiles`), безопасная нормализация битых записей.
- `AppSettings` версия 5: `contextLevel`, `aiInstructions`, `activeProfileId`;
  миграция старых настроек.
- Радиус контекста 0/1/2/4 (`off/low/medium/high`) в
  `translationContext(...)`.
- `ai_translate_batch` принимает `instructions`; системный промпт собирает
  `translation_messages` (unit-тесты в `src-tauri/src/ai.rs`).
- UI «Настройки ИИ»: выбор/сохранение/удаление профиля, уровень контекста,
  поле инструкций.
- Обновлены тесты, `CHANGELOG.md`, `README.md`, `AGENTS.md`.

## Проверки

Один последовательный цикл, все шаги успешны:

| Проверка | Результат |
| --- | --- |
| `npx tsc --noEmit` | PASS |
| `npx vitest run` | 45 файлов, 333 теста PASS |
| `npm run build` | PASS (Vite, dist собран) |
| `cargo test --locked` | 227 PASS, 32 ignored |
| `cargo clippy --all-targets --locked` | 0 warnings |
| `cargo fmt --check` | PASS |

## Артефакты

| Файл | Размер | SHA256 |
| --- | --- | --- |
| `releases/1.4.9/zato-pereveli-studio_1.4.9_amd64.deb` | 6 354 194 Б (6,06 МиБ) | `4e8a8a1b2e86055b876f97666220ccade420b992a049ad25b7087fd0381d0c14` |
| `releases/1.4.9/zato-pereveli-studio_1.4.9_amd64.AppImage` | 87 394 808 Б (83,35 МиБ) | `fdca078d11630ef7e7f60bb8144e72e630e648ec91cd42fcc4452ab7e848ee21` |

SHA256SUMS: `releases/1.4.9/SHA256SUMS.txt`.

DEB собран `npx tauri build --bundles deb`. AppImage собран
`scripts/package_appimage_container.sh` (без `/dev/fuse`, через
`APPIMAGE_EXTRACT_AND_RUN=1`). AppImage не коммитится: правило
`releases/*/*.AppImage`.

## Проверка запуска

Среда: Xvfb `:98` (1600×1000×24), отдельные `ZPS_DATA_DIR`.

| Запуск | Результат |
| --- | --- |
| Release-бинарник `/tmp/target/release/zato-pereveli-studio` | окно «Зато Перевели Studio» открылось, процесс жив |
| Установленный DEB `/usr/bin/zato-pereveli-studio` | `dpkg-query` → `1.4.9 installed`; окно открылось |
| AppImage `APPIMAGE_EXTRACT_AND_RUN=1` | окно «Зато Перевели Studio» открылось |

Критических ошибок в логах нет. В логах WebKitGTK присутствуют только
предупреждения о применении scheduling attributes в песочнице
(`ThreadingPOSIX.cpp`), на работу окна не влияют.

Скриншоты:

- `docs/acceptance-v1.4.9/v149_release_binary.png`
- `docs/acceptance-v1.4.9/v149_deb_installed.png`
- `docs/acceptance-v1.4.9/v149_appimage.png`

## Известные ограничения

- Windows GUI/NSIS и macOS в этом проходе не собирались и не проверялись.
- Updater не подписан.
- Pivot-перевод офлайн-моделей буквальный.
- Качество инструкций и контекста зависит от выбранной модели.
- AppImage публикуется ассетом, в git не хранится.

## Публикация (выполняет пользователь)

Push и GitHub Release в этом проходе не выполнялись.

```bash
git push -u origin feature/v1.4.9-multi-window-ux
```

После слияния/публикации ветки:

```bash
gh release create v1.4.9 \
  releases/1.4.9/zato-pereveli-studio_1.4.9_amd64.deb \
  releases/1.4.9/zato-pereveli-studio_1.4.9_amd64.AppImage \
  releases/1.4.9/SHA256SUMS.txt \
  releases/1.4.9/RELEASE_NOTES.md \
  releases/1.4.9/KNOWN_LIMITATIONS.md \
  --title "Зато Перевели Studio 1.4.9" \
  --notes-file releases/1.4.9/RELEASE_NOTES.md
```

Тег `v1.4.9` создаётся на релизном коммите после слияния в `main`.
Теги `v1.4.8` и старше не перезаписывать.
