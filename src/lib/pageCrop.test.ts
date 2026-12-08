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
