# Real user testing guide (v1.5.0)

1. Install: `sudo dpkg -i "Zato Pereveli Studio_1.5.0_amd64.deb"` (deps:
   webkit2gtk-4.1, gtk3, tesseract-ocr + language packs). Uninstall:
   `sudo dpkg -r zato-pereveli-studio`.
2. First launch: open «Файл → Открыть папку с главой» or drop a ZIP/CBZ.
3. OCR: choose the OCR tool, drag a box over a bubble, pick the language, run.
4. AI: «Настройки ИИ» → provider (Gemini/OpenAI-compatible/Ollama), paste your
   own API key (stored in the OS keyring; never share it), pick a model.
5. Manga Profile: save OCR language, target language, context level, instructions
   and glossary as a reusable profile; apply in one click.
6. Edit text blocks; Undo/Redo; Save project (`.zpproj`).
7. Export: PNG/JPEG/ZIP/CBZ/PSD with page range and scale/quality.
8. Recovery: on crash the app offers to restore unsaved documents.
9. Bug report: describe steps, attach screenshots and app log
   (`~/.local/share/zato-pereveli-studio/`); **do not** send API keys or private
   manga files.
10. Backup: keep copies of your `.zpproj` projects before experiments.

Known issues: see `docs/LIVE_TESTING_ISSUES.md` and the CHANGELOG 1.5.0 section.
