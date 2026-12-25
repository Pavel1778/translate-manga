---
name: skill-translate
description: Translate manga/manhua chapters end-to-end with the Manga Translation Studio pipeline — OCR, fragment merge, reading order, glossary, provider translation, QA, cleaning and typesetting — and produce a checked Russian chapter (PNG + PDF). Use when an agent must translate a chapter folder/ZIP/CBZ, build a curated manifest, run the headless pipeline, or validate translation quality and exports.
---

# skill-translate — translate a chapter, adequately and honestly

Turn a chapter's source pages (Chinese/Japanese/Korean manhwa) into a readable Russian
chapter with the **Manga Translation Studio** engine, at a realistic quality bar and with
reproducible commands.

Golden rule: **do not claim success you did not render and inspect.** "N/N translated"
means *detected regions*, not every bubble. State what was left in the original and why.

## 0. Prerequisites
- `cargo` (repo `src-tauri`), `tesseract` with `chi_sim`/`jpn`/`kor`, Tauri system deps
  (`pkg-config cmake libwebkit2gtk-4.1-dev libgtk-3-dev libayatana-appindicator3-dev librsvg2-dev libssl-dev`).
- A provider key: `GEMINI_API_KEY` / `OPENROUTER_API_KEY`, or local Ollama.
- Cost first: ~1 request per 4–6 bubbles. A 30-bubble chapter ≈ 6 calls. Estimate before paid runs.

## 1. Choose mode (the quality lever)
- **Curated** (`manifest.json` with human-checked text + boxes): high, reproducible. Only this
  can claim "correct". See `references/manifest.md`.
- **Automatic** (raw pages): fast draft, OCR-bounded (misses stylised/cut glyphs).

## 2. Run the pipeline (headless driver = same lib as GUI)
```bash
cd src-tauri
CH69_CHAPTER=/abs/path/Глава_XX CH69_OUT=/tmp/chXX_out CH69_STAGE=all \
CH69_LANG=chi_sim CH69_KIND=gemini CH69_MODEL=gemini-flash-lite-latest \
CH69_API_KEY="$GEMINI_API_KEY" CH69_BATCH=6 CARGO_TARGET_DIR=/tmp/target \
cargo run --locked --example chapter69_pipeline
```
Curated: add `CH69_MANIFEST=/abs/path/manifest.json`. Re-translate curated text:
`CH69_MANIFEST_TEXT_ONLY=1`. Post-edit: `CH69_TRANSLATIONS_EDIT=edit.json`. Offline:
`CH69_KIND=offline`. Full reference: `references/pipeline-cli.md`.

## 3. What to translate
- Translate SPEECH/THOUGHT/NARRATION/MESSAGE/SIGN with plot value; skip WATERMARK/LOGO/
  credits/DECORATION; SFX only by choice.
- Reading order zh/ko L→R top→bottom, ja R→L; a bubble cut by a page seam is ONE reply.
- Natural literary Russian; keep names/terms consistent; never invent text for damaged OCR.

## 4. Quality gates (block export on failure)
Separate source status (`accepted|review|blocked`) and translation status
(`candidate|accepted|review|rejected|missing`). Blocked/review never auto-accept; only
`accepted` is exported in strict mode. After a run verify:
`textFit.fits==checked`, `missingGlyphs==0`, `untranslatedCjk==0`,
`visualQa.damagePages==0`, erased ink outside lettering `==0`; visually open a text page,
a dark/art page and a previously-buggy page. List restored/untranslated bubbles.
Details: `references/quality-gates.md`.

## 5. Deliver per chapter
`pages/001.png…`, `chapter_XX.pdf`, `glossary.md`, `translations.json`, `ocr.json`,
`qa/` or `visual_qa_report.md`, `README.md` (mode, counts, honest limits).
Never modify sources; never present curated as automatic quality.

## References
- `references/pipeline-cli.md`, `references/manifest.md`, `references/quality-gates.md`
- Upstream rules: `.agents/skills/manga-translation/SKILL.md`
