# Test results (2026-12-22)

All commands were run in `/workspace/project/translate-manga` on branch
`feat/manga-studio-production-engine`.

## Rust

| Command | Exit | Result | Duration |
| --- | --- | --- | --- |
| `cargo fmt --check` | 0 | PASS | - |
| `cargo check --locked --all-targets` | 0 | PASS (lib, bins, examples, tests) | - |
| `cargo test --locked --lib` | 0 | **394 passed, 0 failed, 38 ignored** | 52.53 s |

Baseline before the rework was 380 passed / 38 ignored. The 14 new tests:

| Test | What it proves |
| --- | --- |
| `qa::tests::rolled_back_cleaning_never_scores_one` | rollback lowers the cleaning score |
| `qa::tests::untranslated_regions_are_not_reported_as_overflow` | skipped != overflow |
| `qa::tests::nothing_translated_means_zero_lettering_score` | no translation cannot score 1.0 |
| `page_analysis::tests::transform_round_trips_a_cropped_box` | crop mapping |
| `page_analysis::tests::transform_clips_boxes_outside_the_crop` | clipping |
| `page_analysis::tests::transform_rejects_degenerate_input` | zero/NaN guards |
| `page_analysis::tests::transform_handles_resized_pages` | resize scale |
| `page_analysis::tests::rect_intersection_is_empty_for_disjoint_boxes` | geometry |
| `page_analysis::tests::pages_that_differ_in_small_text_are_not_duplicates` | no false duplicate |
| `pipeline::tests::manual_detect_applies_right_to_left_reading_order` | RTL order wired |
| `pipeline::tests::translate_stage_refuses_to_fake_a_provider` | no silent fallback |
| `pipeline::tests::qa_stage_reports_rollback_and_skips_honestly` | QA stage + JSON |
| `pipeline::tests::typeset_cleans_the_original_strokes_before_lettering` | pixels erased before drawing |
| `pipeline::tests::qa_step_requires_ocr_in_the_dag` | DAG validation |

## Frontend

| Command | Exit | Result | Duration |
| --- | --- | --- | --- |
| `npx tsc --noEmit` | 0 | PASS | - |
| `npm test` | 0 | **62 files, 464 passed, 0 failed** | 19.36 s |

The previously flaky `WindowViewer > mirrors zoom between panes while sync is on`
did not fail: 1 full run + 6 isolated runs under four busy CPU cores all passed.
The cause is still not proven, so it stays open (see KNOWN_LIMITATIONS).

## End-to-end pipeline (real CLI, real Tesseract)

Fixture: `/tmp/e2e-ch`, 3 synthetic 800x1200 pages; page 3 is a byte copy of
page 2. Job: `stitch(crop=original) -> detect(auto, eng) -> ocr(eng, parallel,
reuse_duplicates) -> translate(ollama mock, review) -> typeset(clean, auto_fit)
-> qa -> export(png|pdf)`.

| Run | Result |
| --- | --- |
| `tmanga run job.toml` (provider `none`) | 3 pages, 3 detected blocks, 3 OCR texts, 1 empty, 1 exact duplicate reused, 3 exported |
| `tmanga run job_ollama.toml` (local mock Ollama on 127.0.0.1:11888) | `translate: 3 из 3 реплик`, `typeset: очищено 3 из 3`, `qa: переведено 3, пропущено 0`, 3 PNG |
| `tmanga run job_pdf.toml` | `out_pdf/e2e.pdf`: 3 pages, 3 `/DCTDecode` images, 141 276 bytes |

Notes:

- The mock provider returns `MOCK: <request text>`; it verifies the HTTP path,
  prompt construction, JSON parsing and assignment — not translation quality.
- Page 1's bubble produced an empty OCR result and is now reported as
  `1 пустых (OCR не прочитал)` instead of being silently merged with page 2.
- `qa.json` for the mock run: `translated 3, skipped 0, rendered 3`,
  `cleaning {attempted 3, succeeded 3, rolled_back 0}`, scores all 1.0.
- Debug build: 8.7 s for 3 pages (2.4 s OCR, 2.5 s typeset). Not a performance
  measurement of a release build.


## OCR ground truth (measured, not estimated)

`cargo run --locked --example ocr_ground_truth` renders 8 bubbles with the
product renderer, so the exact text and box are known, then runs the real OCR
path. Artifacts: `proba/metrics/ocr_ground_truth.json` and the page PNG.

| Path | Regions | Precision | Recall | CER |
| --- | --- | --- | --- | --- |
| Page-level (`recognize_page_multi`, chapter OCR) | 8 GT / 5 predicted | 0.600 | 0.375 | 0.757 |
| Block-level (`recognize_region`, pipeline with boxes) | 8/8 | - | 1.000 | **0.010** |

Block-level reads 7 of 8 lines perfectly and one line as `T WILL WAIT HERE`
(CER 0.08). The bottleneck is page segmentation, not character recognition.

Consequence: `OcrStage` now falls back to `vision::detect_bubbles` + per-block
OCR when the page pass returns fewer than two regions. `detect_blocks.json` is
written next to the job so the boxes are auditable.


## Real chapter 70 (85 pages, Tesseract 5.5, `chi_sim`)

Job: `stitch(crop=smart) -> detect(auto, chi_sim) -> ocr(chi_sim, parallel,
reuse_duplicates) -> translate(none) -> typeset -> qa -> export(png)`.
Source: `proba/original/Глава_70` (85 webp). Output: `/tmp/ch70`, 162 s debug.

| Metric | Before fragment filter | After fragment filter |
| --- | --- | --- |
| Detected bubbles | 315 on 76/85 pages | 315 |
| OCR regions kept | 297 | **78** |
| Kept with >= 2 CJK | 74 of 297 (24.9%) | 74 of 78 (94.9%) |
| Dropped as <2-CJK fragments | 0 | 219 |
| Empty OCR | 18 | 18 |
| Mean confidence | 33.5 | 38.2 |
| Pages with a kept region | 75 | 52 |

Smart crop: 13 pages cropped, 0 blank, 0 duplicates; 6 crops refused with the
reason ("one side would remove 49% ... allowed 30%").

The filter (`is_cjk_fragment`, covered by
`pipeline::tests::single_glyph_cjk_regions_are_dropped_as_fragments`) removes
single-glyph OCR noise.

**What this number is and is not.** 94.9% is the share of *kept* regions that
contain at least two CJK glyphs. It is **not** a precision figure: the manifest
is not an exhaustive annotation of the chapter, so neither precision nor recall
against the real dialogue is known. Likewise, "315 detected bubbles" is a count
of detections, not of correctly found bubbles. Detection quality on chapter 70
is **NOT MEASURED**; the 23 hand-verified bubbles in
`proba/report/manifest.json` are the only ground truth available, and comparing
against them requires a crop=original run (not executed here).

## Real chapter translation — NOT DONE

`translate` with `provider = "gemini"`, `model = "gemini-3.5-flash-lite"`:

- the model name is valid (confirmed via the models endpoint);
- every call returns `429 You exceeded your current quota ... free_tier_requests`.

The Gemini free-tier daily quota for this key is exhausted, and OpenRouter has
no credits in this environment. A local LLM (Ollama) is not installed. The
chapter was therefore processed through OCR/QA/export only; **no translation of
chapter 70 was produced and none is claimed**.

## Not run

- `cargo test --locked` (all targets): only `--lib` was executed; the ignored
  real-chapter tests need `ZPS_*` fixtures that are not in the repository.
- GUI click-through of the pipeline dialog: the pipeline itself was executed
  through the same `runner::run_job` the command calls, but not via a click.
- Chapter 69/70 re-run: the source pages are not in the repository, so no new
  chapter artifacts were produced.
