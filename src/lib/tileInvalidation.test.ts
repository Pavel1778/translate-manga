import { describe, expect, it } from "vitest";
import { tilesToInvalidate } from "./tileInvalidation";

describe("tilesToInvalidate", () => {
  it("returns the patch rectangle for a local edit", () => {
    expect(tilesToInvalidate([10, 20, 30, 40])).toEqual({
      x: 10,
      y: 20,
      w: 30,
      h: 40,
    });
  });

  it("returns null (invalidate everything) for a whole-image entry", () => {
    // clean_regions pushes a Replace entry, whose history_rect is null.
    expect(tilesToInvalidate(null)).toBeNull();
  });

  it("treats a degenerate rectangle as a whole-image invalidation", () => {
    // A zero-area patch would drop no tiles and leave the edit invisible.
    expect(tilesToInvalidate([5, 5, 0, 40])).toBeNull();
    expect(tilesToInvalidate([5, 5, 30, 0])).toBeNull();
  });

  it("keeps a one-pixel patch (a single tapped pixel)", () => {
    expect(tilesToInvalidate([7, 8, 1, 1])).toEqual({ x: 7, y: 8, w: 1, h: 1 });
  });
});
