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

export type CropPlan =
  | { mode: "page"; target: CropTarget }
  | { mode: "strip"; rect: { x: number; y: number; w: number; h: number } };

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

  // The page the user is looking at wins whenever the rectangle touches it: the
  // status bar and the properties panel both say "this page", so cropping a
  // different one would be surprising. Otherwise fall back to the page the
  // rectangle overlaps most.
  const overlapOf = (index: number) => {
    const page = pages[index];
    return Math.max(
      0,
      Math.min(rect.y + rect.h, page.y + page.height) - Math.max(rect.y, page.y)
    );
  };
  let bestIndex = -1;
  if (activePage >= 0 && activePage < pages.length && overlapOf(activePage) > 0) {
    bestIndex = activePage;
  } else {
    let bestOverlap = 0;
    for (let index = 0; index < pages.length; index += 1) {
      const overlap = overlapOf(index);
      if (overlap > bestOverlap) {
        bestOverlap = overlap;
        bestIndex = index;
      }
    }
  }

  const pageIndex =
    bestIndex >= 0 ? bestIndex : Math.min(Math.max(activePage, 0), pages.length - 1);
  const page = pages[pageIndex];
  if (!page) return null;

  // Pages are stored left-aligned at x = 0. Use the intersection of the
  // selection and the page, not the raw rectangle size: a drag that starts left
  // of or above the page must not keep pixels the user never selected.
  const pageLeft = 0;
  const pageTop = page.y;
  const left = Math.max(rect.x, pageLeft);
  const top = Math.max(rect.y, pageTop);
  const right = Math.min(rect.x + rect.w, pageLeft + page.width);
  const bottom = Math.min(rect.y + rect.h, pageTop + page.height);
  if (right <= left || bottom <= top) {
    // The rectangle misses every page (e.g. coordinates typed outside the
    // strip). A 1-pixel crop of an unrelated page is never the intent.
    return null;
  }

  const x = Math.min(Math.round(left - pageLeft), Math.max(0, page.width - 1));
  const y = Math.min(Math.round(top - pageTop), Math.max(0, page.height - 1));
  const w = Math.max(1, Math.min(Math.round(right - pageLeft), page.width) - x);
  const h = Math.max(1, Math.min(Math.round(bottom - pageTop), page.height) - y);
  return { pageIndex, x, y, w, h };
}

/**
 * Decides how to apply a document-space crop.
 *
 * A rectangle that stays inside one page is applied page-locally so the rest of
 * the chapter survives. A rectangle that crosses a page seam (or runs past the
 * page into the strip margin) is applied to the whole strip: the user asked to
 * crop that area, so everything outside it goes. This is what removes the old
 * "only one page" limit.
 */
export function cropPlanForRect(
  pages: PageInfo[],
  activePage: number,
  rect: Selection
): CropPlan | null {
  if (!pages.length) return null;
  if (!(rect.w >= 1) || !(rect.h >= 1)) return null;
  const hits = pagesIntersecting(pages, rect);
  if (!hits.length) return null;

  if (hits.length === 1) {
    const page = hits[0];
    const insideOnePage =
      rect.x >= 0 &&
      rect.y >= page.y &&
      rect.x + rect.w <= page.width + 0.5 &&
      rect.y + rect.h <= page.y + page.height + 0.5;
    if (insideOnePage) {
      const target = cropTargetForRect(pages, activePage, rect);
      if (target) return { mode: "page", target };
    }
  }

  const docWidth = Math.max(...pages.map((page) => page.width));
  const docHeight = Math.max(...pages.map((page) => page.y + page.height));
  const x = Math.max(0, Math.min(Math.round(rect.x), docWidth - 1));
  const y = Math.max(0, Math.min(Math.round(rect.y), docHeight - 1));
  const w = Math.max(1, Math.min(Math.round(rect.w), docWidth - x));
  const h = Math.max(1, Math.min(Math.round(rect.h), docHeight - y));
  return { mode: "strip", rect: { x, y, w, h } };
}

/**
 * True when the page-local crop target covers the entire page. The delete-crop
 * mode uses this to turn "delete the whole page" into a real page deletion
 * instead of calling the region delete with an impossible band height.
 */
export function coversWholePage(target: CropTarget, page: PageInfo): boolean {
  return (
    target.x === 0 &&
    target.y === 0 &&
    target.w >= page.width &&
    target.h >= page.height
  );
}

/**
 * A crop/OCR rectangle is page-local. Once the active page changes, any
 * rectangle drawn for the previous page is stale and must not be applied to the
 * new one. Returns true when the editor should drop the current selection.
 */
export function shouldResetSelectionOnPageChange(
  previousPage: number,
  nextPage: number
): boolean {
  return previousPage !== nextPage;
}
