import { describe, expect, it } from "vitest";
import { DEFAULT_SHAPE_STYLE } from "./shapeDefaults";

describe("shape defaults", () => {
  it("creates figures with a white outline", () => {
    expect(DEFAULT_SHAPE_STYLE.stroke.toLowerCase()).toBe("#ffffff");
    expect(DEFAULT_SHAPE_STYLE.fill.toLowerCase()).toBe("#ffffff");
    expect(DEFAULT_SHAPE_STYLE.opacity).toBe(1);
  });
});
