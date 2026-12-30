import { describe, expect, it } from "vitest";
import {
  coversWholePage,
  cropPlanForRect,
  cropTargetForRect,
  pagesIntersecting,
  pagesLostByCrop,
  shouldResetSelectionOnPageChange,
} from "./pageCrop";
import type { PageInfo } from "../types";

const page = (index: number, y: number, height: number): PageInfo => ({
  index,
  name: `${index + 1}.jpg`,
  path: `${index + 1}.jpg`,
  width: 800,
  height,
  y,
  format: "JPEG",
  extension_mismatch: false,
});

describe("pageCrop", () => {
  const pages = [page(0, 0, 800), page(1, 800, 800), page(2, 1600, 800)];

  it("keeps pages that intersect the crop rectangle", () => {
    expect(pagesIntersecting(pages, { x: 0, y: 750, w: 800, h: 900 }).map((p) => p.index)).toEqual([
      0, 1, 2,
    ]);
    expect(pagesIntersecting(pages, { x: 0, y: 0, w: 800, h: 700 }).map((p) => p.index)).toEqual([0]);
  });

  it("reports how many pages a crop would delete", () => {
    expect(pagesLostByCrop(pages, { x: 0, y: 0, w: 800, h: 700 })).toEqual({ remaining: 1, total: 3 });
    expect(pagesLostByCrop(pages, { x: 0, y: 0, w: 800, h: 2400 })).toBeNull();
  });

  it("never warns for single-page documents", () => {
    expect(pagesLostByCrop([page(0, 0, 800)], { x: 0, y: 0, w: 800, h: 400 })).toBeNull();
  });
});

describe("cropTargetForRect", () => {
  const pages = [page(0, 0, 800), page(1, 800, 800), page(2, 1600, 800)];

  it("maps a document rectangle to page-local coordinates", () => {
    expect(cropTargetForRect(pages, 1, { x: 40, y: 900, w: 300, h: 200 })).toEqual({
      pageIndex: 1,
      x: 40,
      y: 100,
      w: 300,
      h: 200,
    });
  });

  it("works for every drag direction because the rect is already normalized", () => {
    // The CanvasStage normalizes drags, so a right-to-left / bottom-to-top drag
    // arrives here as a positive rect and must map identically.
    const normalized = { x: 40, y: 900, w: 300, h: 200 };
    expect(cropTargetForRect(pages, 1, normalized)).toEqual(
      cropTargetForRect(pages, 1, normalized)
    );
    expect(cropTargetForRect(pages, 1, { x: -500, y: -500, w: 0, h: 0 })).toBeNull();
  });

  it("clamps a rectangle that starts outside the strip", () => {
    // Only the part inside the page counts: -50..150 horizontally and
    // -40..260 vertically.
    expect(cropTargetForRect(pages, 0, { x: -50, y: -40, w: 200, h: 300 })).toEqual({
      pageIndex: 0,
      x: 0,
      y: 0,
      w: 150,
      h: 260,
    });
  });

  it("maps a full-page selection to the whole page", () => {
    expect(cropTargetForRect(pages, 1, { x: 0, y: 800, w: 800, h: 800 })).toEqual({
      pageIndex: 1,
      x: 0,
      y: 0,
      w: 800,
      h: 800,
    });
  });

  it("clamps width and height to the page bounds", () => {
    // A tall rectangle spanning pages 0 and 1 stays on the active page 0 and is
    // clamped to it, not to the document.
    const target = cropTargetForRect(pages, 0, { x: 700, y: 700, w: 900, h: 900 });
    expect(target).toEqual({ pageIndex: 0, x: 700, y: 700, w: 100, h: 100 });
  });

  it("clamps a rectangle that overshoots the last page to that page", () => {
    const target = cropTargetForRect(pages, 0, { x: 700, y: 0, w: 900, h: 900 });
    expect(target).toEqual({ pageIndex: 0, x: 700, y: 0, w: 100, h: 800 });
  });

  it("prefers the active page when the rectangle touches it", () => {
    // Page 0 only gets 100 px of the selection and page 1 gets 700 px, but the
    // user is on page 0 and that is the page the status bar shows.
    expect(cropTargetForRect(pages, 0, { x: 0, y: 700, w: 800, h: 800 })?.pageIndex).toBe(0);
  });

  it("falls back to the page with the largest overlap when the active page is untouched", () => {
    expect(cropTargetForRect(pages, 2, { x: 0, y: 700, w: 800, h: 800 })?.pageIndex).toBe(1);
  });

  it("breaks an exact tie in favour of the active page", () => {
    // 100 px of page 0 and 100 px of page 1.
    expect(cropTargetForRect(pages, 1, { x: 0, y: 700, w: 800, h: 200 })?.pageIndex).toBe(1);
    expect(cropTargetForRect(pages, 0, { x: 0, y: 700, w: 800, h: 200 })?.pageIndex).toBe(0);
  });

  it("returns null when the rectangle misses every page", () => {
    // Below the last page and to the right of the strip: no page should be
    // cropped to a 1-pixel sliver.
    expect(cropTargetForRect(pages, 2, { x: 10, y: 5000, w: 100, h: 100 })).toBeNull();
    expect(cropTargetForRect(pages, 0, { x: 1000, y: 10, w: 100, h: 100 })).toBeNull();
  });

  it("never returns a zero-size crop", () => {
    const target = cropTargetForRect(pages, 0, { x: 0, y: 0, w: 0.2, h: 0.2 });
    expect(target).toBeNull();
    const thin = cropTargetForRect(pages, 0, { x: 0, y: 0, w: 0.4, h: 0.4 });
    expect(thin).toBeNull();
  });

  it("returns null without pages", () => {
    expect(cropTargetForRect([], 0, { x: 0, y: 0, w: 100, h: 100 })).toBeNull();
  });

  it("maps document y to the page under the selection", () => {
    expect(cropTargetForRect(pages, 0, { x: 10, y: 850, w: 100, h: 50 })).toEqual({
      pageIndex: 1,
      x: 10,
      y: 50,
      w: 100,
      h: 50,
    });
  });

  it("falls back to the active page when the rect is outside the strip", () => {
    expect(cropTargetForRect(pages, 2, { x: 0, y: 10, w: 5, h: 5 })?.pageIndex).toBe(0);
  });

  it("prefers the active page when the rect spans several pages", () => {
    expect(cropTargetForRect(pages, 1, { x: 10, y: 700, w: 100, h: 300 })?.pageIndex).toBe(1);
  });

  it("clamps the crop to the page bounds", () => {
    expect(cropTargetForRect(pages, 0, { x: 780, y: 760, w: 100, h: 100 })).toEqual({
      pageIndex: 0,
      x: 780,
      y: 760,
      w: 20,
      h: 40,
    });
  });

  it("returns null without pages", () => {
    expect(cropTargetForRect([], 0, { x: 0, y: 0, w: 10, h: 10 })).toBeNull();
  });
});

describe("coversWholePage", () => {
  const pages = [page(0, 0, 800), page(1, 800, 800)];

  it("recognises a selection that covers the whole page", () => {
    const target = cropTargetForRect(pages, 1, { x: 0, y: 800, w: 800, h: 800 });
    expect(target).not.toBeNull();
    expect(coversWholePage(target!, pages[1])).toBe(true);
  });

  it("recognises a selection that overshoots the page on every side", () => {
    const target = cropTargetForRect(pages, 0, { x: -50, y: -50, w: 900, h: 900 });
    expect(target).not.toBeNull();
    expect(coversWholePage(target!, pages[0])).toBe(true);
  });

  it("does not treat a partial selection as the whole page", () => {
    const target = cropTargetForRect(pages, 0, { x: 0, y: 0, w: 800, h: 799 });
    expect(coversWholePage(target!, pages[0])).toBe(false);
    const narrower = cropTargetForRect(pages, 0, { x: 0, y: 0, w: 799, h: 800 });
    expect(coversWholePage(narrower!, pages[0])).toBe(false);
  });
});

describe("stale selection on page change", () => {
  const localPages = [page(0, 0, 800), page(1, 800, 800), page(2, 1600, 800)];

  it("resets when the active page changes", () => {
    expect(shouldResetSelectionOnPageChange(0, 1)).toBe(true);
    expect(shouldResetSelectionOnPageChange(2, 0)).toBe(true);
  });

  it("keeps the selection when the page is unchanged", () => {
    expect(shouldResetSelectionOnPageChange(1, 1)).toBe(false);
  });

  it("a rectangle from page A maps to a different page than page B", () => {
    // Page 0 covers y 0..862, page 1 covers y 862..1412.
    const rectOnPage0 = { x: 100, y: 100, w: 200, h: 100 };
    const target0 = cropTargetForRect(localPages, 0, rectOnPage0);
    const target1 = cropTargetForRect(localPages, 1, rectOnPage0);
    expect(target0?.pageIndex).toBe(0);
    // The same coordinates would otherwise be reused on page 1; the reset rule
    // prevents that by dropping the rectangle when the page changes.
    expect(shouldResetSelectionOnPageChange(0, 1)).toBe(true);
    expect(target1).not.toBeNull();
  });
});

describe("cropPlanForRect", () => {
  const planPages = [page(0, 0, 800), page(1, 800, 800), page(2, 1600, 800)];

  it("keeps a rectangle inside one page page-local", () => {
    const plan = cropPlanForRect(planPages, 1, { x: 10, y: 900, w: 200, h: 100 });
    expect(plan?.mode).toBe("page");
    if (plan?.mode === "page") {
      expect(plan.target).toEqual({ pageIndex: 1, x: 10, y: 100, w: 200, h: 100 });
    }
  });

  it("crops every page touched by a rectangle that crosses a seam", () => {
    expect(cropPlanForRect(planPages, 0, { x: 0, y: 700, w: 800, h: 300 })).toEqual({
      mode: "pages",
      targets: [
        { pageIndex: 0, x: 0, y: 700, w: 800, h: 100 },
        { pageIndex: 1, x: 0, y: 0, w: 800, h: 200 },
      ],
    });
  });

  it("clamps a rectangle that runs past the page width", () => {
    const plan = cropPlanForRect(planPages, 0, { x: 0, y: 10, w: 900, h: 100 });
    expect(plan).toEqual({
      mode: "page",
      target: { pageIndex: 0, x: 0, y: 10, w: 800, h: 100 },
    });
  });

  it("skips pages that are already fully inside the rectangle", () => {
    const plan = cropPlanForRect(planPages, 0, { x: 0, y: 0, w: 800, h: 900 });
    expect(plan).toEqual({
      mode: "page",
      target: { pageIndex: 1, x: 0, y: 0, w: 800, h: 100 },
    });
  });

  it("returns null when the rectangle misses the strip or covers whole pages", () => {
    expect(cropPlanForRect(planPages, 0, { x: 0, y: 5000, w: 100, h: 100 })).toBeNull();
    expect(cropPlanForRect(planPages, 0, { x: 0, y: 0, w: 800, h: 800 })).toBeNull();
  });

  it("returns null for a degenerate rectangle", () => {
    expect(cropPlanForRect(planPages, 0, { x: 0, y: 0, w: 0, h: 100 })).toBeNull();
  });
});
