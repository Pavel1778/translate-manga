import {
  DEFAULT_SYNC,
  clampRatio,
  sanitizeSyncPrefs,
  type SyncPrefs,
} from "./windowSync";

export const SPLIT_LAYOUT_KEY = "zps-split-layout";
export const SPLIT_SYNC_KEY = "zps-split-sync";

export type SplitLayout = "horizontal" | "vertical";

export interface SplitLayoutPrefs {
  ratio: number;
  mobile: boolean;
  leftSource: string;
  rightSource: string;
  layout: SplitLayout;
}

export const defaultSplitLayout = (): SplitLayoutPrefs => ({
  ratio: 50,
  mobile: false,
  leftSource: "original",
  rightSource: "current",
  layout: "horizontal",
});

export function sanitizeSplitLayout(raw: unknown): SplitLayoutPrefs {
  const fallback = defaultSplitLayout();
  if (!raw || typeof raw !== "object") return fallback;
  const value = raw as Partial<SplitLayoutPrefs>;
  return {
    ratio: clampRatio(Number(value.ratio)),
    mobile: value.mobile === true,
    leftSource:
      typeof value.leftSource === "string" && value.leftSource
        ? value.leftSource
        : fallback.leftSource,
    rightSource:
      typeof value.rightSource === "string" && value.rightSource
        ? value.rightSource
        : fallback.rightSource,
    layout: value.layout === "vertical" ? "vertical" : "horizontal",
  };
}

const storageOf = (storage?: Storage): Storage | null =>
  storage ?? (typeof localStorage !== "undefined" ? localStorage : null);

export function loadSplitLayout(storage?: Storage): SplitLayoutPrefs {
  try {
    const store = storageOf(storage);
    const raw = store?.getItem(SPLIT_LAYOUT_KEY);
    return raw ? sanitizeSplitLayout(JSON.parse(raw)) : defaultSplitLayout();
  } catch {
    return defaultSplitLayout();
  }
}

export function saveSplitLayout(prefs: SplitLayoutPrefs, storage?: Storage): void {
  try {
    storageOf(storage)?.setItem(SPLIT_LAYOUT_KEY, JSON.stringify(prefs));
  } catch {
    // layout persistence is best-effort
  }
}

export function loadSplitSync(storage?: Storage): SyncPrefs {
  try {
    const store = storageOf(storage);
    const raw = store?.getItem(SPLIT_SYNC_KEY);
    return raw ? sanitizeSyncPrefs(JSON.parse(raw)) : { ...DEFAULT_SYNC };
  } catch {
    return { ...DEFAULT_SYNC };
  }
}

export function saveSplitSync(prefs: SyncPrefs, storage?: Storage): void {
  try {
    storageOf(storage)?.setItem(SPLIT_SYNC_KEY, JSON.stringify(prefs));
  } catch {
    // layout persistence is best-effort
  }
}
