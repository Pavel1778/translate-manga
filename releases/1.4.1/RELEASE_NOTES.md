# Зато Перевели Studio 1.4.1

Linux-only интеграционный релиз: v1.4.0 + восстановленные изменения v1.3.3
Functional Completion + исправление dirty-флага. Формат `.zpproj` не менялся.

## Что нового

- **OCR-панель при выборе инструмента.** Клавиша `O` (или кнопка OCR) сразу
  открывает панель OCR; уже нарисованное выделение сохраняется.
- **Inline-редактор после вставки.** Вставка из OCR, переводчика или буфера
  открывает редактор поверх холста и не закрывает его сразу. `Ctrl+Enter` —
  готово, `Escape` — отмена без записи в истории.
- **Вертикальный китайский OCR** (`chi_sim_vert`, PSM 5) с фикстурой и
  реальным тестом; улучшен выбор прохода OCR.
- **Реальные тесты Gemini и OpenRouter** (ignored, нужны ключи). Gemini
  проверен; OpenRouter на тестовом аккаунте вернул 402 Insufficient credits.
- **Dirty-флаг:** Undo до сохранённого состояния снова показывает
  «Сохранено»; добавлен regression-тест.
- Сохранены все улучшения 1.4.0: вертикальный CJK, CJK-склейка, целевой язык
  AI-перевода, повторы 429/5xx, сохранение абзацев, очистка `▁`, Clippy 0.

## Проверено

- Frontend: 298 PASS; Rust Linux: 193 PASS + 15 ignored; Windows CI:
  192 PASS + 15 ignored; Clippy 0; `npm audit` 0.
- Реально: вертикальный японский и китайский OCR, offline pivot zh→ru,
  Gemini (`gemini-3.5-flash-lite`).
- GUI (Xvfb): ZIP-импорт, OCR, офлайн-перевод, вставка, inline-редактор,
  commit/Undo/Escape, dirty-флаг, Split View, фигуры, диалог экспорта.
- DEB установлен (`dpkg -i`) и запущен; AppImage запущен; ZIP открывается.

## Установка

```bash
sudo dpkg -i zato-pereveli-studio_1.4.1_amd64.deb
# или
chmod +x zato-pereveli-studio_1.4.1_amd64.AppImage
./zato-pereveli-studio_1.4.1_amd64.AppImage
```

## Контрольные суммы

```text
7aa81cb3c79b576809e50cbdb596e5e7eead126c3e0773153a1a43a483dfb295  zato-pereveli-studio_1.4.1_amd64.deb
b9322dd7a10270067bc0231793a02dd19c3d6bddb0ead9d8d08cede86bae7a29  zato-pereveli-studio_1.4.1_amd64.AppImage
```

## Ограничения

См. `KNOWN_LIMITATIONS.md`.
