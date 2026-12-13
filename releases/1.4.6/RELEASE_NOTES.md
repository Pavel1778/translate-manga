# Зато Перевели Studio 1.4.6

Независимый аудит v1.4.5 и hardening чувствительных компонентов.

## Что нового

- **Undo/Redo:** coalescing больше не может перезаписать чужую запись
  истории; сохранение/открытие сбрасывают незавершённую транзакцию.
- **Сохранность:** clean.png заменяется только после успешного кодирования
  original.jpg; project.json читается с лимитом 64 МБ.
- **Экспорт:** scale из IPC ограничен 0.1–4.0 (защита от OOM); файлы
  по-прежнему не перезаписываются.
- **Offline MT:** лимиты glossary payload (1000 терминов / 200 символов).
- Сохранены исправления v1.4.5: реальная отмена перевода, keyring, защита
  экспорта, IPC-валидация, original_hash.

## Проверено

- Frontend 322 PASS; Rust 224 PASS + 31 ignored; Clippy 0; fmt PASS;
  npm audit 0; config 15/15.
- OCR CER benchmark, вертикальный OCR, offline MT (7 PASS), export 6 форматов,
  save/open 800×41240, GUI evidence v1.4.5.

## Установка

```bash
sudo dpkg -i zato-pereveli-studio_1.4.6_amd64.deb
# или
chmod +x zato-pereveli-studio_1.4.6_amd64.AppImage
./zato-pereveli-studio_1.4.6_amd64.AppImage
```

Контрольные суммы: `SHA256SUMS.txt`.

## Ограничения

См. `KNOWN_LIMITATIONS.md`.
