export interface PageSpan {
  y: number;
  height: number;
}

/**
 * Page that owns the vertical centre of the viewport. Keyboard scrolling
 * (Home/End/PageUp/PageDown) moves the canvas without changing `activePage`,
 * so page-local tools (OCR, Crop, page operations) would otherwise act on the
 * page that was selected before the scroll.
 */
export function pageIndexAtViewportCenter(
  pages: readonly PageSpan[],
  offset: number,
  viewport: number,
  zoom: number
): number | null {
  if (pages.length === 0 || viewport <= 0) return null;
  const worldCenter = (offset + viewport / 2) / Math.max(zoom, 0.001);
  for (let index = 0; index < pages.length; index += 1) {
    if (worldCenter < pages[index].y + pages[index].height) return index;
  }
  return pages.length - 1;
}
