# Baseline: two published lines (2026-12-23)

Read-only. Nothing merged, pushed or rewritten by this document.

## Heads

| Ref | SHA | Note |
| --- | --- | --- |
| `origin/main` | `1807246` | base of everything |
| `origin/feat/manga-studio-production-engine` | **`9bd4cd4`** | this work |
| `origin/integration/universal-engine-merged-publish` | **`7d1b6d1`** | merged snapshot, **different history** |
| `origin/integration/universal-engine-rc-publish` | `256bd5e` | earlier universal line |
| merge-base (feat, merged-publish) | `1807246` | |

## Important: merged-publish is not a merge of `feat`

`9bd4cd4` and `db8f084` are **not ancestors** of `7d1b6d1`. The merged branch is a
parallel snapshot (4 commits: `8ad87f8`, `ac69a07`, `e491030`, `7d1b6d1`) whose
last commit is *also* titled “text-tight boxes, qa fragments and chapter 70
domain evaluation”. The work was redone there, not merged from here.

Consequences:

- test results of `feat` **cannot** be carried over to `merged-publish`;
- `diff feat..merged-publish` is 85 files, +36 927 / −8 494;
- the two lines are now divergent duplicates of the same ideas, which is the
  duplication the architecture document warns about.

Checked on the merged branch: `pipeline/stage.rs::lines_box` scales by
`block.w/h`, i.e. the normalized-coordinate fix is present there too. That is a
source read, not a build — the merged branch has **not** been compiled or tested
here.

## Verified state of `feat` at `9bd4cd4`

| Command | Result |
| --- | --- |
| `cargo fmt --check` | PASS |
| `cargo check --locked --all-targets` | PASS, 0 warnings |
| `cargo test --locked --lib` | 397 passed / 0 failed / 38 ignored |
| `npx tsc --noEmit` | PASS |
| `npm test` | 464 passed (62 files) |

## Verified state of `merged-publish` at `7d1b6d1`

`NOT VERIFIED`: no checkout, no build, no tests in this environment.

## Security

- No secret pattern (`AIza…`, `sk-…`, `ghp_…`) found in the working tree or in
  the delivered source archive.
- The Gemini key used earlier was passed only as an environment variable and was
  never printed or committed. **Rotation is the owner's action** (Google Cloud
  console → APIs & Services → Credentials → delete/rotate the key). If that key
  was ever shown in another session or report, rotate it and prefer a key
  restricted to the Generative Language API.
