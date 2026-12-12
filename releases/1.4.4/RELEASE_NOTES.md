# Зато Перевели Studio 1.4.4

Follow-up к опубликованному 1.4.3: вертикальный page OCR, фильтр CJK, длинный
offline-перевод и исправления UI. Теги 1.4.3 и старше не перезаписываются.

## Что нового

- **OCR:** вертикальные модели используются в page OCR; корректный
  вертикальный CJK больше не отбрасывается как шум; полное вертикальное чтение
  не проигрывает частичному.
- **Offline-перевод:** длинные абзацы режутся по предложениям и не обрезаются
  моделью; глоссарий и абзацы v1.4.3 сохранены.
- **Dirty flag:** commit без правок не делает документ грязным.
- **UI:** исправлена обрезка текста в select/input панели «Переводчик».

## Проверено

- Frontend 316 PASS; Rust 211 PASS + 29 ignored; Clippy 0; fmt PASS;
  npm audit 0; release config 15/15.
- Вертикальный OCR (JP/CN/page), реальные страницы 001/003/010.
- Offline MT: glossary, длинный диалог, абзацы, 584-символьный текст.
- GUI: OCR, Escape, commit/Undo, offline MT, Split View, фигура.

## Установка

```bash
sudo dpkg -i zato-pereveli-studio_1.4.4_amd64.deb
# или
chmod +x zato-pereveli-studio_1.4.4_amd64.AppImage
./zato-pereveli-studio_1.4.4_amd64.AppImage
```

Контрольные суммы: `SHA256SUMS.txt`.

## Ограничения

См. `KNOWN_LIMITATIONS.md`.
