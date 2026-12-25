# Live testing plan (v1.5.0)

Goal: exercise the released build on real manga/manhua chapters and record
findings without touching original user files.

## Scope
- Import: folder, ZIP, CBZ; JPG/PNG/WebP; Unicode filenames; multi-page; mixed
  page sizes/aspect ratios; dense text; vertical CJK; multiple regions.
- Workflow: import → open → navigate → OCR → edit source → Manga Profile →
  translate → text block → move/resize → Undo/Redo → save → restart → reopen →
  export (PNG/JPEG/ZIP/CBZ/PSD) → compare with original.
- Failure paths: provider error/timeout/cancel/missing key; corrupt input;
  export failure; recovery failure; duplicate open; switch during operation;
  close dirty document.
- Multi-doc: 2–3 documents, tabs, independent autosave, crash recovery.
- Performance: startup, switch, OCR, AI, export, save/autosave, long session.

## Method
- Use copies under `/tmp` or user-designated working dirs; never mutate originals.
- Screenshot + log each scenario; record RSS from `/proc/<pid>/status`.
- File issues in `docs/LIVE_TESTING_ISSUES.md` with ID/severity/repro/evidence.

## Environment
- Linux sandbox, Xvfb, DEB-installed `zato-pereveli-studio` 1.5.0.
- Tesseract 5.x with CJK packs; AI provider needs a real key (out of scope for
  automated runs unless provided).
