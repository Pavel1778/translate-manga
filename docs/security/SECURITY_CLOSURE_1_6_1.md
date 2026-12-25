# Security closure — v1.6.1

Scope: repository `Pavel1778/translate-manga`, baseline `d21d29a` (v1.6.0), branch
`release/v1.6.1-quality-closure`.

This document records what was actually inspected. No full secret value is printed here.

## 1. Credential history — GCP API key

Prior working notes claimed a real GCP API key was committed in `docs/USER_GUIDE.md` and
`docs/TRANSLATION_ACCEPTANCE_CRITERIA.md` on two local-only commits (`6d4d0c0`, `1eae26d`).

**Verified finding:**
- Commits `6d4d0c0` and `1eae26d` are **not present** in this repository (not reachable from
  any ref; `git cat-file` reports unknown objects).
- A scan of every reachable commit that touches the string `AIza`
  (`d21d29a 130502f 26d1c35 519a685 63e0e43 3c05296`) found **no 20+ char `AIza…` token** —
  only the documentation literal `AIza…` used to *describe secret scanning*.
- Current tracked tree (`git grep -E 'AIza[0-9A-Za-z_-]{30,}'`) — **no match**.
- `git grep` for `sk-…`, `ghp_…`, `AKIA…`, `-----BEGIN … PRIVATE` in tracked files — **no match**.
- `.env`, `*.key`, `*.pem`, `models/`, parser profile, local review artifacts are in
  `.gitignore` and not tracked.

**Conclusion:** the published repository (`main` @ `d21d29a`, tag `v1.6.0`, release assets)
contains **no real GCP key**. The previously described leak lives outside this repo's history.
So **no rotation is required to make this repo/RC safe**; rotation is only needed if that key
was real and used elsewhere.

### Owner runbook (only if the key is/was real)
1. Google Cloud Console → APIs & Services → Credentials: locate a key created around the date
   the old commits were authored.
2. **Revoke/delete** it; review its API restrictions and audit logs for unexpected use.
3. Create a new key restricted to the needed API(s), with app/HTTP restrictions where possible.
4. Update the secret store used by the app:
   - env for the headless pipeline: `GEMINI_API_KEY` (or `OPENROUTER_API_KEY`);
   - desktop app stores provider keys via the OS keyring (`src-tauri/src/secrets.rs`), not in
     project files — re-enter the key in «Настройки ИИ».
5. Verify: `grep -rE 'AIza[0-9A-Za-z_-]{30,}' .` returns nothing; run one real translation call.
6. Enable GitHub **secret scanning + push protection** on the repo.

## 2. Secrets in artifacts / logs / settings
- RC `.deb` is a compiled binary bundle; documentation is not embedded. Source tree is clean.
- No logs, local settings or temp exports are committed. Parser browser profile
  (`.twmanga-profile/`) and ML models (`models/`) are git-ignored.
- Provider keys come from env or the OS keyring; they are not written into `.zpproj` projects
  or exported images/PDFs.

## 3. ZIP import — path traversal / unsafe extraction
`src-tauri/src/archive.rs` (chapter import):
- `safe_relative_path()` (called per entry, line 262) rejects: absolute paths, Windows drive
  letters (`C:`), NUL bytes, `..` traversal, `:` in names, names ending in `.`/space, and
  Windows reserved device names (CON/PRN/NUL/COM1…/LPT…).
- `is_symlink()` rejects symlink entries.
- Extraction uses a private `TempDir` that deletes itself on drop, including error paths — a
  failed import leaves no half-written state and does not corrupt the project.

**Status: path traversal and unsafe extraction are mitigated** (defense in depth, not only
`enclosed_name`).

## 4. Residual risks (honest)
- GitHub secret scanning/push protection is a repo setting — owner must enable it.
- Old binary assets in `releases/` are not byte-scanned here; they are built from this clean tree.
- Any credential that existed outside this repo is the owner's to rotate; this work did not and
  cannot perform external account actions.

## 5. What this phase changed
No code changes were required for security. This records evidence + owner runbook. Security is
**not** claimed "fully audited" — an external audit remains out of scope.
