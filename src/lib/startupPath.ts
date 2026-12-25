/** How the app should interpret the path it was launched with. */
export type StartupAction = "project" | "archive" | "folder";

/**
 * Classify a startup path (CLI argument / OS "open with").
 *
 * A saved project is a directory named `*.zpproj`. Treating it as a chapter
 * folder imported its `clean.png`/`original.jpg` as two page images and silently
 * dropped the text, OCR regions and translations, so it must be opened as a
 * project instead of imported as pages.
 */
export function resolveStartupAction(path: string): StartupAction {
  const trimmed = path.trim();
  if (/\.zpproj[\\/]?$/i.test(trimmed)) return "project";
  if (/\.(zip|cbz)$/i.test(trimmed)) return "archive";
  return "folder";
}
