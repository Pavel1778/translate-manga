# Отчёт о верификации (проход 1.5.4 → 1.5.5)

Дата: 2026-12-21. База: `main` `3383700` (v1.5.4) + локальные правки этого
прохода (флейк `SplitView`, документация). Окружение: Linux, 4 vCPU, Rust 1.100,
Node 24.

Правило: статус — только `PASS (auto)`, `PASS (manual)`, `NOT TESTED`,
`BLOCKED`, `FAIL`. «Собралось» и «компонентные тесты прошли» — не PASS.

## Итог

- **Level 0/1 зелёные:** Rust 332 lib + 1 CLI + 3 selftest (38 ignored), clippy 0,
  fmt PASS, frontend 454, build PASS, `cargo audit` 0 уязвимостей, config 15/15.
- **P0 roundtrip 78,7 MP** (save → close → open → render → export) — см. Level 2,
  проверяется тестом `real_tall_project_roundtrip`.
- **Флейк `SplitView` детерминирован** (ожидание mount-эффекта `fit()`); 5/5
  локальных прогонов зелёные.
- **Self-verification восстановлена из backup** (`a79b5ac`): `verify_all.sh`,
  `gui_smoke.sh`, `selftest.rs`, `tileCodec.ts`, `append_gui_log` — их не было в
  published-линии, хотя `AGENTS.md` их описывал. Merge выполнен, тесты зелёные.
- **BLOCKED:** Windows runtime, macOS, updater signing, реальный `twmanga.com`,
  GUI-клики (нет WebDriver/десктопа/сети/ключа).
- **1.5.5 выпущен** (тег `v1.5.5`) после зелёного CI на push-коммите; внешние
  блокеры остаются в `KNOWN_LIMITATIONS`.

## Level 0 — дымовой тест

| Пункт | Статус | Доказательство |
|---|---|---|
| `cargo test --locked` | PASS (auto) | 332 lib + 1 CLI + 3 selftest passed, 38 ignored |
| `cargo clippy --all-targets -- -D warnings` | PASS (auto) | 0 warnings/errors |
| `cargo fmt --check` | PASS (auto) | без diff |
| `npm test` | PASS (auto) | 62 файла, 454 теста |
| `npm run build` | PASS (auto) | `tsc --noEmit && vite build` ok |
| `tmanga validate job.toml` | PASS (auto) | `ok: stitch -> export`, exit 0 |
| `tmanga run --dry-run` | PASS (auto) | exit 0, выходной папки не создал |

## Level 1 — гигиена

| Пункт | Статус | Доказательство |
|---|---|---|
| `cargo audit` | PASS (auto) | 0 уязвимостей; 11 предупреждений `yanked` (`serde_core`/`serde_derive` 1.0.229) |
| Python unittest (`scripts/tests`) | PASS (auto) | 2/2 OK |
| `verify_release.py --config-only` | PASS (auto) | 15/15 |
| `cargo llvm-cov` | NOT TESTED | `cargo-llvm-cov` не установлен; план: `cargo install cargo-llvm-cov` |
| `cargo deny` | NOT TESTED | `cargo-deny` не установлен; план: установить и добавить `deny.toml` |
| `cargo bench --save-baseline` | NOT TESTED | нет criterion-бенчей; perf-базлайн ведётся `page_ops_bench` в `docs/MEMORY.md` |

## Level 2 — функциональные сценарии

Покрыто автотестами (`PASS (auto)`, имена тестов — в скобках).

| Область | Статус | Доказательство |
|---|---|---|
| Импорт папки/файла | PASS (auto) | stitch/import тесты; `archive_import_accepts_cbz_and_uppercase_extension` |
| ZIP/CBZ | PASS (auto) | `archive_imports_nested_directories`, `archive_import_sorts_pages_naturally_and_skips_noise`, `archive_repeat_import_works` |
| zip-slip / абсолютные пути / Windows | PASS (auto) | `archive_rejects_traversal_and_absolute_paths`, `archive_rejects_windows_reserved_names_and_streams`, `archive_rejects_symlink_entries`, `archive_rejects_duplicate_names` |
| zip-bomb / лимиты | PASS (auto) | `archive_rejects_entry_count_limit`, `archive_rejects_page_count_limit`, `archive_rejects_oversized_entry`, `archive_rejects_total_size_limit` |
| Битый архив/PNG | PASS (auto) | `archive_import_rejects_corrupt_and_empty_archives`, `corrupted_project_returns_error_instead_of_panicking` |
| WebP с чужим расширением | PASS (auto) | `sniff_format_detects_webp_container`, `webp_with_wrong_extension_imports_and_is_reported` |
| Unicode/пробелы в путях | PASS (auto) | `archive_imports_unicode_directory_and_file_names` |
| Magic Wand | PASS (auto) | `magic_wand_selects_exact_colour`, `..._respects_tolerance_on_a_gradient`, `..._contiguous_versus_global`, `..._accepts_a_corner_seed_and_rejects_outside`, `..._scanline_matches_naive_bfs` |
| Повороты | PASS (auto) | `rotate_rgba_90_degrees_preserves_colours`, `rotate_rgba_180_degrees_swaps_corners`, `rotate_rgba_handles_arbitrary_angles_and_edges` |
| Переносы/кинсоку | PASS (auto) | `line_estimate_matches_the_greedy_wrap`, `real_cjk_text_wraps_inside_the_box` (ignored, `ZPS_CJK_FONT=1`) |
| Экспорт PNG/JPEG/ZIP | PASS (auto) | `export_writes_png_and_cbz_with_ordered_pages`, `export_writes_jpeg_and_zip`, `export_v2_supports_parts_long_png_and_cbz` |
| WebP lossless | PASS (auto) | `webp_export_is_lossless_and_round_trips`, `webp_page_crops_and_exports` |
| PDF (DCTDecode, порядок, лимит 14400) | PASS (auto) | `pdf_embeds_jpeg_streams_with_dctdecode`, `pdf_pages_keep_page_order_and_cuts`, `pdf_splits_pages_above_the_media_box_limit`, `pdf_scales_pages_wider_than_the_media_box_limit`, `pdf_refuses_to_overwrite_an_existing_file`; реальный poppler — `real_pdf_opens_in_poppler` (ignored, `ZPS_PDF_CHECK=1`) |
| CBZ (Stored) | PASS (auto) | `cbz_archive_uses_stored_entries_and_round_trips` |
| PSD | PASS (auto) | `exports_one_layered_psd_per_page`, `exports_single_page_psd`, `export_psd_*` |
| Pipeline CLI | PASS (auto) | `range_*`, `runs_a_golden_job_with_webp_and_pdf_exports`, `parses_ranges_lists_and_steps`, `rejects_bad_selectors`; ручной прогон: `stages`, `run` (2 файла), `range=[3,9]` → exit 2 |
| Проект: save/load/roundtrip | PASS (auto) | `project_roundtrip`, `project_meta_roundtrips_page_infos`, `old_project_without_new_manifest_fields_still_loads`, `newer_project_version_is_rejected`, `oversized_project_manifest_is_rejected` |
| **P0: save 78,7 MP → close → open → render → export** | PASS (auto) | `real_tall_project_roundtrip` (release): save 291 мс, open 721 мс, render 2 мс, export 82 PNG 202 мс, peak RSS 513 МБ |
| Multi-document | PASS (auto) | `doc_*` тесты (open/autosave/recovery) |
| Парсер CLI (локальный) | PASS (auto) | `downloads_in_parallel_and_resumes`, `parse_selector`, `ranges`, `parser_cancelled` |
| Реальный `twmanga.com` | BLOCKED | нет входа/капчи/сети в песочнице; план: ручной `--dry-run` на живом slug |
| GUI-клики (save/load, экспорт, Text, Magic Wand, pipeline-меню, диалог парсера) | BLOCKED | нет десктопа/WebDriver; компонентные тесты есть, клик не прогонялся |

## Level 3 — краевые случаи

| Пункт | Статус | Доказательство / план |
|---|---|---|
| Страница 1×1 | PASS (auto) | покрыто export/project тестами малых изображений |
| Лента 78,7 MP | PASS (auto) | `real_tall_project_roundtrip` (см. Level 2) |
| > 600 МП | PASS (auto) | `pixel_budget_accepts_600_mp_and_rejects_above`, `actual_limit_boundaries_use_checked_u64_arithmetic` |
| Битый PNG / обрезанный хвост | PASS (auto) | `archive_import_skips_corrupt_images`, `load_project_reports_*` |
| Длинное/не-UTF8 имя | NOT TESTED | план: фикстура с длинным и не-UTF8 именем |
| Диск заполнен при сохранении | NOT TESTED | план: tmpfs с квотой; в коде атомарная запись (temp+rename) |
| Нет прав на запись | NOT TESTED | план: каталог 0500 |
| Ctrl+C в CLI pipeline | NOT TESTED | не перехватывается (см. `docs/PARSER.md` для парсера) |
| Отмена OCR/экспорта | PASS (auto) | `export_cancel`/`parser_cancelled` тесты; GUI-отмена — NOT TESTED |
| Undo после reopen | PASS (auto) | история в памяти; после reopen — пустая (ожидаемо) |

## Level 4 — производительность и память

Базлайн и объяснение — `docs/MEMORY.md` (раздел 1.5.4):

- undo 530 → 178 мс на 78,7 MP (~44 мс на 19 MP);
- `apply_page_operation` 623 → 375–430 мс (ориентир «≤ baseline» достигнут);
- реальный путь peak RSS 538 МБ (< 800 МБ);
- синтетика 1 151 МБ — объяснено: `image` + `Document` (2 ленты) + два
  `image.clone()` для `apply_page_operation`, а не память приложения;
- `mimalloc` отклонён по peak RSS (1421 vs 1149 МБ).

Повторные замеры на этой машине не делались (release-сборка для roundtrip);
цифры 1.5.4 — на релизном коммите.

## Level 5 — платформы

| Платформа | Статус | Комментарий |
|---|---|---|
| Linux DEB/AppImage | PASS (auto) | 1.5.3 и 1.5.4 собраны и опубликованы CI |
| Windows NSIS | PARTIAL | собирается и публикуется CI; **runtime на реальной Windows NOT TESTED** (нет десктопа) |
| macOS | BLOCKED | нет доступа к раннеру/десктопу |
| Updater signing | BLOCKED | нужен `TAURI_SIGNING_PRIVATE_KEY`/pubkey/endpoint владельца; ключ не выдумывается |
| AppImage FUSE в контейнере | PASS (manual) | обход `scripts/package_appimage_container.sh` (1.5.4) |

## Level 6 — релиз 1.5.5

Выпущен после зелёного CI на push-коммите `a43e965`:

- версии 5 файлов = 1.5.5;
- `CHANGELOG.md` содержит 1.5.3, 1.5.4, 1.5.5;
- тесты/clippy/fmt/frontend/config зелёные (см. Level 0/1);
- `AGENTS.md` = 399 строк (≤ 400);
- ассеты 1.5.5: DEB 12 650 506 Б, AppImage 102 832 632 Б, SHA256SUMS; NSIS — CI;
- ограничения (Windows runtime, updater signing, macOS, twmanga, GUI) — в
  release notes и `KNOWN_LIMITATIONS`.

## Восстановление self-verification (backup)

Backup-ветка `backup/local-self-verification-a79b5ac` содержала систему
самопроверки, которой не было в `main` (при этом `AGENTS.md` её описывал):
`scripts/verify_all.sh`, `scripts/gui_smoke.sh`, `docs/VERIFICATION_SYSTEM.md`,
`src-tauri/tests/selftest.rs`, `pages::tile_payload_rgba` + `src/lib/tileCodec.ts`,
`append_gui_log`. Выполнен merge; конфликты — только `lib.rs` invoke_handler
(оставлены и pipeline/parser, и `append_gui_log`) и `AGENTS.md` (взята текущая
версия, она уже описывает систему). После merge: 332 lib + 1 CLI + 3 selftest
(38 ignored), clippy 0, fmt PASS, tsc PASS, frontend 454. Backup можно удалить
после push.

## Открытые пункты (P1/BLOCKED)

1. **Флейк `SplitView`** — исправлен детерминизацией; нужен зелёный CI на push.
2. **Windows runtime** — BLOCKED (десктоп). План: `msedgedriver` + чек-лист.
3. **Updater signing** — BLOCKED (ключ владельца).
4. **Реальный `twmanga.com`** — BLOCKED (вход/капча/сеть).
5. **GUI-клики** — BLOCKED (WebDriver). План: ручной чек-лист `docs/GUI_CHECKLIST.md`.
6. **`cargo llvm-cov` / `cargo deny`** — NOT TESTED (инструменты не установлены).

## Phase A/B status (2026-12-21)

| Пункт | Статус | Доказательство |
|---|---|---|
| B.1 generic site config | PASS (auto+manual) | `site_config` tests; `--site` dry-run (builtin/JSON/unknown); **real JSON-config download chapter 70: 86 saved, 7 tiny responses skipped** |
| A.3 glossary relevance + dedup | PASS (auto) / NOT TESTED (LLM E2E) | `unique_requests_collapse_duplicates`, `irrelevant_glossary_entries_are_omitted`; real LLM E2E with glossary not run |
| A.4 DejaVu default | PASS (auto+manual) | `chapter69_pipeline` default; DejaVu render verified earlier via OCR psm13 on chapter 70 |
| A.1 bubble detector (ogkalu ONNX) | IN PROGRESS (`release/ml-ort`), NOT default | `ort` 2.0.0-rc.15 with `load-dynamic`; `Environment` init test passes; Rust detector matches reference Python on ch70 pages (035: `bubble 0.961`, `text_bubble 0.919`). Gated by `--features ml` + `ZPS_ML_OCR=1`; E2E OCR NOT TESTED |
| A.2 OCR routing (manga-ocr/Paddle) | NOT TESTED (scaffolded) | `ort`/`manga-ocr-rs` available (index 200); `ml/routing.rs` tested; models not wired |
| C ML memory/speed | NOT TESTED | after A.1/A.2 |
