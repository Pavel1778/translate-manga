# Editor UX regression report

## Stage 5
- Multi-path startup and per-document workspace did not change editor tool
  behaviour; text insertion (text tool -> click -> type -> Ctrl+Enter) worked in
  three independent documents (TXT-A/B/C).
- Tab switching preserves items/dirty; no spontaneous tool switching observed.

## Observed defect
- `RENDER-TILE` (OPEN): on document switch/restore the canvas logs
  `IndexSizeError: ... sh value is not equal to height` and shows a tile-load
  error toast; content still renders but a tile may be blank. Recorded, not fixed.

## Not re-driven this stage
Pivot/shape/snap/rotate deep regression; IME; decorative CJK. Status unchanged.
