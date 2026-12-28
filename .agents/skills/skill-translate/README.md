# skill-translate

A portable Agent Skill for translating manga/manhua chapters with the **Manga Translation
Studio** pipeline. Give an agent a chapter folder/ZIP and the skill lets it OCR, translate
(provider or offline), enforce QA gates, and produce a checked Russian chapter (PNG + PDF)
with an honest quality statement.

## Install into an agent that supports Agent Skills
Copy this folder to your skills directory, e.g.:
```
.agents/skills/skill-translate/     (project)
~/.claude/skills/skill-translate/   (global)
```
The `SKILL.md` frontmatter (`name`, `description`) makes it discoverable.

## Files
- `SKILL.md` — the workflow and rules (read first).
- `references/pipeline-cli.md` — exact env vars/commands, providers, offline MT.
- `references/manifest.md` — curated manifest schema (high-quality path).
- `references/quality-gates.md` — statuses, QA codes, acceptance checklist.
- `examples/manifest.example.json` — starter manifest.

## Quick start
```bash
cd src-tauri
CH69_CHAPTER=/data/Глава_12 CH69_OUT=/tmp/ch12 CH69_STAGE=all CH69_LANG=chi_sim \
CH69_KIND=gemini CH69_MODEL=gemini-flash-lite-latest CH69_API_KEY="$GEMINI_API_KEY" \
cargo run --locked --example chapter69_pipeline
```
Then check `report.json` gates and open several `pages/*.png` before declaring done.

## License
Documentation under CC BY 4.0; code snippets follow the host project's license.
