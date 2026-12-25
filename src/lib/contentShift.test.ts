import { describe, expect, it } from "vitest";
import {
  remapContentAfterRegionCrop,
  remapContentAfterVerticalCrop,
  remapRegionRect,
  remapVerticalSpan,
} from "./contentShift";
import type { Item, OcrRegion, TextItem, TranslationItem } from "../types";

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
