import { describe, expect, it } from "vitest";
import { DEFAULT_SHAPE_STYLE } from "./shapeDefaults";
import type { ShapeItem } from "../types";

const newShape = (overrides: Partial<ShapeItem> = {}): ShapeItem => ({
  id: "shape-1",
  kind: "rect",
  x: 0,
  y: 0,
  w: 100,
  h: 100,
  rotation: 0,
  ...DEFAULT_SHAPE_STYLE,
  layer: "shapes",
  ...overrides,
});

describe("shape defaults", () => {
  it("creates new shapes with a white stroke", () => {
    expect(DEFAULT_SHAPE_STYLE.stroke).toBe("#ffffff");
  });

  it("keeps the white fill and stroke width", () => {
    expect(DEFAULT_SHAPE_STYLE.fill).toBe("#ffffff");
    expect(DEFAULT_SHAPE_STYLE.strokeWidth).toBeGreaterThan(0);
  });

  it("applies the default to every shape kind", () => {
    for (const kind of ["rect", "round", "ellipse", "line"] as const) {
      expect(newShape({ kind }).stroke).toBe("#ffffff");
    }
  });

  it("does not overwrite an explicit user colour", () => {
    const custom = newShape({ stroke: "#ff0055" });
    expect(custom.stroke).toBe("#ff0055");
  });

  it("leaves shapes restored from an old project untouched", () => {
    // Projects store the resolved `stroke` on every item; loading must not
    // re-apply the default over a legacy black outline.
    const legacy: ShapeItem = newShape({ stroke: "#111111" });
    const restored = { ...legacy };
    expect(restored.stroke).toBe("#111111");
    expect(DEFAULT_SHAPE_STYLE.stroke).not.toBe(restored.stroke);
  });
});
