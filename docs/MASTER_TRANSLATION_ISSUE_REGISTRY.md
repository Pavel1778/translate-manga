# Master translation issue registry

Translation-specific registry for Manga Translation Studio. App-wide issues stay
in `docs/MASTER_ISSUE_REGISTRY.md`; this file owns OCR, text understanding,
translation, cleaning and typesetting for the scanlation pipeline.

Status: `OPEN`, `INVESTIGATING`, `FIXED`, `VERIFIED`, `PARTIAL`, `DEFERRED`,
`WONTFIX`. `VERIFIED` requires a real run or a passing test, not a code change.

Last updated: 2026-12-22, `main` = `d09aca1` + local translation-quality work.

## P0 — visible defects

| ID | Title | Category | Status | Evidence | Cause | Fix / next |
|---|---|---|---|---|---|---|
| TR-001 | Cyrillic rendered as boxes | Typesetting | VERIFIED | Chapter 70 pages 12/23/35/43–46/54/74; 65/65 item chars covered by Balsamiq Sans+DejaVu | `Comic Neue` has no U+0410–U+044F; `.notdef` boxes | Bundled Balsamiq Sans + glyph-level DejaVu fallback; default pipeline font changed. Verified by coverage check and page renders |
| TR-002 | PNG and PDF diverge | Export | VERIFIED | PDF built from the same rendered page PNGs | Separate render paths suspected | Both from one renderer; PDF page count 85, long PNG 800×41041 |
| TR-003 | Credits/logo banner translated | Text classification | FIXED | `docs/OCR.md`, pipeline markers | No credit markers / position rules | Watermark/logo markers + classification; not translated |
| TR-004 | Watermark sharing a line drops the dialogue | OCR | FIXED | Page 36/57: `AcloudMerge.com` on the text line | Whole region dropped by `.com` marker | Strip watermark runs from the line, keep CJK text |
| TR-005 | OCR noise translated (`和` → «И») | OCR | FIXED | Page 20 control render | Single CJK glyph accepted as dialogue | Drop single-glyph / pipe-slash / short gibberish regions |
| TR-006 | Text placed over hair/clothes | Typesetting | PARTIAL | Page 74 before line-box tightening | Tesseract block box spans artwork | Tighten box to `recognize_region` line boxes; manual box for page 12 |
| TR-007 | Cleaning smears artwork | Inpainting | FIXED | Pages 12/20/36/44–46 before/after | Blur-difference mask + telea over full rect | `clean_text_region`: near-neutral dark mask, flat-bubble repaint, small diffusion |
| TR-008 | Grey ghost of original text | Inpainting | FIXED | Page 23/35 before/after | Mask missed antialias | Dilated glyph mask repaint (dilate 4) |
| TR-009 | White rectangle over illustration | Inpainting | FIXED | Page 74 control | Filling the whole loose box | Fill only dilated glyph mask pixels |
| TR-010 | Tiny reply `嗯。` untranslated | OCR | FIXED (manual) | Page 29 | Tesseract reads `\ 国` | Explicit manual fix for page 29 (`嗯。`) + QA flag path |
| TR-011 | Multi-part bubble loses a line | OCR / Reading order | PARTIAL | Page 19 top `你要是不说` | Tesseract segments only the lower part | Documented; needs PaddleOCR or per-bubble OCR |
| TR-012 | Cross-page bubble split | Cross-page | PARTIAL | Pages 45–46 `只是……可能要委屈一下你。` | Per-page OCR cuts the bubble | Boundary-strip OCR + linking; captures `可能要委屈一下你`, misses `只是……` |
| TR-013 | Cross-page bubble (page 22) | Cross-page | PARTIAL | Page 22 bottom bubble | Page OCR misses bottom bubble | Boundary OCR captures it; render is clipped at the page cut |
| TR-014 | Page 57 dialogue near watermark | OCR | PARTIAL | Page 57 | Tesseract + watermark | Needs ML OCR / per-bubble pass |
| TR-015 | Page 12 top bubble cut by page edge | Cross-page | DEFERRED | Page 12 top | Bubble belongs to previous page | Documented as continuation; not invented |
| TR-016 | Truncated / fragment translations | Translation quality | PARTIAL | QA flags in `report.json` | LLM truncation or fragmented source | QA flags + one retry; fragments that are genuine source cuts remain |
| TR-017 | Untranslated CJK / names | Translation quality | FIXED (known names) | `untranslated_cjk = 0` in final report | LLM left names/CJK | Glossary + name transliteration + QA retry |
| TR-018 | Idiom `嫁给我` calque | Translation quality | FIXED | Page 74/69 earlier | Literal translation | Post-process `Выйди за меня замуж` |
| TR-019 | JSON payload rendered as text | Translation pipeline | FIXED | Page 12 single-item run | Provider batch envelope not unwrapped | `unwrap_translation_payload` |
| TR-020 | Word broken mid-word | Typesetting | FIXED | Pages 12/35/74 | Character-count fitting | Word-safe wrapping (Latin words, CJK per char) |

## P1 — architecture and quality

| ID | Title | Category | Status | Notes |
|---|---|---|---|---|
| TR-021 | No text-purpose classification | Text classification | PARTIAL | `manga::classify` heuristics (SPEECH/THOUGHT/NARRATION/SIGN/SFX/WATERMARK/LOGO/DECORATION/UNKNOWN) with confidence; image-free. A detector/panel model should override |
| TR-022 | Reading order not modelled | Reading order | PARTIAL | `manga::sort_reading_order` LTR for zh/ko, RTL for ja; panels not detected |
| TR-023 | Missing short/low-confidence bubbles | Speech bubble detection | OPEN | Tesseract misses; A.1 detector exists on `release/ml-ort`, not in `main` |
| TR-024 | No ML OCR for stylised CJK | OCR | OPEN | PaddleOCR v5 ONNX recommended first (`docs/MANGA_OCR_RESEARCH.md`) |
| TR-025 | No panel detection | Reading order | DEFERRED | No verified local model/licence yet |
| TR-026 | Translation lacks dialogue context | Chinese-Russian translation | PARTIAL | Neighbour replies in the batch context; whole-chapter context not sent |
| TR-027 | Glossary not persisted per chapter | Glossary | PARTIAL | Built-in names + optional `glossary.json` in the output folder |
| TR-028 | No separate QA/editing stage | Translation Quality | PARTIAL | QA flags + one retry; no dedicated editorial pass |
| TR-029 | Text overflow not pixel-tested | Typesetting | PARTIAL | `fit_font_size` 11–64; no automated overflow assertion |
| TR-030 | SFX policy undefined | Text classification | FIXED (policy) | SFX/decoration are not translated and not cleaned; documented |
| TR-031 | Overlapping/duplicate regions | OCR | PARTIAL | Overlap dedup in `filter_regions`; boundary dedup by box/text |
| TR-032 | Vertical CJK segmentation | OCR | PARTIAL | Tesseract vertical models + merge; still splits some columns |
| TR-033 | Dark/coloured bubble cleaning | Inpainting | PARTIAL | Flat white bubbles good; dark bubbles need mask/telea tuning |
| TR-034 | Acceptance not fully visual | Verification | OPEN | All 85 pages not pixel-reviewed; automated CJK check is noisy |

## Historical issues preserved

- Cyrillic boxes (TR-001), Comic Neue font choice (TR-001/002).
- Missed bubbles and vertical CJK (TR-011, TR-023, TR-032).
- Fragment merging and cross-page replies (TR-012, TR-013, TR-015).
- Context loss and machine-sounding translation (TR-016, TR-018, TR-026).
- False text regions (TR-003, TR-005).
- Watermark interference (TR-004, TR-014).
- Background restoration damage (TR-007, TR-008, TR-009).
- Word breaks and mispositioning (TR-006, TR-020, TR-029).
- Incomplete translations (TR-016, TR-017).

## How to update

- Add a row with a new `TR-###`; never delete history without a note.
- `VERIFIED` only with a page render, a real run log, or a passing test name.
- Link the evidence file (`proba/report/...`, `docs/...`) and the commit.


## Universal engine pass (2026-12-22, `integration/universal-engine`)

| ID | Title | Category | Status | Evidence |
|---|---|---|---|---|
| TR-035 | Chapter assembly / coordinate map | Chapter Assembly | VERIFIED (unit) | `chapter.rs`; 4 tests; `chapter_map.json` 85 pages; coordinate round-trip |
| TR-036 | Smart crop proposals | Smart Crop | PARTIAL | `smart_crop.rs`; 6 tests; chapter 70: 12 proposals / 73 rejected; **not applied** to the strip |
| TR-037 | Polygon-aware text fit | Typesetting | VERIFIED (curated) / PARTIAL (auto) | `textfit.rs`; 6 tests; chapter 70 curated 23/23 fits, 0 missing glyphs; renderer still box-based |
| TR-038 | Visual QA page diff/damage | Visual QA | VERIFIED (curated) | `visualqa.rs`; 5 tests; 85 pages, 0 damage flags, max 0.0015 |
| TR-039 | Page 62 bubble outline erosion | Inpainting | OPEN | Known from visual review; visual QA changed-pixel metric does not catch it (change inside allowed box) |
| TR-040 | QA blind to corrupt OCR source | Translation Quality | OPEN | Automatic chapter-70 run: 0 QA flags but 4 real bubbles missed (29/52/58/62) |
| TR-041 | Panel detection / panel reading order | Reading Order | OPEN | No verified local model; page kinds heuristic only |
| TR-042 | Automatic OCR completeness | OCR | OPEN | Auto ch70: 27 found vs 23 curated, 4 misses, 6 noise |
| TR-043 | Independent-chapter validation | Testing | PARTIAL | Chapter 69 auto run is a second regression set but was used in earlier baselines; not a blind test |

Notes:

- TR-011/TR-012/TR-013/TR-015 (multi-part and cross-page bubbles on 19/22/45–46/12)
  are fixed **in the curated manifest** for chapter 70 and remain **PARTIAL** for
  the automatic path.
- TR-034 (full visual review) is still OPEN: this pass reviewed control pages and
  contact sheets, not every page at full resolution.
- No existing row was deleted; this section records the new evidence and keeps the
  automatic vs curated distinction.
