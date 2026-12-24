# INITIAL AUDIT — branch `translate-manga`

Independent audit at start of this phase (not trusting earlier reports).

## Git
- Branch: **`translate-manga`**; HEAD at audit: `e89f4e1`.
- `main` = `v1.6.0` = `d21d29a` — **untouched**. No push/merge/PR/release.
- Structure present: `originals/`, `workspace/{merged,ocr,translations,cleaning,rendered,pdf,audits,reports,checkpoints}`, `scripts/`.

## Tools (in sandbox at audit)
- tesseract 5.5 (chi_sim), Pillow 11.1, numpy 2.2. Environment wipes `/tmp`+`/usr` periodically;
  `scripts/bootstrap.sh` restores tesseract/PIL.

## Originals (downloaded)
- **69 chapter dirs (069–137)**, **6381 pages total**; both parts present per chapter.
- Manifests: **68 complete** (part-1 + part-2 with per-page SHA256); **ch138 manifest in progress**.
- Integrity: **0 SHA256 mismatches** across all files; **0 cross-chapter duplicate mid-pages**
  (the earlier `chapter_0` cache-collision bug is **not** present in these downloads).
- Ordering/parts: both `part-1/` and `part-2/` present; no empty parts observed.

## Processing (workspace)
- Processed chapters: **~22 (69–90)**, all `needs_manual_review`; **0 `ready`** (correct — CJK remains).
- PDFs: 22; rendered dirs: 22. OCR/translations/audits JSON present per chapter.
- Background processes are **not durable** (they die on env reset) — recovery via checkpoint + bootstrap.

## Defects found (to fix; priority order)
1. **Residual CJK is high** (verify ch69: 332 CJK chars) — from white-on-dark text, SFX,
   watermarks (`包子漫畫`,`變月文化`), textured regions. This is the #1 quality blocker.
2. **Single-pass OCR misses white-on-dark** — addressed by the new **multi-pass OCR**
   (original + inverted + 2× upscale, IoU reconciliation) now implemented in `pipeline.py`.
3. **Dark/textured cleaning** must be stroke-limited and art-guarded; rectangular fill is banned.
4. **Batch translation line loss** — mitigated by per-line fallback; must be tested.
5. **Background non-durability** — checkpoint/bootstrap; do not rely on long-running processes.
6. **ch138 partial** — resume download.
7. No chapter may be `ready` while residual CJK > 0 — policy enforced by `verify_chapter.py`.

## What "verify" currently proves
`scripts/verify_chapter.py` independently checks both parts + per-file SHA256 vs manifest +
`rendered==originals` + `PDF==rendered` + residual-CJK-by-OCR → `ready/needs_manual_review/incomplete`.
Ch69 verified: originals 91 / rendered 91 / pdf 91 / CJK 332 → `needs_manual_review`.

## Plan for this phase (concrete)
1. Multi-pass OCR (done) → re-run pilot **69–75** with `--force`, measure CJK drop via verify.
2. Hardened cleaning (stroke-limited, art-guard) + contrast-aware RU rendering.
3. Keep downloading to 200 available chapters (resume).
4. Independent verify + tests + docs; only then scale.
