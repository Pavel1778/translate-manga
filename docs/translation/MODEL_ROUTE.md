# Model route — explicit (no paid)

Branch `release/v1.6.1-quality-closure`. This pins exactly which model is used, to resolve the
"Gemini free tier vs OpenHands Cloud" ambiguity.

## What is actually used
- **Provider:** Google **Gemini** via the existing `CH69_KIND=gemini` path in the pipeline.
- **Model:** `gemini-flash-lite-latest` (`CH69_MODEL`).
- **Auth:** `GEMINI_API_KEY` (env / owner account), **free-tier quota** (Google AI Studio limits:
  requests/day, tokens/min). If limits are reached the provider returns 429/RESOURCE_EXHAUSTED.
- **No paid path:** no OpenRouter (0 credits, not used), no OpenAI/Anthropic paid, no paid
  fallback. `tmanga`/OCR/render/PDF are fully local (Tesseract `chi_sim`, Rust `image`).

## OpenHands Cloud
- OpenHands Cloud is the **agent execution environment** here, not a translation model wired into
  the pipeline. There is no configured OpenHands LLM endpoint/model in `ProviderConfig`, so it is
  **not** used for translation. This is stated explicitly to avoid conflating the two.
- If an OpenHands-hosted free model must be used later, it requires adding an OpenAI-compatible
  provider (base URL + model id) — not done in this pass (would be a code/config change).

## Quota behaviour in the queue
- The orchestrator (`scripts/dev-env/batch_translate.py`) treats `quota|429|rate limit|
  resource_exhausted` in translation errors as **transient**:
  - the chapter is marked `deferred_model`, not `ready`/`incomplete`-by-failure;
  - the queue continues to the next chapter; deferred chapters are re-run on a later pass
    (after quota reset) because their status is not `ready`.
- So a quota wall slows the batch and extends wall-clock time; it does **not** corrupt results and
  does **not** trigger any paid fallback.

## Cost
$0 within the free tier. No billing is enabled. Token/estimate tracking is in
`docs/translation/BATCH_PILOT_REPORT.md`; quotas (not $) are the limiting factor.

## Exact pipeline params
`CH69_KIND=gemini CH69_MODEL=gemini-flash-lite-latest CH69_BATCH=6 CH69_LANG=chi_sim`,
OCR local `tesseract` (chi_sim), render local. No other provider.
