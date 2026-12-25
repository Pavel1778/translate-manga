# Phase 0 — Git baseline (2026-12-22)

Collected with `git fetch origin --prune` immediately before the work.

## Facts

| Item | Value |
| --- | --- |
| Working branch | `feat/manga-studio-production-engine` |
| HEAD | `28ff6e83c8d740bdcd7a2bbfa50d390efaf30e65` |
| Working tree | clean (0 changes) |
| `origin/main` | `1807246278fe3b4ff062579187051231eb3c9bde` |
| `origin/feat/manga-studio-production-engine` | `28ff6e8` (same as HEAD) |
| `origin/integration/universal-engine-rc-publish` | `256bd5e0b1e85e193cca06a40b60d2e21d798afd` |
| merge-base (feat, universal) | `1807246` |
| merge-base (main, both) | `1807246` |
| feat vs main | 190 files, +16 882 / −217 |
| universal vs main | 72 files, +36 621 / −136 |
| Unresolved Git operations | none (no merge/rebase/cherry-pick in progress) |

Both feature lines are **siblings** of `main`, not ancestors of each other.

```
1807246 (main)
  ├── 141d4fa → 6eb2ea3 → 9a48ff2 → 28ff6e8   feat/manga-studio-production-engine
  └── bd9f5a5 → 256bd5e                        integration/universal-engine-rc-publish
```

## Repository state relevant to this phase

- `main` is untouched by both lines.
- The universal branch adds `analysis.rs`, `chapter.rs`, `manga.rs`, `smart_crop.rs`,
  `textfit.rs`, `visualqa.rs`, the `analyze_chapter` command, `ChapterAnalysisDialog`,
  and a WindowViewer fix.
- The production branch adds the pipeline wiring (`detect auto`, duplicate reuse,
  real translation, cleaning typeset, `qa` stage), honest QA metrics,
  `PageTransform`, OCR measurements and `proba/metrics/*`.

## Environment

The sandbox was reset between sessions: Rust, the Tauri system libraries and
Tesseract are reinstalled at the start of this phase. `node_modules` lives in the
repository and survived.

## Constraints in force

No push, merge, PR, `main` change, branch deletion, force push or history rewrite
without explicit permission. The universal branch is read-only for this work.
