import { describe, expect, it } from "vitest";
import { layoutVerticalText } from "./verticalText";

const base = { width: 120, height: 200, fontSize: 20, lineSpacing: 1.2, letterSpacing: 0, align: "center" as const };

describe("layoutVerticalText", () => {
  it("places the first column at the right edge", () => {
    const layout = layoutVerticalText("あいう", base);
    expect(layout.glyphs).toHaveLength(3);
    expect(layout.glyphs[0].x).toBe(100);
    expect(layout.glyphs[1].y - layout.glyphs[0].y).toBeCloseTo(layout.charAdvance);
  });

  it("starts a new column to the left when the height is exceeded", () => {
    const layout = layoutVerticalText("あ".repeat(12), base);
    expect(layout.columns).toBe(2);
    const second = layout.glyphs[layout.glyphs.length - 1];
    expect(second.x).toBeCloseTo(100 - layout.columnAdvance);
  });

  it("treats explicit newlines as new columns", () => {
    const layout = layoutVerticalText("あ\nい", base);
    expect(layout.columns).toBe(2);
    expect(layout.glyphs[1].x).toBeCloseTo(100 - layout.columnAdvance);
  });

  it("rotates latin letters and digits but not CJK", () => {
    const layout = layoutVerticalText("あA1。", base);
    expect(layout.glyphs.map((glyph) => glyph.rotate)).toEqual([false, true, true, false]);
  });

  it("centres short columns and honours alignment", () => {
    const centred = layoutVerticalText("あい", base);
    const top = layoutVerticalText("あい", { ...base, align: "left" });
    const bottom = layoutVerticalText("あい", { ...base, align: "right" });
    expect(top.glyphs[0].y).toBe(0);
    expect(centred.glyphs[0].y).toBeGreaterThan(0);
    expect(bottom.glyphs[0].y).toBeGreaterThan(centred.glyphs[0].y);
  });

  it("keeps every character, including mixed scripts", () => {
    const layout = layoutVerticalText("第1話 ABC", base);
    expect(layout.glyphs.map((glyph) => glyph.char).join("")).toBe("第1話 ABC");
  });
});
