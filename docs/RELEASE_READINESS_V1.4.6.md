# Готовность релиза v1.4.6

- Версия: 1.4.6.
- База: v1.4.5 (`519a685`) + coverage addendum (`3e0f8cb`).
- Новые исправления: coalescing history, порядок save, лимит manifest,
  clamp export scale, лимит glossary.
- Тесты: frontend 322; Rust 224 + 31 ignored; Clippy 0; fmt PASS;
  npm audit 0; config 15/15.
- Реальные проверки: OCR CER, offline MT 7 PASS, export 6 форматов,
  save/open 800×41240.
- Ограничения: Windows GUI/NSIS, IME, updater signing — BLOCKED;
  batch GUI — PARTIAL; dirty-after-open и outlined `抬头` — OPEN.

Статус: **READY FOR REVIEW** до сборки/публикации артефактов.

## Публикация

- `main` = `9438937c45a9597adcd959f8b1dfafb740cf111a`.
- Тег `v1.4.6` → `f4b53c0` → `9438937`.
- GitHub Release: https://github.com/Pavel1778/translate-manga/releases/tag/v1.4.6
- CI run `49043497202` — success (Linux, Windows, frontend, config).
- Скачанные ассеты проверены `sha256sum -c`.
- Статус: **RELEASED — WITH LIMITATIONS**.
