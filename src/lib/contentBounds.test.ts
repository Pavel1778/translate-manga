import { describe, expect, it } from "vitest";
import { contentBoundsFromThumbnail, splitLineBoundsFromThumbnail } from "./contentBounds";

function thumb(width: number, height: number, dark: Array<[number, number]>) {
  const data = new Uint8ClampedArray(width * height * 4).fill(255);
  for (const [x, y] of dark) {
    const offset = (y * width + x) * 4;
    data[offset] = 0;
    data[offset + 1] = 0;
    data[offset + 2] = 0;
  }
  return { width, height, data };
}

describe("contentBoundsFromThumbnail", () => {
  it("returns null for a blank page", () => {
    expect(contentBoundsFromThumbnail(thumb(10, 10, []), 100, 100)).toBeNull();
  });

  it("scales the ink bbox to page pixels with the trim margin", () => {
    const dark: Array<[number, number]> = [];
    for (let y = 3; y <= 5; y += 1) for (let x = 2; x <= 4; x += 1) dark.push([x, y]);
    expect(contentBoundsFromThumbnail(thumb(10, 10, dark), 100, 100)).toEqual({
      x: 18,
      y: 28,
      w: 34,
      h: 34,
    });
  });
});

describe("splitLineBoundsFromThumbnail", () => {
  it("separates ink by the same side rule as the backend", () => {
    const [first, second] = splitLineBoundsFromThumbnail(
      thumb(10, 10, [
        [1, 2],
        [8, 2],
      ]),
      { x1: 50, y1: 0, x2: 50, y2: 10 },
      100,
      100
    );
    expect(first).toEqual({ x: 8, y: 18, w: 14, h: 14 });
    expect(second).toEqual({ x: 78, y: 18, w: 14, h: 14 });
  });

  it("returns null for a side without ink", () => {
    const [first, second] = splitLineBoundsFromThumbnail(
      thumb(10, 10, [[1, 2]]),
      { x1: 50, y1: 0, x2: 50, y2: 10 },
      100,
      100
    );
    expect(first).not.toBeNull();
    expect(second).toBeNull();
  });
});
