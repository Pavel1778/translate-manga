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

  it("counts the same greedy breaks as the renderer", () => {
    const at = (text: string, width: number) => estimateLineCount(text, width, 10, 1);
    expect(at("abcdefghij", 40)).toBe(3);
    expect(at("aaa bbb ccc", 70)).toBe(2);
    expect(at("这是一段很长的中文文本", 50)).toBe(3);
    expect(at("一二三四五。六七", 50)).toBe(2);
    expect(at("一二三四「五六", 50)).toBe(2);
    expect(at("ab-cd-ef", 50)).toBe(2);
    expect(at("a\n\nb", 100)).toBe(3);
  });

  it("shrinks the font only when autoFit is enabled", () => {
    const longText = "Слово ".repeat(60);
    const auto = effectiveFontSize({ ...base, text: longText, autoFit: true });
    const fixed = effectiveFontSize({ ...base, text: longText, autoFit: false });
    expect(auto).toBeLessThan(base.fontSize);
    expect(fixed).toBe(base.fontSize);
  });

  it("treats a missing autoFit flag as enabled, matching the UI checkbox", () => {
    const longText = "Слово ".repeat(60);
    const legacy = effectiveFontSize({ ...base, text: longText, autoFit: undefined });
    const auto = effectiveFontSize({ ...base, text: longText, autoFit: true });
    expect(legacy).toBe(auto);
    expect(legacy).toBeLessThan(base.fontSize);
  });

  it("fits vertical text by column width instead of horizontal lines", () => {
    const vertical = effectiveFontSize({
      ...base,
      text: "あ".repeat(80),
      direction: "vertical",
      w: 120,
      h: 200,
      fontSize: 30,
      autoFit: true,
    });
    expect(vertical).toBeLessThan(30);
    const fixed = effectiveFontSize({
      ...base,
      text: "あ".repeat(80),
      direction: "vertical",
      w: 120,
      h: 200,
      fontSize: 30,
      autoFit: false,
    });
    expect(fixed).toBe(30);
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
