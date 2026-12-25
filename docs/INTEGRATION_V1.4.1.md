# Интеграция v1.4.1

Дата: 2026-12-12. Роль: интеграционный агент №1.

## 1. Исходное состояние

| Параметр | Значение |
| --- | --- |
| Репозиторий | `https://github.com/Pavel1778/translate-manga` |
| `main` / `origin/main` до работы | `04c6b085427d57cb161e383e55f8b3082a3399cf` |
| Тег `v1.4.0` | `07ed9f1` → commit `4b84f24` |
| Тег `v1.3.2` | `3bde3e7` → commit `93d9504` |
| Ветки на GitHub | только `main` |
| Открытые PR | нет |
| Рабочее дерево | чистое |
| Merge/rebase/cherry-pick | не выполнялись |

## 2. Судьба v1.3.3 Functional Completion

Заявленная ветка `feature/v1.3.3-functional-completion` и коммиты
`eaa9694`, `05ab3e2`, `aba4ab8` **отсутствуют**:

- `git ls-remote --heads origin` — только `main`;
- GitHub API `repos/.../commits/{sha}` для всех трёх SHA — `422 No commit found`;
- `git cat-file -t` — объекты не найдены;
- `git fsck --unreachable` — только локальный pre-rebase коммит v1.4.0;
- единственный доступный bundle (`/workspace/project/.backups/…`) содержит
  историю до v1.4.0 и не содержит v1.3.3;
- других клонов и bundle в `/workspace`, `/tmp`, `/home`, `/mnt` нет.

Вывод: получить ветку v1.3.3 нельзя. Её документированное поведение
восстановлено на базе v1.4.0 (коммит `0d76efc`).

## 3. Интеграционная база

| Параметр | Значение |
| --- | --- |
| Ветка | `feature/v1.4.1-integration` |
| База | `04c6b08` (v1.4.0 + post-release docs) |
| Функциональный коммит | `0d76efc` |
| Версия 1.4.1 | `167139b` |
| Handoff base | `167139b` (см. `AGENT_HANDOFF_V1.4.1.md`) |

## 4. Трассировка v1.3.3 → v1.4.1

| v1.3.3 | Ожидаемое поведение | Статус в v1.4.1 | Доказательство |
| --- | --- | --- | --- |
| `eaa9694` | старт ветки | **RECONSTRUCTED** | ветка создана от v1.4.0 |
| `aba4ab8` | OCR-панель открывается при выборе OCR | **RECONSTRUCTED** | `changeTool` → `setRightTab("ocr")` |
| `aba4ab8` | inline-редактор не закрывается после вставки | **RECONSTRUCTED** | `insertItemAndEdit`, контекст истории, GUI-проверка |
| `05ab3e2` | реальный Gemini | **VERIFIED** | `real_gemini_translation` PASS (`gemini-3.5-flash-lite`) |
| `05ab3e2` | реальный OpenRouter | **BLOCKED (402)** | запрос дошёл, у аккаунта нет кредитов |
| `05ab3e2` | вертикальный CJK | **VERIFIED** | `ocr_region_reads_vertical_japanese`, `…_chinese` PASS |
| — | OCR → правка → офлайн-перевод → вставка | **VERIFIED ранее в 1.4.0** | GUI 1.4.0, повторяется в 1.4.1 |
| — | фигуры, Undo/Redo, Crop, ZIP/CBZ, экспорт, `.zpproj`, Split View | **VERIFIED ранее в 1.4.0** | см. `ACCEPTANCE_TEST_V1.4.0.md` |

## 5. Трассировка v1.4.0 → v1.4.1

| Компонент v1.4.0 | Сохранено |
| --- | --- |
| Вертикальный OCR `jpn_vert`/`chi_sim_vert`/… | да |
| CJK-склейка без пробелов | да |
| Целевой язык AI-перевода (14 языков, настройки v4) | да |
| Повторы 429/5xx/сеть | да |
| Сохранение абзацев при нарезке | да |
| Очистка `▁` в офлайн-переводе | да |
| Clippy 0 | да |
| Динамическая версия в MenuBar | да |
| Disk Guard | да |
| Linux DEB/AppImage, SHA256 | пересобираются для 1.4.1 |

## 6. Сохранность Git

- Перед работой создан bundle:
  `/workspace/project/.backups/translate-manga-v1.4.1-base-20261212.bundle`.
- Снимки: `refs-before-v1.4.1.txt`, `tags-before-v1.4.1.txt`,
  `reflog-before-v1.4.1.txt`.
- `git fsck` — без ошибок.
- Force push, reset --hard, clean -fdx не выполнялись.
- Теги `v1.3.2` и `v1.4.0` не изменялись.

## 7. Остаётся

- Получить и интегрировать ветку агента №2 (см. handoff).
- Финальный release gate, сборка DEB/AppImage, SHA256, GitHub Release v1.4.1.

## 8. Второй агент

На момент финализации на GitHub не появилось ни ветки, ни PR агента №2:
доступны только `main` и `feature/v1.4.1-integration` (draft PR №7).
Чтобы не блокировать релиз, функциональный аудит выполнен агентом №1:

- dirty-флаг после Undo исправлен (`isDirtyAfterHistory`, `dirty.test.ts`);
- OCR-панель и inline-редактор проверены в GUI;
- реальные Gemini/OpenRouter тесты добавлены;
- вертикальный китайский OCR проверен.

Handoff сохранён в `docs/AGENT_HANDOFF_V1.4.1.md`; статус агента №2 —
`NOT DELIVERED`, scope покрыт fallback-аудитом.

## 9. Коммиты интеграции

| Коммит | Содержание |
| --- | --- |
| `0d76efc` | восстановление поведения v1.3.3, OCR-скоринг, вертикальный CN, Gemini/OpenRouter тесты |
| `167139b` | версия 1.4.1 |
| `2487910` | integration/handoff docs |
| `39385e0` | dirty-флаг + `dirty.test.ts` |


## 10. Финальный релиз

| Параметр | Значение |
| --- | --- |
| Итоговый `main` | `07a16ed467c8fc0cccda0a48e7464b562726a65c` |
| Тег `v1.4.1` | `4f42f85` → `07a16ed` |
| GitHub Release | https://github.com/Pavel1778/translate-manga/releases/tag/v1.4.1 |
| CI | 48977469104 (branch) and 48978281098 (main) success; Windows 192 PASS/15 ignored |
| Post-release `main` | `329e3b5` |
| DEB SHA256 | `7aa81cb3…dfb295` |
| AppImage SHA256 | `b9322dd7…ae7a29` |

Скачанные из релиза файлы проверены `sha256sum -c` — оба `OK`.
