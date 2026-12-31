import { describe, expect, it } from "vitest";
import {
  remapContentAfterBandDelete,
  remapContentAfterMerge,
  remapContentAfterPageBandDelete,
  remapContentAfterPageCrop,
  remapContentAfterPageDelete,
  remapContentAfterPageMove,
  remapContentAfterRegionCrop,
  remapContentAfterResize,
  remapContentAfterSplit,
  remapContentAfterSplitLine,
  remapContentAfterTransform,
  remapContentAfterVerticalCrop,
  remapRegionRect,
  remapVerticalSpan,
} from "./contentShift";
import type { Item, OcrRegion, PageInfo, TextItem, TranslationItem } from "../types";

const text = (id: string, y: number, h: number): TextItem => ({
  id,
  kind: "text",
  x: 0,
  y,
  w: 100,
  h,
  rotation: 0,
  text: "hello",
  fontFamily: "DejaVu Sans",
  fontSize: 20,
  bold: false,
  italic: false,
  color: "#000000",
  strokeColor: "#ffffff",
  strokeWidth: 0,
  shadow: false,
  align: "left",
  lineSpacing: 1.1,
  bgColor: "#ffffff",
  bgAlpha: 0,
  layer: "text",
});

const region = (id: string, y: number, h: number): OcrRegion => ({
  id,
  pageIndex: 0,
  x: 0,
  y,
  w: 100,
  h,
  text: "text",
  confidence: 90,
  language: "eng",
  order: 0,
});

const translation = (id: string, regionId: string): TranslationItem => ({
  id,
  regionId,
  itemId: null,
  source: "a",
  target: "A",
  status: "translated",
  updatedAt: 1,
});

describe("remapVerticalSpan", () => {
  it("shifts content up after a top crop", () => {
    expect(remapVerticalSpan(120, 40, { top: 100, bottom: 0, oldHeight: 1000 })).toEqual({
      y: 20,
      h: 40,
    });
  });

  it("clips a block crossing the top edge", () => {
    expect(remapVerticalSpan(80, 40, { top: 100, bottom: 0, oldHeight: 1000 })).toEqual({
      y: 0,
      h: 20,
    });
  });

  it("drops a block fully above the top crop", () => {
    expect(remapVerticalSpan(10, 40, { top: 100, bottom: 0, oldHeight: 1000 })).toBeNull();
  });

  it("drops content below a bottom crop and clips a crossing block", () => {
    expect(remapVerticalSpan(880, 60, { top: 0, bottom: 100, oldHeight: 1000 })).toEqual({
      y: 880,
      h: 20,
    });
    expect(remapVerticalSpan(960, 30, { top: 0, bottom: 100, oldHeight: 1000 })).toBeNull();
  });

  it("shifts content below a removed band and drops content inside it", () => {
    expect(
      remapVerticalSpan(700, 100, {
        top: 0,
        bottom: 0,
        oldHeight: 1000,
        band: { y0: 300, y1: 400 },
      })
    ).toEqual({ y: 600, h: 100 });
    expect(
      remapVerticalSpan(320, 40, {
        top: 0,
        bottom: 0,
        oldHeight: 1000,
        band: { y0: 300, y1: 400 },
      })
    ).toBeNull();
  });
});

describe("remapContentAfterVerticalCrop", () => {
  it("moves blocks and regions and removes translations for deleted regions", () => {
    const items: Item[] = [text("a", 150, 50), text("b", 20, 30)];
    const regions = [region("r1", 150, 50), region("r2", 20, 30)];
    const translations = [translation("t1", "r1"), translation("t2", "r2")];
    const result = remapContentAfterVerticalCrop(items, regions, translations, {
      top: 100,
      bottom: 0,
      oldHeight: 1000,
    });
    expect(result.items.map((item) => [item.id, item.y, item.h])).toEqual([
      ["a", 50, 50],
    ]);
    expect(result.regions.map((entry) => [entry.id, entry.y, entry.h])).toEqual([
      ["r1", 50, 50],
    ]);
    expect(result.translations.map((entry) => entry.id)).toEqual(["t1"]);
    expect(result.removedItemIds).toEqual(["b"]);
    expect(result.removedRegionIds).toEqual(["r2"]);
  });

  it("keeps untouched arrays when nothing is removed", () => {
    const items: Item[] = [text("a", 200, 50)];
    const regions = [region("r1", 200, 50)];
    const translations = [translation("t1", "r1")];
    const result = remapContentAfterVerticalCrop(items, regions, translations, {
      top: 0,
      bottom: 0,
      oldHeight: 1000,
    });
    expect(result.items[0]).toBe(items[0]);
    expect(result.regions[0]).toBe(regions[0]);
    expect(result.translations[0]).toBe(translations[0]);
  });
});

describe("remapRegionRect", () => {
  it("shifts a rectangle fully inside the crop", () => {
    expect(remapRegionRect(150, 250, 40, 60, { x: 100, y: 200, w: 200, h: 300 })).toEqual({
      x: 50,
      y: 50,
      w: 40,
      h: 60,
    });
  });

  it("clips a rectangle crossing the crop edge", () => {
    expect(remapRegionRect(80, 180, 40, 60, { x: 100, y: 200, w: 200, h: 300 })).toEqual({
      x: 0,
      y: 0,
      w: 20,
      h: 40,
    });
  });

  it("drops a rectangle fully outside", () => {
    expect(remapRegionRect(0, 0, 40, 40, { x: 100, y: 200, w: 200, h: 300 })).toBeNull();
  });
});

describe("remapContentAfterRegionCrop", () => {
  const spec = { x: 100, y: 200, w: 400, h: 400 };

  it("shifts inside content, clips crossing content and drops outside content", () => {
    const inside = { ...text("inside", 250, 50), x: 120, w: 80 };
    const outside = { ...text("outside", 10, 30), x: 0, w: 80 };
    const crossing = { ...text("crossing", 180, 60), x: 80, w: 60 };
    const rInside = { ...region("r-inside", 250, 50), x: 120, w: 80 };
    const rOutside = { ...region("r-outside", 10, 30), x: 0, w: 80 };
    const result = remapContentAfterRegionCrop(
      [inside, outside, crossing],
      [rInside, rOutside],
      [translation("t-in", "r-inside"), translation("t-out", "r-outside")],
      spec
    );
    expect(result.items.map((item) => [item.id, item.x, item.y, item.w, item.h])).toEqual([
      ["inside", 20, 50, 80, 50],
      ["crossing", 0, 0, 40, 40],
    ]);
    expect(result.regions.map((entry) => [entry.id, entry.x, entry.y, entry.w, entry.h])).toEqual([
      ["r-inside", 20, 50, 80, 50],
    ]);
    expect(result.translations.map((entry) => entry.id)).toEqual(["t-in"]);
    expect(result.removedItemIds).toEqual(["outside"]);
    expect(result.removedRegionIds).toEqual(["r-outside"]);
  });

  it("keeps untouched arrays when the crop is the whole document", () => {
    const items: Item[] = [text("a", 200, 50)];
    const regions = [region("r1", 200, 50)];
    const translations = [translation("t1", "r1")];
    const result = remapContentAfterRegionCrop(items, regions, translations, {
      x: 0,
      y: 0,
      w: 1000,
      h: 1000,
    });
    expect(result.items[0]).toBe(items[0]);
    expect(result.regions[0]).toBe(regions[0]);
    expect(result.translations[0]).toBe(translations[0]);
  });
});

describe("remapContentAfterPageCrop", () => {
  const spec = {
    pageIndex: 0,
    pageTop: 0,
    pageHeight: 500,
    x: 50,
    y: 100,
    w: 300,
    h: 300,
  };

  it("shifts the cropped page, clips its edges and slides later pages up", () => {
    const inside = { ...text("inside", 150, 40), x: 60, w: 80 };
    const above = { ...text("above", 10, 40), x: 60, w: 80 };
    const crossing = { ...text("crossing", 80, 60), x: 60, w: 80 };
    const later = { ...text("later", 700, 50), x: 0, w: 100 };
    const rInside = { ...region("r-inside", 150, 40), x: 60, w: 80 };
    const rLater = { ...region("r-later", 700, 50), pageIndex: 1, x: 0, w: 100 };
    const result = remapContentAfterPageCrop(
      [inside, above, crossing, later],
      [rInside, rLater],
      [translation("t-in", "r-inside"), translation("t-later", "r-later")],
      spec
    );
    expect(result.items.map((item) => [item.id, item.x, item.y, item.w, item.h])).toEqual([
      ["inside", 10, 50, 80, 40],
      ["crossing", 10, 0, 80, 40],
      ["later", 0, 500, 100, 50],
    ]);
    expect(result.regions.map((entry) => [entry.id, entry.x, entry.y, entry.pageIndex])).toEqual([
      ["r-inside", 10, 50, 0],
      ["r-later", 0, 500, 1],
    ]);
    expect(result.translations.map((entry) => entry.id)).toEqual(["t-in", "t-later"]);
    expect(result.removedItemIds).toEqual(["above"]);
    expect(result.removedRegionIds).toEqual([]);
  });

  it("drops blocks and regions outside the crop with their translations", () => {
    const outside = { ...text("outside", 420, 40), x: 60, w: 80 };
    const rOutside = { ...region("r-outside", 420, 40), x: 60, w: 80 };
    const result = remapContentAfterPageCrop(
      [outside],
      [rOutside],
      [translation("t-out", "r-outside")],
      spec
    );
    expect(result.items).toEqual([]);
    expect(result.regions).toEqual([]);
    expect(result.translations).toEqual([]);
    expect(result.removedItemIds).toEqual(["outside"]);
    expect(result.removedRegionIds).toEqual(["r-outside"]);
  });
});

describe("remapContentAfterPageBandDelete", () => {
  const spec = {
    pageIndex: 0,
    pageTop: 0,
    pageHeight: 500,
    y: 200,
    h: 100,
  };

  it("keeps content above the band, drops the band and slides the rest up", () => {
    const above = text("above", 100, 50);
    const inside = text("inside", 220, 30);
    const crossing = text("crossing", 180, 40);
    const below = text("below", 350, 40);
    const later = text("later", 700, 50);
    const rBelow = region("r-below", 350, 40);
    const rLater = { ...region("r-later", 700, 50), pageIndex: 1 };
    const result = remapContentAfterPageBandDelete(
      [above, inside, crossing, below, later],
      [rBelow, rLater],
      [translation("t-below", "r-below"), translation("t-later", "r-later")],
      spec
    );
    expect(result.items.map((item) => [item.id, item.y])).toEqual([
      ["above", 100],
      ["below", 250],
      ["later", 600],
    ]);
    expect(result.regions.map((entry) => [entry.id, entry.y, entry.pageIndex])).toEqual([
      ["r-below", 250, 0],
      ["r-later", 600, 1],
    ]);
    expect(result.translations.map((entry) => entry.id)).toEqual(["t-below", "t-later"]);
    expect(result.removedItemIds).toEqual(["inside", "crossing"]);
    expect(result.removedRegionIds).toEqual([]);
  });

  it("drops a region inside the band with its translation", () => {
    const rInside = region("r-inside", 220, 30);
    const result = remapContentAfterPageBandDelete(
      [],
      [rInside],
      [translation("t-inside", "r-inside")],
      spec
    );
    expect(result.regions).toEqual([]);
    expect(result.translations).toEqual([]);
    expect(result.removedRegionIds).toEqual(["r-inside"]);
  });
});

describe("remapContentAfterPageDelete", () => {
  const spec = { pageIndex: 0, pageTop: 0, pageHeight: 500 };

  it("removes the deleted page content and renumbers later regions", () => {
    const gone = text("gone", 100, 50);
    const later = text("later", 700, 50);
    const rGone = region("r-gone", 100, 50);
    const rLater = { ...region("r-later", 700, 50), pageIndex: 1 };
    const result = remapContentAfterPageDelete(
      [gone, later],
      [rGone, rLater],
      [translation("t-gone", "r-gone"), translation("t-later", "r-later")],
      spec
    );
    expect(result.items.map((item) => [item.id, item.y])).toEqual([["later", 200]]);
    expect(result.regions.map((entry) => [entry.id, entry.y, entry.pageIndex])).toEqual([
      ["r-later", 200, 0],
    ]);
    expect(result.translations.map((entry) => entry.id)).toEqual(["t-later"]);
    expect(result.removedItemIds).toEqual(["gone"]);
    expect(result.removedRegionIds).toEqual(["r-gone"]);
  });
});

describe("remapContentAfterPageBandDelete full-height band", () => {
  it("falls back to page deletion semantics", () => {
    const later = text("later", 700, 50);
    const rLater = { ...region("r-later", 700, 50), pageIndex: 1 };
    const result = remapContentAfterPageBandDelete(
      [later],
      [rLater],
      [translation("t-later", "r-later")],
      { pageIndex: 0, pageTop: 0, pageHeight: 500, y: 0, h: 500 }
    );
    expect(result.items.map((item) => [item.id, item.y])).toEqual([["later", 200]]);
    expect(result.regions.map((entry) => [entry.id, entry.y, entry.pageIndex])).toEqual([
      ["r-later", 200, 0],
    ]);
  });
});

const page = (index: number, y: number, height: number, width = 100): PageInfo => ({
  index,
  name: `p${index}`,
  path: "",
  width,
  height,
  y,
  format: "png",
  extension_mismatch: false,
});

describe("remapContentAfterPageMove", () => {
  it("moves blocks and regions with their page", () => {
    const pages = [page(0, 0, 100), page(1, 100, 100), page(2, 200, 100)];
    const items: Item[] = [text("a", 10, 10), text("b", 110, 10), text("c", 210, 10)];
    const regions = [region("r0", 10, 10), { ...region("r1", 110, 10), pageIndex: 1 }, { ...region("r2", 210, 10), pageIndex: 2 }];
    const result = remapContentAfterPageMove(items, regions, [], { pages, from: 0, to: 2 });
    expect(result.items.map((item) => [item.id, item.y])).toEqual([
      ["a", 210],
      ["b", 10],
      ["c", 110],
    ]);
    expect(result.regions.map((entry) => [entry.id, entry.y, entry.pageIndex])).toEqual([
      ["r0", 210, 2],
      ["r1", 10, 0],
      ["r2", 110, 1],
    ]);
  });
});

describe("remapContentAfterSplit", () => {
  it("translates both halves of a horizontal split and later pages", () => {
    const pages = [page(0, 0, 100), page(1, 100, 100)];
    const items: Item[] = [text("top", 10, 10), text("bottom", 60, 10), text("later", 110, 10)];
    const regions = [region("r-top", 10, 10), region("r-bottom", 60, 10), { ...region("r-later", 110, 10), pageIndex: 1 }];
    const result = remapContentAfterSplit(items, regions, [], {
      pages,
      pageIndex: 0,
      axis: "horizontal",
      position: 40,
      gap: 5,
      docWidth: 100,
    });
    expect(result.items.map((item) => [item.id, item.y])).toEqual([
      ["top", 10],
      ["bottom", 65],
      ["later", 115],
    ]);
    expect(result.regions.map((entry) => [entry.id, entry.y, entry.pageIndex])).toEqual([
      ["r-top", 10, 0],
      ["r-bottom", 65, 1],
      ["r-later", 115, 2],
    ]);
  });

  it("adds the gap before the split group when earlier pages exist", () => {
    const pages = [page(0, 0, 100), page(1, 100, 100), page(2, 200, 100)];
    const items: Item[] = [text("a", 110, 10), text("b", 210, 10)];
    const result = remapContentAfterSplit(items, [], [], {
      pages,
      pageIndex: 1,
      axis: "horizontal",
      position: 40,
      gap: 5,
      docWidth: 100,
    });
    expect(result.items.map((item) => [item.id, item.y])).toEqual([
      ["a", 115],
      ["b", 220],
    ]);
  });

  it("clips blocks that cross the cut line to their half", () => {
    const pages = [page(0, 0, 100)];
    const horizontal = remapContentAfterSplit(
      [
        { ...text("first", 30, 18), x: 0, w: 10 },
        { ...text("second", 30, 20), x: 0, w: 10 },
      ],
      [],
      [],
      { pages, pageIndex: 0, axis: "horizontal", position: 40, gap: 0, docWidth: 100 }
    );
    expect(horizontal.items.map((item) => [item.id, item.y, item.h])).toEqual([
      ["first", 30, 10],
      ["second", 40, 10],
    ]);

    const vertical = remapContentAfterSplit(
      [
        { ...text("left", 0, 10), x: 40, w: 18 },
        { ...text("right", 0, 10), x: 40, w: 20 },
      ],
      [],
      [],
      { pages, pageIndex: 0, axis: "vertical", position: 50, gap: 0, docWidth: 100 }
    );
    expect(vertical.items.map((item) => [item.id, item.x, item.w])).toEqual([
      ["left", 80, 20],
      ["right", 0, 20],
    ]);
  });

  it("scales both halves of a vertical split", () => {
    const pages = [page(0, 0, 100), page(1, 100, 100)];
    const items: Item[] = [
      { ...text("left", 0, 10), x: 0, w: 10 },
      { ...text("right", 0, 10), x: 60, w: 10 },
      { ...text("later", 110, 10), x: 0, w: 10 },
    ];
    const regions = [
      { ...region("r-left", 0, 10), x: 0, w: 10 },
      { ...region("r-right", 0, 10), x: 60, w: 10 },
      { ...region("r-later", 110, 10), x: 0, w: 10, pageIndex: 1 },
    ];
    const result = remapContentAfterSplit(items, regions, [], {
      pages,
      pageIndex: 0,
      axis: "vertical",
      position: 50,
      gap: 0,
      docWidth: 100,
    });
    expect(result.items.map((item) => [item.id, item.x, item.y, item.w, item.h])).toEqual([
      ["left", 0, 0, 20, 20],
      ["right", 20, 200, 20, 20],
      ["later", 0, 410, 10, 10],
    ]);
    expect(result.regions.map((entry) => [entry.id, entry.x, entry.y, entry.pageIndex])).toEqual([
      ["r-left", 0, 0, 0],
      ["r-right", 20, 200, 1],
      ["r-later", 0, 410, 2],
    ]);
    expect((result.items[0] as TextItem).fontSize).toBe(40);
  });
});

describe("remapContentAfterSplitLine", () => {
  it("maps each side through its own bounds and scale", () => {
    const pages = [page(0, 0, 100), page(1, 100, 100)];
    const items: Item[] = [
      { ...text("left", 0, 10), x: 0, w: 10 },
      { ...text("right", 0, 10), x: 60, w: 10 },
      { ...text("later", 110, 10), x: 0, w: 10 },
    ];
    const result = remapContentAfterSplitLine(items, [], [], {
      pages,
      pageIndex: 0,
      x1: 50,
      y1: 0,
      x2: 50,
      y2: 100,
      gap: 0,
      docWidth: 100,
      firstBounds: { x: 0, y: 0, w: 50, h: 100 },
      secondBounds: { x: 50, y: 0, w: 50, h: 100 },
    });
    expect(result.items.map((item) => [item.id, item.x, item.y, item.w, item.h])).toEqual([
      ["left", 0, 0, 20, 20],
      ["right", 20, 200, 20, 20],
      ["later", 0, 410, 10, 10],
    ]);
  });
});

describe("remapContentAfterMerge", () => {
  it("stacks pages vertically and renumbers OCR regions", () => {
    const pages = [page(0, 0, 100), page(1, 100, 100), page(2, 200, 100), page(3, 300, 100)];
    const items: Item[] = [text("a", 110, 10), text("b", 210, 10), text("c", 310, 10)];
    const regions = [
      { ...region("r1", 110, 10), pageIndex: 1 },
      { ...region("r2", 210, 10), pageIndex: 2 },
      { ...region("r3", 310, 10), pageIndex: 3 },
    ];
    const result = remapContentAfterMerge(items, regions, [], {
      pages,
      indices: [1, 2],
      gap: 5,
      axis: "vertical",
      docWidth: 100,
    });
    expect(result.items.map((item) => [item.id, item.y])).toEqual([
      ["a", 110],
      ["b", 215],
      ["c", 315],
    ]);
    expect(result.regions.map((entry) => [entry.id, entry.y, entry.pageIndex])).toEqual([
      ["r1", 110, 1],
      ["r2", 215, 1],
      ["r3", 315, 2],
    ]);
  });

  it("places pages side by side and scales a horizontal merge", () => {
    const pages = [page(0, 0, 100), page(1, 100, 100), page(2, 200, 100)];
    const items: Item[] = [
      { ...text("a", 10, 10), x: 10, w: 10 },
      { ...text("b", 110, 10), x: 10, w: 10 },
      { ...text("c", 210, 10), x: 0, w: 10 },
    ];
    const regions = [
      { ...region("r0", 10, 10), x: 10, w: 10 },
      { ...region("r1", 110, 10), x: 10, w: 10, pageIndex: 1 },
      { ...region("r2", 210, 10), x: 0, w: 10, pageIndex: 2 },
    ];
    const result = remapContentAfterMerge(items, regions, [], {
      pages,
      indices: [0, 1],
      gap: 0,
      axis: "horizontal",
      docWidth: 100,
    });
    expect(result.items.map((item) => [item.id, item.x, item.y, item.w, item.h])).toEqual([
      ["a", 5, 5, 5, 5],
      ["b", 55, 5, 5, 5],
      ["c", 0, 60, 10, 10],
    ]);
    expect(result.regions.map((entry) => [entry.id, entry.x, entry.y, entry.pageIndex])).toEqual([
      ["r0", 5, 5, 0],
      ["r1", 55, 5, 0],
      ["r2", 0, 60, 1],
    ]);
  });
});

describe("remapContentAfterTransform", () => {
  it("rotates positions and scales font for 90 degrees", () => {
    const pages = [page(0, 0, 100), page(1, 100, 100)];
    const item = { ...text("a", 5, 10), x: 5, w: 10 };
    const later = { ...text("b", 110, 10), x: 0, w: 10 };
    const result = remapContentAfterTransform([item, later], [], [], {
      pages,
      pageIndex: 0,
      op: "rotate90",
      docWidth: 100,
    });
    expect(result.items.map((entry) => [entry.id, entry.x, entry.y, entry.w, entry.h, entry.rotation])).toEqual([
      ["a", 85, 5, 10, 10, 90],
      ["b", 0, 110, 10, 10, 0],
    ]);
  });

  it("mirrors positions for flips and 180 degrees", () => {
    const pages = [page(0, 0, 100)];
    const item = { ...text("a", 5, 10), x: 5, w: 10 };
    const flipH = remapContentAfterTransform([item], [], [], {
      pages,
      pageIndex: 0,
      op: "flip-h",
      docWidth: 100,
    });
    expect(flipH.items[0]).toMatchObject({ x: 85, y: 5 });
    const flipV = remapContentAfterTransform([item], [], [], {
      pages,
      pageIndex: 0,
      op: "flip-v",
      docWidth: 100,
    });
    expect(flipV.items[0]).toMatchObject({ x: 5, y: 85 });
    const rotate = remapContentAfterTransform([item], [], [], {
      pages,
      pageIndex: 0,
      op: "rotate180",
      docWidth: 100,
    });
    expect(rotate.items[0]).toMatchObject({ x: 85, y: 85 });
  });

  it("drops content outside the trim bbox and clips crossing blocks", () => {
    const pages = [page(0, 0, 100)];
    const outside = { ...text("outside", 25, 10), x: 80, w: 10 };
    const crossing = { ...text("crossing", 25, 10), x: 5, w: 10 };
    const regionOutside = { ...region("r-outside", 25, 10), x: 80, w: 10 };
    const regionCrossing = { ...region("r-crossing", 25, 10), x: 5, w: 10 };
    const result = remapContentAfterTransform(
      [outside, crossing],
      [regionOutside, regionCrossing],
      [translation("t-outside", "r-outside"), translation("t-crossing", "r-crossing")],
      {
        pages,
        pageIndex: 0,
        op: "trim",
        docWidth: 100,
        trimBounds: { x: 10, y: 20, w: 50, h: 60 },
      }
    );
    expect(result.items.map((entry) => [entry.id, entry.x, entry.y, entry.w, entry.h])).toEqual([
      ["crossing", 25, 5, 5, 10],
    ]);
    expect(result.regions.map((entry) => [entry.id, entry.x, entry.y, entry.w, entry.h])).toEqual([
      ["r-crossing", 25, 5, 5, 10],
    ]);
    expect(result.removedItemIds).toEqual(["outside"]);
    expect(result.removedRegionIds).toEqual(["r-outside"]);
    expect(result.translations.map((entry) => entry.id)).toEqual(["t-crossing"]);
  });

  it("uses the trim bbox and shifts later pages", () => {
    const pages = [page(0, 0, 100), page(1, 100, 100)];
    const item = { ...text("a", 25, 10), x: 25, w: 10 };
    const later = { ...text("b", 110, 10), x: 0, w: 10 };
    const result = remapContentAfterTransform([item, later], [], [], {
      pages,
      pageIndex: 0,
      op: "trim",
      docWidth: 100,
      trimBounds: { x: 10, y: 20, w: 50, h: 60 },
    });
    expect(result.items.map((entry) => [entry.id, entry.x, entry.y])).toEqual([
      ["a", 40, 5],
      ["b", 0, 70],
    ]);
  });
});

describe("remapContentAfterResize", () => {
  it("scales blocks, fonts and OCR regions", () => {
    const item = { ...text("a", 10, 10), x: 10, w: 10 };
    const regions = [{ ...region("r", 10, 10), x: 10, w: 10 }];
    const result = remapContentAfterResize([item], regions, [], {
      oldWidth: 100,
      oldHeight: 100,
      newWidth: 200,
      newHeight: 50,
    });
    expect(result.items[0]).toMatchObject({ x: 20, y: 5, w: 20, h: 5, fontSize: 10 });
    expect(result.regions[0]).toMatchObject({ x: 20, y: 5, w: 20, h: 5 });
  });
});

describe("remapContentAfterBandDelete", () => {
  it("splits pages, renumbers regions and drops content in the band", () => {
    const pages = [page(0, 0, 100), page(1, 100, 100), page(2, 200, 100)];
    const items: Item[] = [
      text("above", 10, 10),
      text("inside", 85, 10),
      text("below", 130, 10),
      text("later", 210, 10),
    ];
    const regions = [
      { ...region("r0", 10, 10), pageIndex: 0 },
      { ...region("r-band", 85, 10), pageIndex: 0 },
      { ...region("r1", 130, 10), pageIndex: 1 },
      { ...region("r2", 210, 10), pageIndex: 2 },
    ];
    const result = remapContentAfterBandDelete(items, regions, [translation("t-band", "r-band")], {
      pages,
      y0: 80,
      y1: 120,
    });
    expect(result.items.map((item) => [item.id, item.y])).toEqual([
      ["above", 10],
      ["below", 90],
      ["later", 170],
    ]);
    expect(result.regions.map((entry) => [entry.id, entry.y, entry.pageIndex])).toEqual([
      ["r0", 10, 0],
      ["r1", 90, 1],
      ["r2", 170, 2],
    ]);
    expect(result.removedItemIds).toEqual(["inside"]);
    expect(result.removedRegionIds).toEqual(["r-band"]);
    expect(result.translations).toEqual([]);
  });
});
