# Fallback A/B — chapter 70 (2026-12-23)

Same commit, same 85 source pages, same OCR settings; the **only** difference is
`[steps.ocr] fallback`. No `detect` stage: this is the page-pass path where the
fallback is supposed to help.

```
A: stitch(crop=original) -> ocr(chi_sim, parallel, fallback=false)
B: stitch(crop=original) -> ocr(chi_sim, parallel, fallback=true )
```

Both exited 0. Logs and artifacts: `/tmp/ab/{off,on}` in the run environment;
summary committed to `proba/validation/fallback_ab/`.

## Runs

| Run | Time | Text blocks | Empty | Fragments | Non-relevant |
| --- | --- | --- | --- | --- | --- |
| A (fallback off) | **101 s** | 54 | 0 | 61 | 7 |
| B (fallback on) | **299 s** | 106 | 0 | 199 | 7 |

## Coverage of the annotated text boxes

All 23 manifest boxes (6 of them do not fit the source page — see below):

| Run | recall@0.3 | recall@0.5 | recall@0.75 | CER |
| --- | --- | --- | --- | --- |
| A | 0.391 | 0.391 | 0.217 | 0.236 |
| B | **0.652** | **0.478** | **0.304** | 0.261 |

Only the 17 mappable boxes:

| Run | @0.3 | @0.5 | @0.75 |
| --- | --- | --- | --- |
| A | 8/17 (0.471) | 8/17 (0.471) | 5/17 (0.294) |
| B | 11/17 (0.647) | 10/17 (0.588) | 5/17 (0.294) |

## Verdict

The fallback **does recover missed dialogue**: +3 annotated bubbles at IoU 0.3
and +2 at 0.5 on the 17 mappable boxes. It is not just adding boxes.

Costs and limits:

- 3× runtime (101 s → 299 s) and 2× blocks (54 → 106);
- fragments triple (61 → 199), so precision almost certainly drops — but
  **precision is NOT MEASURED** (no exhaustive annotation);
- no gain at IoU 0.75: the boxes are still not tight enough for lettering;
- CER moves from 0.236 to 0.261, but on different matched sets, so it is not a
  like-for-like quality drop.

Conclusion: keep the fallback enabled (it buys recall), but it does not solve
box tightness, which remains the lettering blocker.

## Data-quality finding

6 of the 23 curated manifest boxes fall outside the page when mapped onto the
source images (e.g. `ch70-01`: local y 390 + h 145 > page height 487;
`ch70-07`: local y −8). They are excluded from the ground-truth import and
listed in `proba/validation/ground_truth/needs_correction.json`. The manifest
therefore cannot be used as-is for precise IoU; those six need re-annotation.

## Reproduce

```bash
cd src-tauri
cargo run --locked --bin tmanga -- run ../proba/validation/jobs/fallback_off.toml
cargo run --locked --bin tmanga -- run ../proba/validation/jobs/fallback_on.toml
python3 ../scripts/dev-env/eval_chapter_ocr.py --source ../proba/original/Глава_70 \
  --run <run-dir> --manifest ../proba/report/manifest.json \
  --out <out-dir> --use-text-box
```

The job files in `proba/validation/jobs/` use a relative `pages` path; copy them
to a scratch directory if the stage artifacts should not land inside the repo.
