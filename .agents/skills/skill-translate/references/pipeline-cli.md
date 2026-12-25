# Pipeline CLI / headless driver reference

Two ways to run the same engine:

## A. Headless example driver (recommended for agents)
`src-tauri/examples/chapter69_pipeline.rs` — env-var driven, one process, writes all artifacts.

| Var | Meaning | Default |
|---|---|---|
| `CH69_CHAPTER` | folder with extracted pages (png/webp/jpg) | `/tmp/ch69/Глава_69` |
| `CH69_OUT` | output folder | `/tmp/ch69/out` |
| `CH69_STAGE` | `all` \| `ocr` \| `translate` \| `clean` \| `export` \| `post` | `all` |
| `CH69_LANG` | tesseract lang (`chi_sim`, `chi_auto`, `jpn`, `kor`, `eng`) | `chi_auto` |
| `CH69_KIND` | provider: `gemini` `openai` `openrouter` `anthropic` `ollama` `custom` `offline` | `gemini` |
| `CH69_BASE` | provider base URL | gemini endpoint |
| `CH69_MODEL` | model id | `gemini-3.5-flash` |
| `CH69_API_KEY` | key (falls back to `GEMINI_API_KEY` then `OPENROUTER_API_KEY`) | — |
| `CH69_BATCH` | regions per translation request | `6` |
| `CH69_PAGES` | limit to first N pages | `0` (all) |
| `CH69_PAGES_LIST` | comma-separated 1-based pages (control run) | — |
| `CH69_FONT` | font family | `Balsamiq Sans` |
| `CH69_MANIFEST` | curated manifest path (see manifest.md) | — |
| `CH69_MANIFEST_TEXT_ONLY` | use manifest text, translate automatically | unset |
| `CH69_TRANSLATIONS_EDIT` | JSON `{id: text}` post-edit of machine output | — |

Example (Chinese chapter, Gemini flash-lite):
```bash
cd src-tauri
CH69_CHAPTER=/data/Глава_12 CH69_OUT=/tmp/ch12 CH69_STAGE=all CH69_LANG=chi_sim \
CH69_KIND=gemini CH69_MODEL=gemini-flash-lite-latest CH69_API_KEY="$GEMINI_API_KEY" \
CH69_BATCH=6 CARGO_TARGET_DIR=/tmp/target \
cargo run --locked --example chapter69_pipeline
```

Providers (base URL auto-appends `/v1` for openai-family, `/v1beta` for gemini):
- OpenRouter: `CH69_KIND=openrouter CH69_BASE=https://openrouter.ai/api/v1 CH69_MODEL=<vendor/model>`
- OpenAI: `CH69_KIND=openai CH69_BASE=https://api.openai.com CH69_MODEL=gpt-4o-mini`
- Ollama: `CH69_KIND=ollama CH69_BASE=http://localhost:11434 CH69_MODEL=llama3.1`
- Offline: `CH69_KIND=offline` (CTranslate2/Argos zh→en→ru; needs downloaded models)

If a provider returns 404, the model id is wrong; 429/402 = quota/credits.

## B. `tmanga` CLI + pipeline TOML
Deterministic jobs (see repo `docs/PIPELINE.md`):
```bash
cargo run --locked --bin tmanga -- run job.toml      # stages: stitch detect ocr translate mask inpaint typeset export qa
cargo run --locked --bin tmanga -- validate job.toml
cargo run --locked --bin tmanga -- parse --help       # download chapters (needs Chromium)
```

## Outputs (per chapter)
`pages/NNN.png`, `pdf/<title>.pdf`, `<title>_длинный.png`, `chapter_map.json`,
`ocr.json`, `translations.json`, `dialogue_units.json`, `items.json`, `text_layout.json`,
`crop_proposals.json`, `qa.json` / `report.json`, `visual_qa.json`.
