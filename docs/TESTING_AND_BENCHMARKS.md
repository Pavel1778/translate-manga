# Testing and benchmarks

## Unit tests

`cargo test --lib --locked` on `integration/universal-engine`:

- 357 existing tests (remote base + `manga.rs`) + 21 new engine tests
  (`chapter::4`, `smart_crop::6`, `textfit::6`, `visualqa::5`) = **378 passed**,
  0 failed, **38 ignored**.
- The 38 ignored are external-resource tests: 13 OCR fixtures/chapter, 8 offline
  MT models, 1 PDF/poppler, 1 PSD sample, 15 real chapter/AI/soak/benchmarks.

## Engine tests

- ChapterMap: coordinate round-trip, cross-page split, credits heuristic, stats.
- Smart crop: white/black border, protected bubble, full-bleed, blank,
  original mode.
- Text fit: rectangle, ellipse, narrow, long word, CJK, inscribed rect.
- Visual QA: identical/different pages, damage inside/outside allowed boxes,
  bundled font Cyrillic coverage, polygon containment.

## Chapter runs

| Run | Result |
|---|---|
| Chapter 70, manifest | 23/23 translated; text fit 23/23; 0 missing glyphs; visual QA 0 damage |
| Chapter 70, automatic | 27 bubbles, 27/27; 4 manifest misses (29/52/58/62), 6 noise (8/10/17/46/51/75) |
| Chapter 69, automatic | see `docs/ACCEPTANCE_UNIVERSAL_ENGINE.md` (second regression set) |

## Benchmarks (existing)

`page_ops_bench`, `magic_wand_bench`, `pipeline_bench`; numbers in
`docs/RUST_PERFORMANCE_REVIEW.md`. New stages add:

- chapter map: one `page_stats` pass per page;
- text fit: magic wand + polygon fit per bubble (CPU);
- visual QA: one full-page diff per page.

No new mandatory dependency; all CPU.

## Honest limits

- 378 green tests do not prove universal quality.
- The automatic path still needs ML OCR.
- Chapter 69 is a second chapter but was used in earlier baselines, so it is not
  a fully independent blind test.
