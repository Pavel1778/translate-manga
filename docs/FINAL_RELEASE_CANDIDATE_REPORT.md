# Final release candidate report — Stage 2

Date: 2026-12-13
Product: Manga Translation Studio / «Зато Перевели Studio»
Version: **1.4.9** (not bumped)

## 1. Git / HEAD

- Branch: `main`.
- Input HEAD: `4ef0a93` (`fix: verify AI/OCR/export acceptance and harden provider UX`).
- Working tree at input: cleaned, `main` ahead of `origin/main` by 8 commits.
- New local commits this stage: see `git log` (final commit adds the startup
  fix, tests, evidence screenshots and these docs). **Not pushed.**
- Push / PR / tag / GitHub Release: **not performed**. `v1.4.9` untouched.
- Safety: no `reset --hard`, no history rewrite, no data deletion, no secrets.

## 2. AI OCR chapter translation acceptance (real GUI, Gemini)

Provider `Google Gemini`, model `gemini-3.1-flash-lite`; API key in Linux
secret-service keyring (`gnome-keyring` under `dbus-run-session`). Key never
printed or committed.

Result: **PASS — full user workflow completed.**

| Step | Result |
| --- | --- |
| Open chapter (3×800×1200) | PASS |
| OCR tool selection → recognition `你好，世界` (91 %) | PASS (`01_ocr_region.png`) |
| Edit recognised source text in panel (5→6 chars) | PASS |
| «В регионы» → OCR region created, on-canvas frame | PASS (`02_region_added.png`) |
| Second region `欢迎来到漫画` → added (Регионов: 2) | PASS |
| Translate from OCR panel, real Gemini | PASS (`03_gemini_translation.png`, `07_two_translations.png`) |
| Translation linked to correct region, original kept | PASS |
| Insert result to page as text block | PASS (`04_insert_text.png`) |
| Undo / Redo | PASS |
| Save project | PASS |
| Reopen via File → Open project | PASS (`05_reopened_project.png`) |
| Reopen via launching with `.zpproj` path | PASS after AUDIT-08 fix (`06_startup_zpproj_fixed.png`) |
| Text, both translations, region linkage persisted | PASS |
| Keyring key survives restart | PASS |
| Provider error surfaced (bogus model → 404), prior translation kept | PASS (`08_provider_error_404.png`) |
| Retry after fixing model → translated | PASS (`09_error_recovery.png`) |
| Target language switch ru→en→ru | PASS (`10_language_switch_en.png`) |
| No duplicate translations (2 regions → 2 entries, distinct regionIds) | PASS |

Not separately exercised (AUDIT-09, PARTIAL): empty source text, network
timeout (distinct from 404), the translation cancel button, Manga Profile switch.
These are covered by unit tests for the plumbing (target language, profile,
`translation_messages`) but not by dedicated GUI steps.

Persistence evidence (`project.json`):

```
ocr_regions:  ["你好，世界!", "次迎来到漫画"]
translations: 你好，世界!  -> Привет, мир!                 (region A, gemini-3.1-flash-lite)
              次迎来到漫画 -> Добро пожаловать в мир манги   (region B, gemini-3.1-flash-lite)
```

## 3. Export Matrix

Every scenario driven through the GUI Export panel; outputs verified on disk
(`identify`, `zipfile.testzip`, PSD header parse, OCR content spot-check).

| Scenario | Expected | Actual | GUI | Result | Evidence |
| --- | --- | --- | --- | --- | --- |
| Chapter + JPEG+ZIP | jpg + zip | `001.jpg` 800×3600, `ch1.zip` valid (`001.jpg`) | yes | PASS | `11_export_zip.png` |
| Pages + CBZ | 3 pages | `001..003.jpg` 800×1200, `ch1.cbz` order/integrity OK | yes | PASS | — |
| Page + PNG | 1 png | `001.png` 800×1200 | yes | PASS | — |
| Chapter + JPEG-long | 1 file | `ch1.jpg` 800×3600 | yes | PASS | — |
| Range 2–3, JPEG parts, scale 50 %, q60 | 2 files 400×600 | `002.jpg`,`003.jpg` 400×600, correct content | yes | PASS | `12_export_range_scale.png` |
| Pages + PSD | per-page PSD | `001..003.psd` `8BPS` 800×1200 RGBA | yes | PASS | `13_export_psd.png` |
| Chapter + mobile | reduced size | `001.jpg` 720×3240 + zip | yes | PASS | — |
| Chapter + folder-only | no archive | `001.jpg`, no zip | yes | PASS | — |
| Non-empty directory | refuse, don't overwrite | toast, files untouched | yes | PASS | `14_export_nonempty_guard.png` |
| Disk-full (tmpfs 256 K) | error surfaced | "No space left on device (os error 28)" | yes | PASS* | `15_export_diskfull.png` |

\* Disk-full surfaces the error correctly, but a truncated `001.psd` (262 144 B)
is left behind → new **EXPORT-DF-01** (P3, OPEN; needs atomic write).
Export **cancel** is not implemented → **EXPORT-CANCEL-01** (P3, DEFERRED).
Page order, no gaps, no duplicates, and range page-number preservation
(`002/003`) were all confirmed.

## 4. Windows / NSIS

| Level | Result |
| --- | --- |
| Windows compilation | NOT RUN (no MSVC target, cargo-xwin, lld, wine) |
| Installer generation | NOT RUN (no makensis / Windows runner) |
| Installer smoke (silent install/uninstall) | NOT RUN (Linux host) |
| Real Windows GUI acceptance | **NOT TESTED — BLOCKED** |

Static verification only: `.github/workflows/windows-installer.yml` builds NSIS
on `windows-latest`, asserts the artifact size, runs silent install/uninstall and
a file-layout smoke test; `scripts/windows-smoke-test.ps1` checks PE machine,
WebView2, double launch and uninstall leftovers. `tauri.conf.json` bundle
targets include `nsis` (Russian, lzma, currentUser), version 1.4.9, identifier
`me.zato.perevereli.studio`. This is **not** claimed as a Windows GUI pass.

## 5. New defects

- **AUDIT-08 (P2, FIXED):** launching the app with a `.zpproj` path imported the
  project directory as an image folder (its `clean.png` + `original.jpg`) and
  showed 2 phantom pages with no text/translations. Fix: `resolveStartupAction`
  detects `.zpproj` and calls `openProjectAt`. Verified in GUI (now opens the
  3-page project with translations).
- **AUDIT-09 (P3, PARTIAL):** AI translation edge cases not separately GUI-tested
  (empty text, timeout, cancel button, Manga Profile switch).
- **EXPORT-DF-01 (P3, OPEN):** ENOSPC leaves a truncated export file; error is
  surfaced. Needs atomic write (tmp + rename).
- **EXPORT-CANCEL-01 (P3, DEFERRED):** no cancel button for export.

## 6. Fixes with regression tests

- **AUDIT-08:** `src/lib/startupPath.ts` (`resolveStartupAction`) wired into the
  boot path in `src/App.tsx`; `src/lib/startupPath.test.ts` (3 cases). GUI
  re-verified with a freshly built release binary.

No other code behaviour was changed. No UX changes without cause.

## 7. Test results (final cycle)

| Check | Result |
| --- | --- |
| `npx tsc --noEmit` | PASS |
| `npx vitest run` | **400 / 400** (54 files) PASS |
| `npm run build` | PASS |
| `cargo test --locked` | **236 passed, 32 ignored, 0 failed** |
| `cargo clippy --all-targets --locked` | 0 warnings |
| `cargo fmt --check` | PASS |
| Real Gemini translation (ignored) | **PASS** (`ZPS_GEMINI_MODEL=gemini-3.1-flash-lite`) |
| Vertical/outlined/multilingual/inverted OCR (ignored, fixtures) | **PASS** (after installing `tesseract-ocr-*-vert`) |

## 8. Registry statistics

`docs/MASTER_ISSUE_REGISTRY.md` (all 182 prior items preserved; 5 added):

| Status | Before | After |
| --- | ---: | ---: |
| VERIFIED | 43 | **47** |
| FIXED | 82 | **83** |
| OPEN | 3 | **4** |
| PARTIAL | 23 | **21** |
| NOT TESTED | 5 | **5** |
| DEFERRED | 23 | **24** |
| WONTFIX | 3 | **3** |
| **Total** | **182** | **187** |

Status upgrades: 1.4.0-10, 1.4.0-12, MW-L07 → VERIFIED; 1.3.2-05 re-verified;
new MD-PLAN-01 VERIFIED, AUDIT-08 FIXED.

## 9. Limitations

- Windows/macOS GUI, NSIS runtime, IME on Windows/macOS — NOT TESTED.
- Decorative/outlined CJK OCR still model-limited (OCR read `欢` as `次` on a
  synthetic page); external OCR engine not integrated.
- Pivot translation quality on long text — PARTIAL; mixed-DPI and formal
  RSS/heap profiling — PARTIAL/DEFERRED.
- Export cancel — not implemented; disk-full leaves a truncated file.
- Updater signing — DEFERRED.
- Multi-Document — not implemented; plan ready.

## 10. Multi-Document architecture plan

`docs/MULTI_DOCUMENT_ARCHITECTURE_PLAN.md` — current single-writer state,
change points (AppState/WindowRegistry/WindowInfo/snapshot/history/OCR/AI/
frontend stores/session), proposed `DocumentRegistry` with `docId`,
per-document snapshot/undo/caches/cancel, data-flow, migration (strangler),
backward compatibility, phases P0–P5, complexity, risks and required tests.
No implementation was performed; the stable single-writer path is untouched.

## 11. Remaining blockers

- Windows/macOS GUI acceptance (environment).
- Multi-Document implementation (deferred, needs the plan executed).
- Model-limited decorative/outlined CJK OCR.
- Updater signing.

## 12. Verdict

**READY WITH OPEN ISSUES.**

Key user scenarios — real Gemini AI chapter translation through the OCR panel
(with persistence, error handling and language switching) and the full GUI
export matrix — were verified on real files. A genuine defect (opening a saved
project by path) was fixed and verified. The remaining items are platform
(Windows/macOS not available here), model-limited OCR, and deferred
architecture (Multi-Document), all recorded and non-blocking for the current
scope. This is **not** declared a fully verified cross-platform release: the
Windows GUI/NSIS acceptance remains outstanding.
