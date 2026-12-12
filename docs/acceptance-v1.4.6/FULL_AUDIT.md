# v1.4.6 — полный аудит и матрица функций

База: опубликованный v1.4.5 (`519a685`) + verification addendum (`3e0f8cb`).
Ветка `feature/v1.4.6-full-audit`.

## Матрица функций

| Feature | Code | Unit | Integration | GUI evidence | Статус |
| --- | --- | --- | --- | --- | --- |
| ZIP/CBZ import, limits, traversal | готово | archive tests | archive tests | v1.4.5 launch/import | VERIFIED |
| OCR single region | готово | ocr tests | real region tests | v1.4.5/1.4.6 | VERIFIED |
| OCR vertical CJK | готово | mapping tests | real JP/CN | v1.4.4/1.4.6 | VERIFIED |
| OCR page passes / noise | готово | unit | real pages 001/003 | v1.4.4 | VERIFIED |
| OCR decorative/outline glyphs | Tesseract limit | — | outlined ignored test | — | OPEN |
| Multi-region OCR move/resize/delete | готово | — | — | v1.4.5 addendum | VERIFIED |
| Batch OCR/cancel GUI | готово | — | — | — | PARTIAL |
| OCR region history | готово | coalesce tests | — | v1.4.5 addendum | VERIFIED |
| Offline MT zh→ru | готово | unit | real 159,9 с suite | v1.4.5 | VERIFIED |
| Offline MT glossary | готово | unit | real names | — | VERIFIED |
| Offline MT cancel | готово | counter test | real 8,47 с | — | VERIFIED |
| MT keys in keyring | готово | — | tsc/tests | — | FIXED_TESTED_PARTIALLY |
| AI providers HTTP errors | готово | 402/redaction | — | — | VERIFIED |
| Text editor / inline edit | готово | unicode metrics | — | v1.4.4/1.4.5 | VERIFIED |
| Shapes / tool persistence | готово | — | — | v1.4.4 | VERIFIED |
| Undo/Redo | готово | history tests | — | v1.4.5 addendum | VERIFIED |
| Dirty flag | готово | dirty tests | — | v1.4.5 | VERIFIED |
| Dirty after open | — | — | — | единичное наблюдение | OPEN |
| Save/open 800×41240 | готово | roundtrip tests | real 24,8/12,4 с | v1.4.5 | VERIFIED |
| Export 6 formats | готово | overwrite test | real 159,7 с | v1.4.5 GUI | VERIFIED |
| Export no overwrite | готово | test | — | — | VERIFIED |
| Split View | готово | — | — | v1.4.4 | VERIFIED |
| Windows GUI/NSIS | CI build | Windows CI | — | — | BLOCKED |
| IME composition | — | unicode tests | — | — | BLOCKED |
| Updater signing | — | — | — | — | BLOCKED |

## Новые дефекты v1.4.6

- `1.4.6-01` — coalescing могла влить правку в чужую запись истории.
- `1.4.6-02` — clean.png заменялся до кодирования original.jpg.
- `1.4.6-03` — неограниченное чтение project.json.
- `1.4.6-04` — IPC scale экспорта мог вызвать OOM.
- `1.4.6-05` — неограниченный glossary payload offline MT.

## Что не проверено

Windows GUI/NSIS, IME, updater signing, batch multi-region GUI,
dirty-after-open. Причины — в `KNOWN_ISSUES_AND_FIXES.md`.
