# CJK-Zero Engine report

Modules (scripts/cleaning, scripts/rendering):
- `bubble_detector.py` — classify region background: light/dark/colored/textured (ring median+std+spread).
- `text_segmentation.py` — pixel glyph mask via connected components; drops components touching the (padded)
  box border or huge blobs (protects bubble outline/art); padded extraction so tight glyphs survive.
- `restoration.py` — Telea/NS inpaint restricted to the glyph mask; rejects textured; **quality gate:
  changes outside the (dilated) mask must be ~0** else reject.
- `quality_gate.py` — safe|restored|needs_review|rejected.
- `special_text.py` — watermark (包子漫畫/變月文化/site) vs sfx/sign vs dialogue; policy: erase watermark,
  translate dialogue/sign/sfx (or review).
- `rendering/text_layout.py` — Cyrillic fit, wrap, min readable size (9px, else needs_review), vertical support.

## Measured on ch69 (multi-pass OCR + engine, `--force`)
- Text regions reconciled: **223** (multi-pass: original + inverted + 2× upscale, IoU dedupe).
- Decisions: **restored 30** (23 RU drawn + 7 watermark erased), **rejected 73**, **needs_review 120**.
  - rejected reasons: `textured background` 73 (safe refusal — art/watermark on texture).
  - needs_review reasons: `no_translation` 65 (Gemini returned empty → kept original, NOT blanked),
    `no inner strokes` 35, `only border/art` 11, `tiny box` 4, `no strokes` 3, `no fit` 2.
- **Residual CJK (tuned segmentation): 242 → 139** chars on rendered pages (−43%).
- Safety: restoration gate rejected any change outside the mask; **no page damaged** (no rectangular fill).

## Honest status
CJK-Zero is NOT reached. Remaining 139 = textured/watermark regions (safe-refused) + empty-translation
regions + mask-shortfall. Next levers: (1) retry empty translations; (2) better textured/dark segmentation;
(3) watermark policy (erase where flat, else keep+review). Pilot 69–75 must be brought to zero/low before mass.
