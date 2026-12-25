import type { Selection } from "../types";

/**
 * Rectangle a fresh raster edit touched, as reported by `history_rect`.
 * `null` means the entry is not a local patch (whole-image edit such as
 * `clean_regions`), so every cached tile must be dropped.
 */
export type HistoryRect = [number, number, number, number] | null;

/**
 * Decides which tiles a raster edit must invalidate.
 *
 * `afterRaster` used to rely on `rev` as the tile-cache key, so dropping the
 * `setRev` call for performance left brush strokes invisible until the next
 * pan/zoom. The touched rectangle now drives invalidation; a whole-image entry
 * still invalidates everything.
 */
export function tilesToInvalidate(rect: HistoryRect): Selection | null {
  if (!rect) return null;
  const [x, y, w, h] = rect;
  if (!(w > 0) || !(h > 0)) return null;
  return { x, y, w, h };
}
