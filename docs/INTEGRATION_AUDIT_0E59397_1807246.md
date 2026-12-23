# Integration audit: local `0e59397` vs remote `1807246`

Date: 2026-12-22. Scope: two parallel lines of translation-quality work on
chapter 70. This document records the comparison, the decisions, and what was
kept from each line. No push to GitHub was performed.

## Summary

- **Base: `1807246`** (remote). It has the stronger rendering, cleaning, OCR and
  a curated manifest for the exact pages the automatic OCR cannot read.
- **Ported from `0e59397`** (local): `src-tauri/src/manga.rs` (text
  classification, reading order, cross-page linking, QA flags), its unit tests,
  the documentation set and the `manga-translation` skill, a per-chapter
  glossary, and classification + QA reporting in the pipeline.
- **Not ported:** the local `clean_text_region` path (remote
  `erase_text_region` is more conservative and already verified on pages
  20/36/43), the local boundary-strip OCR (remote already unions the stitched
  strip across page cuts, with re-OCR), and the Comic Relief font (Balsamiq Sans
  selected; see below).

## File-by-file comparison

| File | Remote `1807246` | Local `0e59397` | Decision |
|---|---|---|---|
| `src-tauri/src/render.rs` | Bundled **Balsamiq Sans**, `get_for_text` picks a face covering *all* glyphs (family → Balsamiq → DejaVu), real-metric `fit_font_size`, glyph test | Bundled Comic Relief, per-glyph fallback, word-safe fit | **Keep remote.** Both fonts have full Cyrillic; Balsamiq looks more comic and the whole-string coverage check is stronger. Comic Relief verified on control pages as an alternative |
| `src-tauri/src/cleaner.rs` | `erase_text_region`: stroke-only mask, local background fill, rejects dark/noisy regions for manual review | `clean_text_region`: dark-neutral mask, flat repaint, small diffusion | **Keep remote.** More conservative; avoids the white-rectangle/ghost regressions |
| `src-tauri/src/ocr.rs` | Token cleanup, block split on large line gaps, `drop_low_confidence_noise`, `recognize_raw`, stronger page passes | Added CJK-rich low-confidence keep + watermark strip | **Keep remote.** Remote already keeps short replies; its OCR rework is broader |
| `examples/chapter69_pipeline.rs` | Bubble-first: image validation (`analyze_box`/`refine_region`), parallel OCR, cross-page **union** OCR, re-OCR of weak bubbles, curated manifest, retries | Classification, boundary OCR, neighbour context, QA counters | **Remote base + port** classification and QA reporting; glossary file; remote cross-page union replaces local boundary pass |
| `src-tauri/src/manga.rs` | absent | classification/order/linking/QA (8 tests) | **Port to integration** |
| `src-tauri/src/tests.rs` | Font/cleaner/OCR tests added | unchanged | **Keep remote** |
| `src-tauri/assets/fonts/` | Balsamiq Sans + OFL | Comic Relief + OFL | **Balsamiq Sans**; Comic Relief remains in git history (`main`) |
| `proba/report/manifest.json` | 23 curated bubbles, including pages 11/12/15/19/21/22/28/29/34/35/37/44/45/45/52/54/57/58/62/67/73/74/80 with human translations | no manifest | **Keep remote.** It fixes exactly the manual-OCR ceiling cases |
| `proba/report/ocr_auto.json` | automatic OCR before curation | absent | **Keep remote** |
| `docs/OCR.md`, `PROBA` report | Balsamiq root cause, manifest workflow, 85-page check | Comic Relief + pipeline docs | Merge: keep remote OCR/report facts, add local registry/guidelines/architecture/acceptance |
| `.agents/skills/` | absent | manga-translation skill | **Port** |

## Logic conflicts found and resolved

1. **Classification must not drop curated bubbles.** Manifest entries are
   human-checked dialogue; the classifier runs after the manifest and keeps any
   bubble with `status == "manifest"` regardless of its heuristic kind.
2. **QA must not rewrite curated translations.** `manga::qa_flags` is reported
   only; the remote retry (`translation_is_bad` + `translate_with_retry`) still
   runs for automatic bubbles, but manifest text/translation is never rewritten.
3. **Two cross-page mechanisms.** The local boundary-strip pass and the remote
   union OCR solve the same problem. Keeping both would double-translate the
   cut bubble; the remote union is kept and the local pass is not integrated.
4. **Two cleaning paths.** Only one may run; remote `erase_text_region` is kept.
5. **Two fonts.** Only one bundled face; Balsamiq Sans kept, Comic Relief not
   embedded to avoid an unused 80 KB asset and a second render path.
6. **Glossary.** Remote had a built-in list; the integration also reads
   `proba/report/glossary.json` and merges it without overriding built-ins.

## What each line contributed

- Remote: Balsamiq Sans + coverage validation, bubble image validation, parallel
  OCR, cross-page union, re-OCR, manifest workflow, conservative cleaning,
  font/cleaner/OCR tests, 85-page check.
- Local: explicit text kinds and confidence, reading order, cross-page reply
  model, QA flags (`untranslated_cjk`, `truncated`, `fragment`, `too_short`,
  `ocr_noise`, `idiom_miss`), 8 unit tests, research, issue registry, quality
  guidelines, architecture, acceptance criteria, skill, glossary file.

## Verification

- `cargo test --lib --locked` on the integrated branch: **357 passed, 0 failed,
  38 ignored** (349 from remote + 8 `manga::`).
- Chapter 70 re-run with `CH69_MANIFEST=proba/report/manifest.json`, Balsamiq
  Sans, remote rendering/cleaning, and the ported classification/QA:
  **23/23 bubbles translated**, `classification: Speech 23`, QA flags empty
  (`needsReview` empty), **23/23 cleaned**, 85 PNG + 85-page PDF + long PNG
  800×41041.
- Control pages reviewed on the integrated output: 11, 12, 19, 22, 45, 46, 57,
  74; the remote line's report additionally records a full 85-page check with
  26 changed pages and 59 byte-identical pages.
- Artifacts: `proba/final/Глава_70/001..085.png`, `Глава_70.pdf`,
  `Глава_70_длинный.png`; diagnostics in `proba/report/`.
- Not all 85 pages were pixel-reviewed again in this audit; the remote line's
  85-page check is the source for that claim, and this audit re-checked the
  control pages and the automated counters.

## Not done / next

- Merge this integration branch into `main` only after the user approves.
- ML OCR (PaddleOCR v5 zh/ko, then manga-ocr ja) remains the path to remove the
  manifest dependency for new chapters.
- Panel-aware reading order is still deferred.
