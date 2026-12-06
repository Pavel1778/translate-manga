import { describe, expect, it } from "vitest";
import { pagesIntersecting, pagesLostByCrop } from "./pageCrop";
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
