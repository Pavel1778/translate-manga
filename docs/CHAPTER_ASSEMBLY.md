# Chapter assembly

`src-tauri/src/chapter.rs`.

## Purpose

A chapter is one logical space for context, but OCR and rendering stay local.
`ChapterMap` keeps the mapping between the chapter strip and each original page.

## Data

- `PageNode`: `page_id`, `original_index`, `width`, `height`, `strip_y`, `kind`,
  `kind_confidence`, `reading_order`, `adjacent_prev/next`.
- `ChapterMap`: pages, `strip_width`, `strip_height`, `reading_direction`.
- `PageKind`: `Cover`, `Credits`, `Comic`, `Illustration`, `Unknown`.
- `PageStats` from image pixels: mean/std luma, dark/light ratios.

## API

- `build_chapter_map(pages, stats, direction)` — pages in reading order.
- `chapter_to_page(y)` → `(page_id, local_y)`; `page_to_chapter(page, local_y)`.
- `split_rect_across_pages(x,y,w,h)` → per-page local rectangles, used to draw a
  cross-page reply on each original page.

## Page kinds

Heuristic: first dark page → Cover; early mostly-light page with some ink →
Credits; busy low-light page → Illustration; otherwise Comic. Low confidence is
kept as Comic; kinds are advisory for crop/credits rules, never a reason to drop
content.

## Verified

Unit tests: coordinate round-trip, cross-page rect split, credits heuristic,
page stats. Chapter 70: 85 pages, kinds 57 Comic / 25 Illustration / 3 Credits.

## Open

Real cover/credits/panel classification needs a vision model; current heuristics
are image-only. No destructive use of page kinds yet.
