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
  | { mode: "pages"; targets: CropTarget[] };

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

/** Page-local intersection of a document rectangle with one page. */
function pageCropTarget(page: PageInfo, pageIndex: number, rect: Selection): CropTarget | null {
  const left = Math.max(rect.x, 0);
  const top = Math.max(rect.y, page.y);
  const right = Math.min(rect.x + rect.w, page.width);
  const bottom = Math.min(rect.y + rect.h, page.y + page.height);
  if (right - left < 1 || bottom - top < 1) return null;
  const x = Math.min(Math.round(left), Math.max(0, page.width - 1));
  const y = Math.min(Math.round(top - page.y), Math.max(0, page.height - 1));
  const w = Math.max(1, Math.min(Math.round(right - left), page.width - x));
  const h = Math.max(1, Math.min(Math.round(bottom - top), page.height - y));
  return { pageIndex, x, y, w, h };
}

/**
 * Decides how to apply a document-space crop.
 *
 * Every intersected page is cropped to its own intersection with the rectangle;
 * the rest of the chapter survives. Pages fully inside the rectangle need no
 * operation. A rectangle that spans several pages therefore trims the partial
 * pages on its edges instead of collapsing the whole strip (that destructive
 * mode is the explicit "Обрезать ленту" button).
 */
export function cropPlanForRect(
  pages: PageInfo[],
  _activePage: number,
  rect: Selection
): CropPlan | null {
  if (!pages.length) return null;
  if (!(rect.w >= 1) || !(rect.h >= 1)) return null;

  const targets: CropTarget[] = [];
  pages.forEach((page, index) => {
    const target = pageCropTarget(page, index, rect);
    if (!target || coversWholePage(target, page)) return;
    targets.push(target);
  });
  if (!targets.length) return null;
  if (targets.length === 1) return { mode: "page", target: targets[0] };
  return { mode: "pages", targets };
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
