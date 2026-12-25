# Live testing release report (v1.5.0)

- Artifact: `Zato Pereveli Studio_1.5.0_amd64.deb` (6 448 604 bytes),
  SHA-256 `677c213a3a398c1e31c4c2fdfc6040c478df231a109526347b63686547130d1f`.
- Installed via `dpkg -i` (1.5.0) and launched under Xvfb: start screen + chapter
  rendering verified, version label **v1.5.0**.
- Multi-document behaviour on the release build inherits Stage 5/6 evidence
  (3-tab crash recovery; 51-switch no tile error; eviction resident 6/evicted 1).
- Known gaps remain (AI GUI race, zoom/split GUI, lifecycle matrix, export during
  switch, OCR→AI E2E, full RSS/heap, Windows/macOS/NSIS, updater signing).
- Live testing has started; see `LIVE_TESTING_LOG.md` / `LIVE_TESTING_ISSUES.md`.
