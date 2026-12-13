import type { Viewport } from "../types";

/**
 * Which parts of the view follow the other pane/window. Each flag is
 * independent on purpose: comparing two pages often needs a shared zoom but
 * independent scrolling, and editing needs an unsynced selection.
 */
export interface SyncPrefs {
  zoom: boolean;
  pan: boolean;
  scroll: boolean;
  page: boolean;
}

export const DEFAULT_SYNC: SyncPrefs = {
  zoom: true,
  pan: true,
  scroll: true,
  page: true,
};

export function sanitizeSyncPrefs(raw: unknown): SyncPrefs {
  if (!raw || typeof raw !== "object") return { ...DEFAULT_SYNC };
  const value = raw as Partial<SyncPrefs>;
  return {
    zoom: value.zoom !== false,
    pan: value.pan !== false,
    scroll: value.scroll !== false,
    page: value.page !== false,
  };
}

export const clampZoom = (value: number) =>
  Math.min(8, Math.max(0.03, Number.isFinite(value) ? value : 1));

export const clampRatio = (value: number, min = 20, max = 80) =>
  Math.min(max, Math.max(min, Number.isFinite(value) ? value : 50));

/** Screen-space pan that keeps the same world point visible after a zoom change. */
export function scaledPan(from: Viewport, targetZoom: number): { x: number; y: number } {
  const ratio = targetZoom / (from.zoom || 1);
  return { x: from.x * ratio, y: from.y * ratio };
}

/**
 * Mirrors one viewport onto another according to the enabled sync flags.
 * Zoom is applied first, then pan/scroll, so a shared zoom never jumps the
 * visible fragment. With all flags off the target viewport is unchanged.
 */
export function mirrorViewport(
  from: Viewport,
  to: Viewport,
  sync: SyncPrefs
): Viewport {
  const zoom = sync.zoom ? clampZoom(from.zoom) : to.zoom;
  let x = to.x;
  let y = to.y;
  if (sync.pan) {
    const pan = scaledPan(from, zoom);
    x = pan.x;
    y = pan.y;
  } else if (sync.scroll) {
    y = scaledPan(from, zoom).y;
  }
  return { x, y, zoom };
}

/** Pan that puts the top of a page at a fixed padding inside the pane. */
export function pageTopPan(pageY: number, zoom: number, padding = 24): number {
  return padding - pageY * zoom;
}

/** Applies page alignment without touching the zoom. */
export function alignToPage(
  viewport: Viewport,
  pageY: number,
  padding = 24
): Viewport {
  return { ...viewport, y: pageTopPan(pageY, viewport.zoom, padding) };
}

/** Zoom that fits a page width into the pane (never above 400%). */
export function fitPageWidth(
  pageWidth: number,
  paneWidth: number,
  padding = 48
): number {
  const available = Math.max(80, paneWidth - padding);
  return clampZoom(available / Math.max(1, pageWidth));
}

/** Vertical position of a page inside the document, in document pixels. */
export function pageOffset(
  pages: Array<{ y: number; height: number }>,
  index: number
): number {
  if (!pages.length) return 0;
  const clamped = Math.min(pages.length - 1, Math.max(0, index));
  return pages[clamped]?.y ?? 0;
}

export function pageHeightAt(
  pages: Array<{ height: number }>,
  index: number
): number {
  if (!pages.length) return 1;
  const clamped = Math.min(pages.length - 1, Math.max(0, index));
  return Math.max(1, pages[clamped]?.height ?? 1);
}
