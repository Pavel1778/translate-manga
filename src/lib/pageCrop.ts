import type { PageInfo, Selection } from "../types";

/** Pages that still intersect a document-level crop rectangle. */
export function pagesIntersecting(pages: PageInfo[], rect: Selection): PageInfo[] {
  return pages.filter(
    (page) => page.y < rect.y + rect.h && page.y + page.height > rect.y
  );
}

/** Returns how many pages survive a crop, or null when nothing is removed. */
export function pagesLostByCrop(
  pages: PageInfo[],
  rect: Selection
): { remaining: number; total: number } | null {
  if (pages.length <= 1) return null;
  const remaining = pagesIntersecting(pages, rect).length;
  return remaining < pages.length ? { remaining, total: pages.length } : null;
}

export interface CropTarget {
  pageIndex: number;
  x: number;
  y: number;
  w: number;
  h: number;
}

/**
 * Maps a document-space rectangle to page-local crop coordinates.
 *
 * The page under the cursor wins; when the rectangle only touches page seams we
 * take the page it overlaps most. Coordinates are clamped so a drag that starts
 * slightly outside the strip can never produce a zero-size or inverted crop.
 */
export function cropTargetForRect(
  pages: PageInfo[],
  activePage: number,
  rect: Selection
): CropTarget | null {
  if (!pages.length) return null;
  // A sub-pixel rectangle would round to a 1x1 crop, which is never what the
  // user meant; treat it as "no selection".
  if (!(rect.w >= 1) || !(rect.h >= 1)) return null;

  let bestIndex = -1;
  let bestOverlap = 0;
  for (let index = 0; index < pages.length; index += 1) {
    const page = pages[index];
    const overlap = Math.max(
      0,
      Math.min(rect.y + rect.h, page.y + page.height) - Math.max(rect.y, page.y)
    );
    if (overlap <= 0) continue;
    const better = overlap > bestOverlap;
    const tie = overlap === bestOverlap && index === activePage;
    if (better || tie) {
      bestOverlap = overlap;
      bestIndex = index;
    }
  }

  const pageIndex =
    bestIndex >= 0 ? bestIndex : Math.min(Math.max(activePage, 0), pages.length - 1);
  const page = pages[pageIndex];
  if (!page) return null;

  const localX = Math.max(0, rect.x);
  const localY = Math.max(0, rect.y - page.y);
  const x = Math.min(Math.round(localX), Math.max(0, page.width - 1));
  const y = Math.min(Math.round(localY), Math.max(0, page.height - 1));
  const w = Math.max(1, Math.min(Math.round(rect.w), page.width - x));
  const h = Math.max(1, Math.min(Math.round(rect.h), page.height - y));
  return { pageIndex, x, y, w, h };
}
