# Curated manifest — the high-quality path

A manifest supplies human-checked boxes and text (and optionally human translations) so
translation does not depend on imperfect automatic OCR. This is how a chapter reaches
"correct" quality.

## Schema
JSON array; one object per bubble. `x/y/w/h` are GLOBAL strip coordinates in pixels
(page offsets from `chapter_map.json`; the driver splits boxes across page seams).

```json
[
  { "id": "ch12-01", "page": 11, "x": 425, "y": 5537, "w": 300, "h": 145,
    "text": "他们已经没什么大碍了。",
    "translation": "С ними уже всё в порядке.",
    "confidence": 100 }
]
```
- `page` is 1-based.
- Without `translation`, the pipeline translates `text` automatically (per provider).
- Keep `id` stable; it is the key in `translations.json` and edit files.

## How to build one fast
1. Run automatic mode once; open `ocr.json` (it lists detected `x,y,w,h,text,page`).
2. Fix wrong/partial texts, merge split bubbles, drop watermarks/SFX you won't translate.
3. Convert strip coords: `y_global = page_y(page) + y_local` (see `chapter_map.json`).
4. Cross-page bubbles: give the union box on the page that carries most of it; the engine
   splits it across the seam.
5. Run with `CH69_MANIFEST=manifest.json`. Use `CH69_MANIFEST_TEXT_ONLY=1` to test a
   provider on curated text, then `CH69_TRANSLATIONS_EDIT` to post-edit only what differs.

See `examples/manifest.example.json`.
