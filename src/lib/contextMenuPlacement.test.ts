import { describe, expect, it } from "vitest";
import { flipPlacement } from "./contextMenuPlacement";

const viewport = { viewportWidth: 1000, viewportHeight: 700 };
const menu = { width: 220, height: 180 };

describe("flipPlacement", () => {
  it("opens down-right from the cursor when there is room", () => {
    expect(flipPlacement({ x: 100, y: 100, ...menu, ...viewport })).toEqual({
      left: 100,
      top: 100,
    });
  });

  it("flips to the left of the cursor near the right edge", () => {
    expect(flipPlacement({ x: 900, y: 100, ...menu, ...viewport })).toEqual({
      left: 680,
      top: 100,
    });
  });

  it("flips above the cursor near the bottom edge", () => {
    expect(flipPlacement({ x: 100, y: 650, ...menu, ...viewport })).toEqual({
      left: 100,
      top: 470,
    });
  });

  it("flips both axes in the bottom-right corner", () => {
    expect(flipPlacement({ x: 950, y: 690, ...menu, ...viewport })).toEqual({
      left: 730,
      top: 510,
    });
  });

  it("clamps when the menu is larger than the viewport", () => {
    expect(
      flipPlacement({
        x: 30,
        y: 30,
        width: 220,
        height: 180,
        viewportWidth: 200,
        viewportHeight: 150,
      })
    ).toEqual({ left: 4, top: 4 });
  });

  it("never returns negative coordinates", () => {
    const placed = flipPlacement({
      x: 0,
      y: 0,
      ...menu,
      viewportWidth: 120,
      viewportHeight: 120,
    });
    expect(placed.left).toBeGreaterThanOrEqual(0);
    expect(placed.top).toBeGreaterThanOrEqual(0);
  });
});
