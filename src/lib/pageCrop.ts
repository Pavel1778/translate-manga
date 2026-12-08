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

/** Maps a document-space rectangle to page-local crop coordinates. */
export function cropTargetForRect(
  pages: PageInfo[],
  activePage: number,
  rect: Selection
): CropTarget | null {
  if (!pages.length) return null;
  const overlaps = pages
    .map((page, index) => ({
      index,
      overlap: Math.max(
        0,
        Math.min(rect.y + rect.h, page.y + page.height) - Math.max(rect.y, page.y)
      ),
    }))
    .filter((entry) => entry.overlap > 0);
  // Prefer the page the user is working on; otherwise the page covered most.
  const chosen =
    overlaps.find((entry) => entry.index === activePage) ??
    overlaps.sort((left, right) => right.overlap - left.overlap)[0];
  const pageIndex = chosen
    ? chosen.index
    : Math.min(Math.max(activePage, 0), pages.length - 1);
  const page = pages[pageIndex];
  if (!page) return null;
  const x = Math.min(Math.max(0, Math.round(rect.x)), Math.max(0, page.width - 1));
  const y = Math.min(Math.max(0, Math.round(rect.y - page.y)), Math.max(0, page.height - 1));
  return {
    pageIndex,
    x,
    y,
    w: Math.max(1, Math.min(Math.round(rect.w), page.width - x)),
    h: Math.max(1, Math.min(Math.round(rect.h), page.height - y)),
  };
}
