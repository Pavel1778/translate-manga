# Cross-page context

## Model

- `chapter.rs` maps the strip back to pages.
- `manga.rs` defines a logical reply (`LogicalReply`: ids, union box, page span)
  and `link_cross_page` for regions split by a cut.
- The remote pipeline already re-reads a cut bubble from the **stitched strip**
  (`ocr_union`) and merges the two OCR boxes into one bubble with a page span.
  This is the primary mechanism; the local boundary-strip pass is not duplicated.

## Behaviour

- A bubble that touches the bottom of page N and the top of page N+1 is unioned
  and OCR'd once from the continuous strip.
- The result keeps one text and one translation; rendering uses the union box and
  page-wise export clips it at each page, so the reply is not translated as two
  fragments.
- `ChapterMap::split_rect_across_pages` can project a logical box onto each page.

## Verified

- Unit test: a two-page reply is linked into one logical reply; a finished
  sentence is not linked.
- Chapter 70 curated manifest includes cross-page replies on pages 22 and 45–46.
- Automatic run: 2 cross-page merges.

## Open

- Speaker/character linking across pages.
- Choosing between union OCR and separate text when a bubble only *appears* to
  continue (the current rule uses geometry + unfinished punctuation).
- Panel-aware continuation.
