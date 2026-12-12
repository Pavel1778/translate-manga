import { describe, expect, it } from "vitest";
import {
  deleteOcrRegion,
  moveOcrRegion,
  regionPageRect,
  upsertOcrRegion,
  type OcrRegionDraft,
} from "./ocrRegions";
import type { OcrRegion } from "../types";

const draft = (patch: Partial<OcrRegionDraft> = {}): OcrRegionDraft => ({
  pageIndex: 0,
  x: 10,
  y: 20,
  w: 100,
  h: 50,
  text: "first",
  confidence: 90,
  language: "chi_sim",
  ...patch,
});

const existing = (patch: Partial<OcrRegion> = {}): OcrRegion => ({
  id: "ocr-0-0",
  pageIndex: 0,
  x: 10,
  y: 20,
  w: 100,
  h: 50,
  text: "old",
  confidence: 50,
  language: "chi_sim",
  order: 0,
  ...patch,
});

describe("upsertOcrRegion", () => {
  it("appends a new region with the next order", () => {
    const result = upsertOcrRegion([existing()], draft({ x: 300, text: "new" }), "new-id");
    expect(result).toHaveLength(2);
    expect(result[1]).toMatchObject({
      id: "new-id",
      text: "new",
      order: 1,
    });
  });

  it("updates the region covering the same rectangle instead of duplicating it", () => {
    const result = upsertOcrRegion(
      [existing()],
      draft({ text: "corrected", confidence: 95 }),
      "ignored-id"
    );
    expect(result).toHaveLength(1);
    expect(result[0]).toMatchObject({
      id: "ocr-0-0",
      text: "corrected",
      confidence: 95,
      order: 0,
    });
  });

  it("treats a slightly moved box within tolerance as the same region", () => {
    const result = upsertOcrRegion([existing()], draft({ x: 12, y: 22 }), "ignored");
    expect(result).toHaveLength(1);
  });

  it("keeps regions on another page separate", () => {
    const result = upsertOcrRegion([existing()], draft({ pageIndex: 1 }), "page-1");
    expect(result).toHaveLength(2);
    expect(result[1].pageIndex).toBe(1);
  });
});

describe("regionPageRect", () => {
  it("subtracts the page offset from a global region", () => {
    expect(
      regionPageRect({ x: 40, y: 900, w: 300, h: 200 }, 800)
    ).toEqual({ x: 40, y: 100, w: 300, h: 200 });
  });

  it("clamps a region that starts above the page", () => {
    expect(
      regionPageRect({ x: 10, y: 50, w: 100, h: 40 }, 200)
    ).toEqual({ x: 10, y: 0, w: 100, h: 40 });
  });
});

describe("moveOcrRegion", () => {
  it("moves the target region and leaves the others untouched", () => {
    const other = existing({ id: "other", x: 400 });
    const result = moveOcrRegion([existing(), other], "ocr-0-0", 50, 300, 120, 60, {
      y: 200,
      width: 800,
      height: 1000,
    });
    expect(result[0]).toMatchObject({ x: 50, y: 300, w: 120, h: 60 });
    expect(result[1]).toEqual(other);
  });

  it("clamps to page bounds and keeps a minimum size", () => {
    const result = moveOcrRegion([existing()], "ocr-0-0", 900, 100, 5000, 2, {
      y: 500,
      width: 800,
      height: 400,
    });
    expect(result[0]).toMatchObject({ x: 0, y: 500, w: 800, h: 8 });
  });

  it("does not mutate the input array", () => {
    const regions = [existing()];
    moveOcrRegion(regions, "ocr-0-0", 1, 2, 30, 40);
    expect(regions[0]).toMatchObject({ x: 10, y: 20, w: 100, h: 50 });
  });
});

describe("deleteOcrRegion", () => {
  it("removes only the requested region", () => {
    const result = deleteOcrRegion([existing(), existing({ id: "b" })], "ocr-0-0");
    expect(result).toHaveLength(1);
    expect(result[0].id).toBe("b");
  });

  it("is a no-op for an unknown id", () => {
    const regions = [existing()];
    expect(deleteOcrRegion(regions, "missing")).toHaveLength(1);
  });
});
