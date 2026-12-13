# Security audit — v1.4.6

## Findings and fixes

| Area | Finding | Action | Status |
| --- | --- | --- | --- |
| Rust deps | direct `zip 2.6.1` had critical extraction advisories (RUSTSEC-2026-0369/-0367/-0429/-0545/-0548) | upgraded to `zip 9.9.0`; archive/export regression re-run | FIXED_VERIFIED |
| Rust deps | `serde_json 1.0.154` had RUSTSEC-2026-0649/-0650/-0659 | upgraded to `1.0.157` | FIXED_VERIFIED |
| Rust deps | unmaintained/yanked warnings (`chrono`, `paste`, `ttf-parser`, `zbus_names`, `zvariant`, yanked serde/pin-project-lite) | no patched release available; no known exploit path in this app | ACCEPTED / documented |
| npm deps | `npm audit --audit-level=high` | 0 vulnerabilities | VERIFIED |
| Secrets | API/MT keys stored in OS keyring, legacy migration, log redaction | existing v1.4.5 controls re-reviewed | VERIFIED |
| Secret scan | `verify_release.py --config-only` high-precision scan | 15/15 PASS | VERIFIED |
| Archive import | traversal, absolute paths, symlinks, duplicates, ADS, Windows names, zip bombs | existing guards + `zip 9`; 25 archive tests PASS | VERIFIED |
| Export | silent overwrite | `create_new`, empty-directory preflight, real-file tests | VERIFIED |
| IPC | language codes, model URL hosts, 500k text limit | existing v1.4.5 validation re-reviewed | VERIFIED |
| WebView | CSP `default-src 'self'`; no remote script | config check | VERIFIED |
| Updater | no production signing key | BLOCKED, not claimed secure | BLOCKED |

## Rust audit

`cargo audit` after upgrades: **0 vulnerabilities**; 11 allowed warnings
(unmaintained crates and yanked versions with no patched release).

## Archive API usage

The app never calls `ZipArchive::extract()`; it iterates entries itself, rejects
symlinks and unsafe paths, limits entry/total size and count, and writes only
validated image files. The `zip 9` upgrade removes the vulnerable extraction
paths from the dependency tree regardless.

## Updater

Updater signing remains BLOCKED: no production key is available. The release
does not claim signed auto-update.

## Data leaving the machine

- OCR is local (Tesseract CLI).
- Offline translation is local (CTranslate2/Argos).
- AI providers are optional and require explicit user configuration/key.
- No project/image is uploaded automatically.
