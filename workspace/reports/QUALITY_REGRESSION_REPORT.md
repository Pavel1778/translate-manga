# Quality regression report

## Tests (synthetic + real)
- `scripts/test_pipeline.py`: 9 pass (magic bytes, range parse, img regex, CJK regex, wrap, order, IoU, draw-safety).
- `scripts/test_cleaning.py`: 10 pass (bubble light/dark/textured, segmentation mask safe/refuse, restoration
  safe/reject-textured, watermark/dialogue classify, quality gate).
- Total: **19/19 pass** (`/usr/bin/python3`).

## Regression on ch69 (real page)
- Engine v1 (unpadded, strict): residual CJK **242** (restored 25 / rejected 141 / needs_review 57).
- Engine v2 (padded segmentation, relaxed texture): residual CJK **139** (restored 30 / rejected 73 / needs_review 120).
- No art damage observed: restoration rejects changes outside the glyph mask (quality gate), textured refused.

## Not done (honest)
CJK not zero; 70–75 not re-run with current engine; no visual page-by-page audit yet; mass processing blocked.
