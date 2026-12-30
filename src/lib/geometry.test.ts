import { describe, expect, it } from "vitest";
import {
  clampRect,
  cropHandleAt,
  normalizeRect,
  pointInEllipse,
  pointInPolygon,
  pointInRect,
  rectIntersects,
  resizeRect,
} from "./geometry";

describe("geometry", () => {
  it("normalizes a rectangle from any drag direction", () => {
    expect(normalizeRect({ x: 50, y: 80 }, { x: 10, y: 20 })).toEqual({
      x: 10,
      y: 20,
      w: 40,
      h: 60,
    });
  });

  it("clamps a rectangle to the document", () => {
    expect(clampRect({ x: -10, y: -5, w: 200, h: 200 }, 100, 50)).toEqual({
      x: 0,
      y: 0,
      w: 100,
      h: 50,
    });
  });

  it("detects points inside rectangles and ellipses", () => {
    const rect = { x: 0, y: 0, w: 100, h: 50 };
    expect(pointInRect({ x: 50, y: 25 }, rect)).toBe(true);
    expect(pointInRect({ x: 150, y: 25 }, rect)).toBe(false);
    expect(pointInEllipse({ x: 50, y: 25 }, rect)).toBe(true);
    expect(pointInEllipse({ x: 2, y: 2 }, rect)).toBe(false);
  });

  it("detects points inside a polygon", () => {
    const triangle = [
      { x: 0, y: 0 },
      { x: 100, y: 0 },
      { x: 50, y: 100 },
    ];
    expect(pointInPolygon({ x: 50, y: 40 }, triangle)).toBe(true);
    expect(pointInPolygon({ x: 5, y: 90 }, triangle)).toBe(false);
  });

  it("detects intersecting rectangles", () => {
    expect(
      rectIntersects({ x: 0, y: 0, w: 10, h: 10 }, { x: 5, y: 5, w: 10, h: 10 })
    ).toBe(true);
    expect(
      rectIntersects({ x: 0, y: 0, w: 10, h: 10 }, { x: 20, y: 20, w: 10, h: 10 })
    ).toBe(false);
  });

  it("resizes from a corner and keeps a minimum size", () => {
    const rect = { x: 10, y: 10, w: 100, h: 100 };
    expect(resizeRect(rect, "se", { x: 200, y: 150 }, 8)).toEqual({
      x: 10,
      y: 10,
      w: 190,
      h: 140,
    });
    expect(resizeRect(rect, "se", { x: -100, y: -100 }, 8)).toEqual({
      x: 10,
      y: 10,
      w: 8,
      h: 8,
    });
  });

  it("expands from west and north handles instead of collapsing", () => {
    const rect = { x: 50, y: 50, w: 100, h: 100 };
    expect(resizeRect(rect, "w", { x: 20, y: 0 }, 8)).toEqual({
      x: 20,
      y: 50,
      w: 130,
      h: 100,
    });
    expect(resizeRect(rect, "n", { x: 0, y: 10 }, 8)).toEqual({
      x: 50,
      y: 10,
      w: 100,
      h: 140,
    });
    expect(resizeRect(rect, "nw", { x: 20, y: 10 }, 8)).toEqual({
      x: 20,
      y: 10,
      w: 130,
      h: 140,
    });
    expect(resizeRect(rect, "w", { x: 149, y: 0 }, 8)).toEqual({
      x: 142,
      y: 50,
      w: 8,
      h: 100,
    });
    expect(resizeRect(rect, "n", { x: 0, y: 149 }, 8)).toEqual({
      x: 50,
      y: 142,
      w: 100,
      h: 8,
    });
  });

  it("keeps the requested aspect ratio while resizing", () => {
    const rect = { x: 0, y: 0, w: 100, h: 100 };
    const resized = resizeRect(rect, "e", { x: 200, y: 0 }, 8, 2);
    expect(resized.w).toBe(200);
    expect(resized.h).toBe(100);
  });

  it("finds crop handles near the edges", () => {
    const rect = { x: 10, y: 10, w: 100, h: 80 };
    expect(cropHandleAt({ x: 10, y: 10 }, rect, 5)).toBe("nw");
    expect(cropHandleAt({ x: 110, y: 90 }, rect, 5)).toBe("se");
    expect(cropHandleAt({ x: 60, y: 10 }, rect, 5)).toBe("n");
    expect(cropHandleAt({ x: 60, y: 50 }, rect, 5)).toBeNull();
    expect(cropHandleAt({ x: 300, y: 300 }, rect, 5)).toBeNull();
  });
});
