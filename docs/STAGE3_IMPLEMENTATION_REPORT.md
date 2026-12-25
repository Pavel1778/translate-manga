# Stage 3 implementation report

Date: 2026-12-13
Base HEAD (input): `de832b2` · Version: **1.4.9** (not bumped) · Branch `main`.
Push / PR / tag / release: **not performed**. `v1.4.9` unchanged.

## 1. What was implemented (real functionality, not plans)

### A. Multi-Document
- Rust `DocumentRegistry` (`src-tauri/src/documents.rs`) with active-slot swap;
  commands `doc_open_project/chapter/archive`, `doc_new_document`, `doc_list`,
  `doc_activate`, `doc_close`.
- Frontend document tabs (`DocumentTabs`, `lib/docTabs.ts`) with per-`docId`
  state snapshots, switching, dirty indicators, close protection.
- All open paths and the startup path register a tab; a second document no
  longer replaces the first.

### B. Export reliability
- Atomic file writes (temp + rename) for JPEG/PNG/ZIP/CBZ (`exporter.rs`) and
  PSD (`psd.rs` TempGuard) — a failed export leaves no truncated file.
- Cooperative export cancellation (`exporter::request_cancel`, command
  `export_cancel`, panel button) that removes partially written output.

### C. AI / OCR workflow
- Confirmed the Manga Profile → settings → `ai_translate_batch` →
  `ai::translation_messages` chain is real (profile instructions/glossary/
  context/target reach the prompt), with tests.

## 2. Verification (GUI, Xvfb + real binary)

| Scenario | Result |
| --- | --- |
| Open ch1, add text "DOC ONE" (dirty) | PASS |
| Open ch2 as a second document | PASS — two tabs, ch2 independent (2 pages, clean, no text) |
| Switch to ch1 | PASS — "DOC ONE", 3 pages, dirty restored |
| Ctrl+Z / Ctrl+Shift+Z in ch1 | PASS — isolated; dirty cleared on undo-to-saved, restored on redo |
| Switch to ch2 | PASS — unaffected (no contamination) |
| Close ch2 (clean) | PASS — ch1 remains active with its state |
| Export 24-page PSD | PASS — 24 valid `8BPS` files, no `.part` leftovers |
| Disk-full (tmpfs 256K) | PASS — ENOSPC surfaced, **no files left** |
| Cancel 24-page PSD export | PASS — "Экспорт отменён", 0 files, UI unblocked |

Screenshots: `docs/acceptance-stage3/`.

## 3. Tests

- Frontend: `npx tsc --noEmit` PASS; `npx vitest run` **408 / 56 files** PASS;
  `npm run build` PASS.
- Rust: `cargo test --locked` **244 passed, 32 ignored, 0 failed**;
  `cargo clippy --all-targets --locked` **0 warnings**; `cargo fmt --check` PASS.
- New tests: `documents::tests` (5), exporter atomic/cancel tests (3),
  `docTabs.test.ts` (5), `DocumentTabs.test.tsx` (3).

## 4. Registry

`docs/MASTER_ISSUE_REGISTRY.md`: **193** items. VERIFIED **50**, FIXED **85**,
OPEN **3**, PARTIAL **22**, NOT TESTED **5**, DEFERRED **25**, WONTFIX **3**.
All 187 prior items preserved. New: MD-01..MD-03 (VERIFIED), MD-L01 (PARTIAL),
MD-L02/MD-L03 (DEFERRED); EXPORT-DF-01 and EXPORT-CANCEL-01 → FIXED.

## 5. Architecture constraints honoured

- The single-writer editor and read-only satellites are **not** broken: the
  active document still lives in `AppState.doc` and every existing command is
  untouched.
- No document ever shares another's raster, history, vector state, OCR,
  translations or dirty flag.
- Existing `.zpproj` still opens (Stage 2 path); the format was not changed.

## 6. Remaining limitations

- Multi-Document satellites are bound to the active document only (MD-L01);
  per-document autosave/recovery and workspace restore are deferred
  (MD-L02/MD-L03).
- Windows/macOS GUI and NSIS runtime are NOT TESTED (no environment) —
  see `docs/PLATFORM_COMPATIBILITY_REPORT.md`.
- Manga-profile GUI selection was not re-driven end-to-end this stage
  (AUDIT-09 PARTIAL); prompt assembly is unit-tested.
- Decorative/outlined CJK OCR remains model-limited; pivot quality PARTIAL.

## 7. Verdict

**READY WITH OPEN ISSUES.** Multi-Document, export atomicity/cancellation and
profile→request wiring are implemented and verified on real files. Remaining
items are platform (Windows/macOS), the deferred per-document autosave/workspace
and satellite scoping, and model-limited OCR — all recorded in the registry.
