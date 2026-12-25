import { describe, expect, it } from "vitest";
import { pageIndexAtViewportCenter } from "./pageViewport";

const pages = [
  { y: 0, height: 1000 },
  { y: 1000, height: 500 },
  { y: 1500, height: 1000 },
];

describe("pageIndexAtViewportCenter", () => {
  it("returns the page under the viewport centre", () => {
    expect(pageIndexAtViewportCenter(pages, 0, 800, 1)).toBe(0);
    expect(pageIndexAtViewportCenter(pages, 1000, 800, 1)).toBe(1);
    expect(pageIndexAtViewportCenter(pages, 2000, 800, 1)).toBe(2);
  });

  it("accounts for zoom", () => {
    expect(pageIndexAtViewportCenter(pages, 2000, 800, 2)).toBe(1);
  });

  it("clamps to the last page when the centre is below the strip", () => {
    expect(pageIndexAtViewportCenter(pages, 9999, 800, 1)).toBe(2);
  });

  it("returns null without pages or viewport", () => {
    expect(pageIndexAtViewportCenter([], 0, 800, 1)).toBeNull();
    expect(pageIndexAtViewportCenter(pages, 0, 0, 1)).toBeNull();
  });
});
