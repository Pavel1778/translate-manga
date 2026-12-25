/** Pure helpers for the multi-document tab strip. */

export type DocKind = "project" | "chapter" | "archive" | "new";

export interface DocTab {
  /** Backend document id. */
  id: string;
  title: string;
  kind: DocKind;
  dirty: boolean;
}

/** Insert a tab, or update the existing one with the same id (keeps order). */
export function upsertTab(tabs: DocTab[], tab: DocTab): DocTab[] {
  const index = tabs.findIndex((entry) => entry.id === tab.id);
  if (index === -1) return [...tabs, tab];
  const next = tabs.slice();
  next[index] = { ...tabs[index], ...tab };
  return next;
}

export function removeTab(tabs: DocTab[], id: string): DocTab[] {
  return tabs.filter((entry) => entry.id !== id);
}

/** Short, single-line label for a tab (long chapter titles are truncated). */
export function tabLabel(title: string, max = 22): string {
  const trimmed = title.replace(/\s+/g, " ").trim() || "Без названия";
  if (trimmed.length <= max) return trimmed;
  return `${trimmed.slice(0, Math.max(1, max - 1)).trimEnd()}…`;
}

/**
 * Which tab becomes active after `closingId` is closed.
 * Returns `null` when no tab remains.
 */
export function nextActiveTab(tabs: DocTab[], closingId: string): string | null {
  const index = tabs.findIndex((entry) => entry.id === closingId);
  const remaining = tabs.filter((entry) => entry.id !== closingId);
  if (remaining.length === 0) return null;
  if (index === -1) return remaining[remaining.length - 1].id;
  // Prefer the tab to the right, else the one to the left.
  const right = tabs[index + 1];
  if (right && right.id !== closingId) return right.id;
  return remaining[remaining.length - 1].id;
}

/** True when any tab has unsaved changes. */
export function anyDirty(tabs: DocTab[]): boolean {
  return tabs.some((entry) => entry.dirty);
}
