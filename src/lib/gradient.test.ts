import { describe, expect, it } from "vitest";
import {
  DEFAULT_GRADIENT,
  gradientColorStops,
  gradientPoints,
  gradientColorAt,
  sanitizeGradient,
} from "./gradient";

describe("gradient geometry", () => {
  it("runs left-to-right at 0 degrees", () => {
    const { start, end } = gradientPoints(0, 100, 40);
    expect(start).toEqual({ x: 0, y: 20 });
    expect(end).toEqual({ x: 100, y: 20 });
  });

  it("runs top-to-bottom at 90 degrees", () => {
    const { start, end } = gradientPoints(90, 100, 40);
    expect(start.x).toBeCloseTo(50);
    expect(start.y).toBeCloseTo(0);
    expect(end.x).toBeCloseTo(50);
    expect(end.y).toBeCloseTo(40);
  });

  it("spans the box corner to corner at 45 degrees", () => {
    const { start, end } = gradientPoints(45, 100, 100);
    expect(start.x).toBeLessThan(end.x);
    expect(start.y).toBeLessThan(end.y);
    // Horizontal and vertical extents both cover the box; the ramp length is
    // the diagonal (sqrt(2) * 100).
    expect(end.x - start.x).toBeCloseTo(100);
    expect(end.y - start.y).toBeCloseTo(100);
    expect(Math.hypot(end.x - start.x, end.y - start.y)).toBeCloseTo(Math.SQRT2 * 100);
  });
});

describe("gradient stops", () => {
  it("flattens stops for Konva and clamps offsets", () => {
    expect(
      gradientColorStops({
        angle: 0,
        stops: [
          { offset: 2, color: "#000000" },
          { offset: -1, color: "#ffffff" },
        ],
      })
    ).toEqual([0, "#ffffff", 1, "#000000"]);
  });

  it("duplicates a single stop so the ramp is flat", () => {
    expect(gradientColorStops({ angle: 0, stops: [{ offset: 0.5, color: "#123456" }] })).toEqual([
      0,
      "#123456",
      1,
      "#123456",
    ]);
  });

  it("keeps the default gradient usable", () => {
    expect(gradientColorStops(DEFAULT_GRADIENT).length).toBe(4);
  });
});

describe("gradient sanitising", () => {
  it("rejects garbage from hand-edited projects", () => {
    expect(sanitizeGradient(null)).toBeNull();
    expect(sanitizeGradient({ stops: [] })).toBeNull();
    expect(sanitizeGradient({ stops: [{ offset: "x", color: "#fff" }] })).toBeNull();
  });

  it("keeps valid stops and defaults the angle", () => {
    const gradient = sanitizeGradient({
      stops: [{ offset: 0.25, color: "#ff0000" }],
    });
    expect(gradient).toEqual({ stops: [{ offset: 0.25, color: "#ff0000" }], angle: 90 });
  });
});

describe("gradient sampling", () => {
  it("returns the end colours at the ends of a horizontal ramp", () => {
    const gradient = {
      angle: 0,
      stops: [
        { offset: 0, color: "#ff0000" },
        { offset: 1, color: "#0000ff" },
      ],
    };
    expect(gradientColorAt(gradient, 0, 10, 100, 20)).toBe("#ff0000");
    expect(gradientColorAt(gradient, 100, 10, 100, 20)).toBe("#0000ff");
    expect(gradientColorAt(gradient, 50, 10, 100, 20)).toBe("#800080");
  });

  it("interpolates between arbitrary stops", () => {
    const gradient = {
      angle: 90,
      stops: [
        { offset: 0, color: "#000000" },
        { offset: 0.5, color: "#00ff00" },
        { offset: 1, color: "#ffffff" },
      ],
    };
    expect(gradientColorAt(gradient, 0, 0, 10, 100)).toBe("#000000");
    expect(gradientColorAt(gradient, 0, 50, 10, 100)).toBe("#00ff00");
    expect(gradientColorAt(gradient, 0, 100, 10, 100)).toBe("#ffffff");
  });
});
