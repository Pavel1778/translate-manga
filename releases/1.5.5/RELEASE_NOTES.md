# Зато Перевели Studio 1.5.5

Дата: 2026-12-21. Платформа: Linux (DEB, AppImage).
**Windows NSIS опубликован (собран CI `windows-latest`), но runtime на реальной
Windows НЕ проверялся** — при проблемах создайте issue. macOS не проверялся.

Релиз «проверка + доводка»: восстановлена self-verification, исправлен флейк
`SplitView`, зафиксированы замеры и ограничения. Функциональных изменений
редактора нет.

## Восстановлено

- **Self-verification из backup:** `scripts/verify_all.sh`, `scripts/gui_smoke.sh`,
  `src-tauri/tests/selftest.rs`, `pages::tile_payload_rgba` + `src/lib/tileCodec.ts`,
  `append_gui_log` существовали только в `backup/local-self-verification-a79b5ac`,
  хотя `AGENTS.md` их описывал. Теперь они в `main`.

## Исправлено

- **Флейк `SplitView` pan-sync в CI:** тест ждёт mount-эффект `fit()` перед
  взаимодействием; 5/5 локальных прогонов зелёные.

## Проверка

- P0 roundtrip 78,7 MP (save → close → open → render → export): save 291 мс,
  open 721 мс, render 2 мс, export 82 PNG 202 мс, **peak RSS 513 МБ**.
- Rust 332 lib + 1 CLI + 3 selftest (38 ignored), clippy 0, fmt PASS; frontend 454;
  `cargo audit` 0 уязвимостей; `verify_release --config-only` 15/15.
- Отчёт — `docs/VERIFICATION_REPORT.md`.

## Артефакты

- `zato-pereveli-studio_1.5.5_amd64.deb`
- `zato-pereveli-studio_1.5.5_amd64.AppImage` (ассетом; в git не кладётся из-за
  лимита 100 МБ)
- `SHA256SUMS.txt`

## Известные ограничения

См. `KNOWN_LIMITATIONS.md`. BLOCKED: updater signing (ключ владельца), Windows
runtime, macOS, реальный `twmanga.com`, GUI-клики (нет WebDriver).
