import type { ThemeMode } from "../types";

export const THEME_KEY = "zps-theme";

const isMode = (value: string | null): value is ThemeMode =>
  value === "dark" || value === "light" || value === "system";

export function loadTheme(
  storage: Pick<Storage, "getItem"> | null = typeof localStorage === "undefined"
    ? null
    : localStorage
): ThemeMode {
  if (!storage) return "dark";
  try {
    const stored = storage.getItem(THEME_KEY);
    return isMode(stored) ? stored : "dark";
  } catch {
    return "dark";
  }
}

export function saveTheme(
  mode: ThemeMode,
  storage: Pick<Storage, "setItem"> | null = typeof localStorage === "undefined"
    ? null
    : localStorage
): void {
  if (!storage) return;
  try {
    storage.setItem(THEME_KEY, mode);
  } catch {
    // storage can be unavailable in restricted webviews
  }
}

export function resolveTheme(mode: ThemeMode, prefersDark: boolean): "dark" | "light" {
  if (mode === "system") return prefersDark ? "dark" : "light";
  return mode;
}

export function applyTheme(
  mode: ThemeMode,
  options: {
    root?: { setAttribute: (name: string, value: string) => void; style?: { colorScheme?: string } };
    prefersDark?: boolean;
  } = {}
): "dark" | "light" {
  const prefersDark =
    options.prefersDark ??
    (typeof window !== "undefined" && typeof window.matchMedia === "function"
      ? window.matchMedia("(prefers-color-scheme: dark)").matches
      : true);
  const resolved = resolveTheme(mode, prefersDark);
  const root = options.root ?? (typeof document !== "undefined" ? document.documentElement : null);
  if (root) {
    root.setAttribute("data-theme", resolved);
    if (root.style) root.style.colorScheme = resolved;
  }
  return resolved;
}
