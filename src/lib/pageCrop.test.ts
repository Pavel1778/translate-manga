import { describe, expect, it } from "vitest";
import { cropTargetForRect, pagesIntersecting, pagesLostByCrop } from "./pageCrop";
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
    expect(cropTargetForRect(pages, 0, { x: -50, y: -40, w: 200, h: 300 })).toEqual({
      pageIndex: 0,
      x: 0,
      y: 0,
      w: 200,
      h: 300,
    });
  });

  it("clamps width and height to the page bounds", () => {
    // A tall rectangle spanning pages 0 and 1 belongs to page 1 (larger overlap);
    // its height is then clamped to page 1, not to the document.
    const target = cropTargetForRect(pages, 0, { x: 700, y: 700, w: 900, h: 900 });
    expect(target).toEqual({ pageIndex: 1, x: 700, y: 0, w: 100, h: 800 });
  });

  it("clamps a rectangle that overshoots the last page to that page", () => {
    const target = cropTargetForRect(pages, 0, { x: 700, y: 0, w: 900, h: 900 });
    expect(target).toEqual({ pageIndex: 0, x: 700, y: 0, w: 100, h: 800 });
  });

  it("prefers the page the rectangle overlaps most", () => {
    // 100 px of page 0, 700 px of page 1.
    expect(cropTargetForRect(pages, 0, { x: 0, y: 700, w: 800, h: 800 })?.pageIndex).toBe(1);
  });

  it("breaks an exact tie in favour of the active page", () => {
    // 100 px of page 0 and 100 px of page 1.
    expect(cropTargetForRect(pages, 1, { x: 0, y: 700, w: 800, h: 200 })?.pageIndex).toBe(1);
    expect(cropTargetForRect(pages, 0, { x: 0, y: 700, w: 800, h: 200 })?.pageIndex).toBe(0);
  });

  it("falls back to the active page and clamps when the rectangle misses every page", () => {
    const target = cropTargetForRect(pages, 2, { x: 10, y: 5000, w: 100, h: 100 });
    expect(target?.pageIndex).toBe(2);
    // y is clamped into page 2 rather than left far below it.
    expect(target).toEqual({ pageIndex: 2, x: 10, y: 799, w: 100, h: 1 });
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
});
