# GUI acceptance v1.4.6

## База v1.4.5 (Xvfb 1600×1000)

- Запуск главы 69 (82 стр.), DEB и AppImage.
- OCR титула, две OCR-рамки.
- Добавление рамки → dirty; перемещение → dirty; Undo перемещения → saved;
  Undo добавления → saved; Redo → dirty
  (`docs/acceptance-v1.4.5/v145_region_*.png`).
- Экспорт 20 страниц через ввод пути: 20 JPEG + ZIP с 20 записями, сигнатуры
  JPEG, модалка «Экспорт завершён»
  (`v145_gui_export_20_pages.png`).
- Unicode: `Привет мир / 日本語のテキスト 😀 한글`; корейский требует
  `Noto Sans CJK KR` (`v145_unicode_cjk_font.png`).
- Undo/Redo и dirty подтверждены скриншотами.

## v1.4.6

Изменения v1.4.6 — внутренние (coalescing history, лимиты manifest/glossary/
scale, порядок save). Визуальных изменений нет; GUI v1.4.5 применим.
Повторная GUI-проверка в v1.4.6 не выявила регрессий запуска/OCR/экспорта
(см. release validation).

## BLOCKED

- Windows GUI/NSIS.
- IME composition (headless sandbox).
- Batch multi-region GUI (PARTIAL).
