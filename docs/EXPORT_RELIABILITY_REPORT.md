# Export reliability report

Date: 2026-12-13 · Stage 3 · version 1.4.9

## 1. Transactional / atomic export

Each exported file is now written atomically: the encoder writes to a sibling
temp file (`<name>.part-<pid>`) and only renames it onto the final path after a
complete, successful encode. On any error the temp file is removed and the
existing final file is never touched.

- `exporter.rs`: `encode_image` (JPEG/PNG/mobile/parts), `make_archive`
  (ZIP/CBZ) and the legacy `export_chapter` path all use `temp_sibling` +
  `finalize_temp`. The "never overwrite an existing file" guarantee is kept via
  an explicit existence check.
- `psd.rs`: `write_psd` writes through `TempGuard`, which removes the temp file
  on drop unless `commit()` renamed it.

Result: no partially-written file that looks like a successful export.

## 2. Cancellation

- `exporter::request_cancel()` / `reset_cancel()` set a process-wide flag
  (only one export runs at a time).
- Export loops (`export_chapter`, `export_chapter_v2`, `export_pages`,
  `export_psd_pages`, `export_mobile`) call `guard_cancel(&files)` at the top of
  each iteration; when cancelled it removes the files already written in this
  run and returns `Err("Экспорт отменён")`.
- New command `export_cancel`; `export_chapter`/`export_chapter_v2` reset the
  flag at start.
- GUI: the Export panel shows "Отменить экспорт" while busy; the handler shows
  "Экспорт отменён" and clears the busy state.

A single-page / JPEG-long export is one encode; cancellation is checked between
pages, so it is a no-op for a very short single-file export (documented).

## 3. GUI verification (real files)

| Scenario | Result |
| --- | --- |
| Disk-full (tmpfs 256K) + 24-page PSD | ENOSPC surfaced ("No space left on device"); **no files left** in the folder (previously a truncated `001.psd`) |
| Cancel of a 24-page PSD export | Toast "Экспорт отменён"; **0 files**; busy cleared, export button re-enabled |
| Normal 24-page PSD export | 24 valid `8BPS` files, no `.part-*` leftovers |
| Non-empty directory | Still refused with a clear message |

## 4. Regression tests

- `encode_image_is_atomic_and_leaves_no_temp_files` — valid JPEG magic, no temp
  files left.
- `encode_image_refuses_to_overwrite_existing_file` — original content
  unchanged on refusal.
- `cancel_guard_removes_partial_output_only_when_cancelled` — keeps files when
  not cancelled, removes them and errors when cancelled.
- Existing PSD tests still pass (atomic rename is transparent).

## 5. Quality settings

Format, scale, quality, range, page-wise and PSD options are the same code paths
verified in Stage 2, now with atomic writes. No behavioural change to output
dimensions/quality.

## 6. Limits

- Multi-file export is atomic **per file**; a failure/cancel removes the files
  written so far but does not roll back files from a previous successful run in
  the same folder (the folder must be empty to start, so this is moot in
  practice).
- Whole-operation staging into a temp directory and a single final move is
  possible but was not implemented; current behaviour already prevents truncated
  or misleading outputs.
