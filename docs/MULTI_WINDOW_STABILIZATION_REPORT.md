# Multi-Window UX — stabilization report

База: v1.4.9 (`2b8aa8f`), реализация Multi-Window `eb6f93c`.
Ветка: `feature/multi-window-ux`. Версия приложения не повышалась, тег `v1.4.9`
не изменялся, push/релиз не выполнялись.

## 1. Аудит

Проверены `App.tsx`, `WindowViewer`, `SplitView`, `WindowsPanel`,
`windowModel`, `windowSync`, `splitPrefs`, Rust `windows.rs`, `lib.rs`,
capability и GUI под Xvfb + openbox.

Ключевые выводы:

- snapshot публиковался без ревизии, поэтому более старый вызов мог перезаписать
  новый;
- viewer мог применить старый `get_window_snapshot` после более нового события;
- потерянное событие не компенсировалось повторным запросом;
- Rust проверял dirty-флаг, который frontend успевал обновить не всегда;
- geometry окон не сохранялась;
- workspace не предлагался при запуске;
- workspace восстанавливал страницы без клампа и прерывался на первой ошибке окна.

## 2. Найденные дефекты и исправления

| # | Дефект | Причина | Исправление |
| --- | --- | --- | --- |
| D1 | Старый snapshot перезаписывает новый | не было монотонной ревизии | `WindowSnapshot.seq`; атомарный `accept_snapshot` в Rust; viewer `isNewerSnapshot` |
| D2 | Гонка начального `get_window_snapshot` и события | оба пути писали `snapshot` без проверки | единый `applySnapshot` с проверкой `seq` |
| D3 | Потеря события оставляла viewer со старым состоянием | не было повторного запроса | refresh по `focus`/`visibilitychange`, retry каждые 1.5 с до первого снимка |
| D4 | Быстрая правка + закрытие могли проскочить мимо диалога | Rust читал `dirty`, обновляемый асинхронно | Rust **всегда** откладывает закрытие main до ответа frontend; frontend решает по `dirtyRef` |
| D5 | Ошибка сохранения при закрытии | закрытие не ждало результата | `saveProject` возвращает `bool`; при ошибке окно остаётся, показывается toast, можно повторить |
| D6 | «Закрыть без сохранения» оставлял dirty для recovery | сессия не помечалась чистой | `markSessionClean()` перед закрытием |
| D7 | Нет предложения восстановить workspace | не сохранялся последний workspace | `zps-last-workspace`, `RestoreWorkspaceModal`, явное согласие |
| D8 | Предложение бралось из localStorage до загрузки backend | offer-объект фиксировался раньше | `workspacesLoaded`, offer хранится как id и вычисляется из актуального списка |
| D9 | Geometry окон не сохранялась | в `WindowInfo`/workspace не было x/y/maximized | поля добавлены, `list_view_windows` возвращает фактические значения |
| D10 | Окно могло открыться за экраном | позиция не проверялась | `position_is_visible`, логические пиксели, безопасное место по умолчанию |
| D11 | Удалённая страница ломала workspace | pageIndex не клампился | `clampPageIndex` при восстановлении |
| D12 | Ошибка одного окна отменяла весь restore | один общий try/catch | создание по одному, частичный успех + сообщение |
| D13 | Snapshot отправлялся без спутников и в произвольном порядке | не было проверки и `renderItems` | публикация только при окнах, `renderItemsRef`, добавлены `pages` |
| D14 | Активное окно не обновлялось при фокусе | не было события | `zps://viewer-focused`, фокус main |
| D15 | Лимиты окон/workspace не применялись в Rust | проверки были только в TS | `MAX_VIEW_WINDOWS`, `MAX_WORKSPACES` в Rust + тесты |
| D16 | Панель показывала старую geometry | использовалось состояние без обновления | `openWindowsPanel` сначала читает `list_view_windows` |
| D17 | Старые payload без geometry | новые поля обязательны для serde | `#[serde(default)]` + тест обратной совместимости |
| D18 | Черновик inline-текста не помечал документ изменённым | `createTextAt`/`updateTextDraft`/`toggleTextFormat` не вызывали dirty | `dirtyRef.current = true` + `setDirty(true)`; cancel пересчитывает dirty |

## 3. Межоконная синхронизация

Проверено и подтверждено:

- текст: создание, изменение позиции, удаление, Undo/Redo;
- фигуры: создание и появление в спутнике;
- слои: snapshot содержит `layers`, скрытые слои не попадают в рендер;
- OCR: `ocrRegions` в snapshot, viewer рисует рамки в оригинале;
- переводы/версии: `translations`, `versions` в snapshot; версии можно выбрать
  источником панели;
- порядок объектов: snapshot использует `renderItems` (сортировка по слоям);
- устаревшие события отбрасываются по `seq` в Rust и viewer.

## 4. Сохранение и закрытие

- main закрывается только после ответа frontend;
- dirty: диалог «Сохранить / Закрыть без сохранения / Отмена»;
- «Сохранить и закрыть» ждёт `saveProject`; при ошибке окно не закрывается,
  показывается сообщение, диалог остаётся;
- «Отмена» оставляет окно открытым;
- «Закрыть без сохранения» помечает сессию чистой и закрывает main + спутники;
- закрытие спутника не меняет dirty-state;
- закрытие main закрывает все спутники;
- чистый main закрывается без лишнего диалога.

## 5. Workspace

- сохранение/переименование/удаление/повторное сохранение;
- повторное сохранение под тем же именем обновляет активный workspace, а не
  создаёт дубль;
- восстановление состава окон, страниц, Split View и sync;
- `x/y/width/height/maximized` сохраняются и восстанавливаются;
- страницы клампятся к текущему документу;
- ошибки отдельных окон не отменяют остальные;
- лимиты 12 окон / 20 workspace;
- повреждённый JSON и старая схема безопасно нормализуются;
- отсутствующий документ: понятное сообщение, restore disabled;
- при запуске показывается предложение восстановить последний workspace;
- отказ не открывает окна автоматически.

## 6. Геометрия

- сохраняются логические x/y/width/height/maximized;
- проверка видимости минимум 96×96 px на любом мониторе;
- окно за пределами экрана открывается в безопасном месте;
- `list_view_windows` возвращает фактические размеры/позицию/максимизацию;
- панель и workspace используют фактические значения.

## 7. GUI-проверки (Xvfb + openbox)

Сценарий A — текст:

- создан текст «Привет»;
- открыт спутник «Перевод» — текст появился;
- Undo — текст исчез, Redo — вернулся;
- перемещение — текст сместился в спутнике;
- Delete — исчез, Undo — вернулся;
- создана фигура — появилась в спутнике.

Скриншоты: `stab-text-created.png`, `stab-text-satellite.png`,
`stab-text-undo.png`, `stab-text-redo.png`, `stab-text-moved.png`,
`stab-text-deleted.png`, `stab-text-restored.png`, `stab-shape-satellite.png`.

Сценарий B — Split View:

- открыт Split View (рядом), затем вертикальная компоновка;
- проверены панели, страницы, масштаб, sync-кнопки.
- Скриншоты: `stab-split-view.png`, `stab-split-vertical.png`.

Сценарий C — Workspace:

- окно «Перевод» перемещено в 320,180 и изменено на 900×700;
- workspace сохранён с geometry (`workspaces.json`);
- все спутники закрыты, workspace восстановлен — окно вернулось в 320,180,
  900×700;
- после перезапуска показано предложение восстановить workspace; восстановление
  открыло окно с той же geometry;
- workspace с отсутствующим документом: причина и disabled-кнопка;
- workspace с x/y = -5000: окно открылось в безопасном месте.
- Скриншоты: `stab-panel-geometry.png`, `stab-workspace-geometry.png`,
  `stab-auto-offer.png`, `stab-auto-restored.png`,
  `stab-missing-doc-offer.png`, `stab-offscreen-offer.png`,
  `stab-offscreen-corrected.png`.

Сценарий D — dirty close:

- диалог показан;
- «Отмена» оставила окно;
- «Закрыть без сохранения» закрыла main и спутники;
- сохранение в `/proc/...` дало ошибку, окно и диалог остались, toast показал
  причину.
- Скриншоты: `stab-close-prompt.png`, `stab-save-error.png`.

Сценарий E — повторное использование:

- два цикла: открыть 5 окон, закрыть часть, открыть ещё;
- приложение осталось живым, окна создавались и закрывались, интерфейс работал.

OCR GUI: попытка выделить область в headless дала 0 символов — **PARTIAL**;
автоматический тест snapshot с `ocrRegions` PASS. AI-перевод в GUI не
проверялся (нет ключа/модели) — **NOT TESTED**; snapshot-поля покрыты тестами.

## 8. Тесты

Добавлено/обновлено:

- `windowModel.test.ts`: geometry, snapshot ordering, page clamp, last
  workspace, restore offer;
- `WindowViewer.test.tsx`: stale events, focus refresh, OCR regions;
- `Modals.test.tsx`: ClosePromptModal и RestoreWorkspaceModal;
- Rust `windows.rs`: stale snapshots, position visibility, legacy payload,
  view-window limit.

Итог:

- frontend **390 PASS** (51 файл);
- Rust **236 PASS + 32 ignored**;
- Clippy 0; fmt PASS; `npm run build` PASS; `tsc` PASS.

## 9. Ограничения и риски

- Один документ на процесс; спутники read-only; Multi-Document не реализован.
- Для maximized-окна сохраняется maximized-размер; позиция до максимизации
  Tauri не отдаёт.
- Смешанный DPI на разных мониторах: проверка позиции консервативная (по
  масштабу primary monitor).
- OCR GUI PARTIAL; AI-перевод GUI NOT TESTED.
- Авто-предложение работает после первого сохранения/восстановления workspace
  (когда появился `zps-last-workspace`).
- Snapshot целиком содержит items/OCR/translations/versions; при очень большой
  главе payload заметный, но публикация debounce 150 мс и только при спутниках.
- Закрытие main всегда идёт через frontend; при зависшем webview окно не
  закроется — это защита данных, а не баг.

## 10. Будущий Multi-Document (не реализовано)

Потребуется:

1. `DocumentRegistry` в Rust: `HashMap<DocId, Mutex<Document>>` вместо одного
   `AppState.doc`; все команды получают `doc_id`.
2. `WindowInfo`/workspace получают `docId`; окна открываются для конкретного
   документа.
3. Snapshot включает `docId`; viewer подписывается на свой документ.
4. Frontend: per-document store (items/OCR/translation/history), а не один
   `EditorApp`; окно редактора выбирает документ.
5. История/undo и raster tiles — по `docId`.
6. Workspace хранит список документов и их окна; restore открывает несколько
   документов с согласием пользователя.
7. Миграция старых проектов/workspace без `docId`.

CRDT/OT потребуется только если понадобится редактирование одного документа в
двух окнах; текущая single-writer модель этого не требует.

## 11. Коммит

Стабилизация: `fix(multi-window): harden synchronization and workspace recovery`
(хеш — в `git log`). Push/теги/релиз не выполнялись.
