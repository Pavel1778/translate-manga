# Зато Перевели Studio 1.6.4

Дата: 2026-12-30. Исправления редактора + Linux-установщики.

## Исправлено

- **Trim страницы** (`transform_page`): блоки, фигуры и OCR-регионы вне
  контентного bbox теперь удаляются, а пересекающие границу — обрезаются.
  Раньше они уезжали в отрицательные координаты и оставались на странице.
- **Разрезание страницы** (`split_page`, горизонтальное и вертикальное):
  блок, пересекающий линию разреза, обрезается по половине, в которой находится
  его центр. Раньше он мог налезать на соседнюю половину/страницу.
- Regression-тесты: `contentShift.test.ts` (trim clipping, split clipping).

## Проверка

- Frontend: **492 теста / 64 файла**, `tsc --noEmit`, `vite build` — PASS.
- Rust: `cargo fmt --check`, `cargo check --locked`, `cargo test --locked`
  (**446 unit + 1 CLI + 3 self-test, 38 ignored**), `cargo clippy --all-targets
  -- -D warnings` — PASS.
- Real-тесты: OCR fixtures (parallel == sequential), CJK-wrap, autofit,
  PDF/poppler, parser browser — PASS.
- GUI (Xvfb): v1.6.4 debug и release; AppImage и deb запускаются, импорт
  3 страниц, обрезка/undo — PASS.

## Установщики

- `zato-pereveli-studio_1.6.4_amd64.deb` — 13.70 MiB.
- `zato-pereveli-studio_1.6.4_amd64.AppImage` — 86 MiB.
- `SHA256SUMS` приложен к релизу.
- AppImage собран через `scripts/package_appimage_container.sh` (в песочнице нет
  `/dev/fuse`), запуск проверен с `APPIMAGE_EXTRACT_AND_RUN=1`.
- deb установлен через `dpkg -i` и запущен под Xvfb.

## Похожие проекты

Сверено с `docs/SIMILAR_PROJECTS_AND_GAPS.md` и
`docs/KOHARU_0_125_0_REVIEW.md`. Из практик Koharu/BallonsTranslator взят
принцип «не оставлять контент за границей операции» (trim/split clipping).
Остальной backlog (manga-OCR, ML-inpaint, rotate view, ruby, PDF-импорт)
остаётся опциональным.

## Ограничения

- Windows/macOS-установщики в этой среде не собирались.
- AppImage FUSE-запуск не проверялся (нет `/dev/fuse`), проверен extraction mode.
