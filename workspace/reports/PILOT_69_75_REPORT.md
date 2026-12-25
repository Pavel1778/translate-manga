# Pilot 69–75 report

- Multi-pass OCR + cleaning engine integrated; validated on **ch69** with `--force`:
  223 regions, restored 30, rejected 73, needs_review 120, **residual CJK 139** (from 242).
- The other pilot chapters (70–75) still run the earlier single-case cleaning; they must be re-run with the
  current engine before acceptance. This is intentionally NOT claimed done.
- Requirement before scaling: bring 69–75 to CJK≈0 or explicit, justified exceptions; then regression on
  random pages; then scale. Not yet satisfied.
