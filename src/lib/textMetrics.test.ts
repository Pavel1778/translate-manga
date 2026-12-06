import { describe, expect, it } from "vitest";
import {
  DEFAULT_TEXT_PADDING,
  effectiveFontSize,
  estimateLineCount,
  textPadding,
  textVerticalAlign,
} from "./textMetrics";
import type { TextItem } from "../types";

const base: TextItem = {
  id: "t",
  kind: "text",
  x: 0,
  y: 0,
  w: 200,
  h: 100,
  rotation: 0,
  text: "Привет",
  fontFamily: "DejaVu Sans",
  fontSize: 24,
  bold: false,
  italic: false,
  color: "#000000",
  strokeColor: "#ffffff",
  strokeWidth: 0,
  shadow: false,
  align: "left",
  lineSpacing: 1.2,
  bgColor: "#ffffff",
  bgAlpha: 0,
  layer: "text",
};

describe("text metrics", () => {
  it("counts wrapped lines", () => {
    expect(estimateLineCount("abc", 200, 24)).toBe(1);
    expect(estimateLineCount("a\nb", 200, 24)).toBe(2);
    expect(estimateLineCount("a".repeat(100), 100, 20)).toBeGreaterThan(1);
  });

  it("shrinks the font only when autoFit is enabled", () => {
    const longText = "Слово ".repeat(60);
    const auto = effectiveFontSize({ ...base, text: longText, autoFit: true });
    const fixed = effectiveFontSize({ ...base, text: longText, autoFit: false });
    expect(auto).toBeLessThan(base.fontSize);
    expect(fixed).toBe(base.fontSize);
  });

  it("never shrinks below the minimum", () => {
    const tiny = effectiveFontSize({
      ...base,
      text: "x".repeat(2000),
      autoFit: true,
      h: 40,
    });
    expect(tiny).toBeGreaterThanOrEqual(6);
  });

  it("uses defaults for legacy items", () => {
    expect(textPadding(base)).toBe(DEFAULT_TEXT_PADDING);
    expect(textVerticalAlign(base)).toBe("middle");
  });
});
