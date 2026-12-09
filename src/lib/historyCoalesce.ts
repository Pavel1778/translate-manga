import type { HistoryEntry } from "../types";

export interface CoalesceMark {
  key: string;
  at: number;
}

export const COALESCE_WINDOW_MS = 800;

/**
 * Decides whether a property edit should extend the previous history entry
 * instead of pushing a new one.
 *
 * Only a `vector` entry can absorb the change: its `before` snapshot already
 * holds the pre-drag state, so overwriting `after` keeps the undo step whole.
 * Merging into a raster entry would silently drop the vector edit from the
 * history, so that case always pushes.
 */
export function shouldCoalesce(
  previous: CoalesceMark | null,
  key: string,
  now: number,
  previousEntry: HistoryEntry | undefined,
  windowMs = COALESCE_WINDOW_MS
): boolean {
  return (
    previous !== null &&
    previous.key === key &&
    now - previous.at < windowMs &&
    previousEntry?.type === "vector"
  );
}
