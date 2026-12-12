import { describe, expect, it } from "vitest";
import {
  effectiveFontSize,
  estimateLineCount,
  estimateVerticalColumns,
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

describe("Unicode text metrics", () => {
  it("counts CJK glyphs as single units", () => {
    expect(estimateLineCount("你好世界", 200, 24)).toBe(1);
    // 100 CJK glyphs at width 100 / (20 * 0.56) ≈ 8 per line.
    expect(estimateLineCount("字".repeat(100), 100, 20)).toBe(13);
  });

  it("wraps vertical Japanese into right-to-left columns", () => {
    expect(estimateVerticalColumns("こんにちは", 300, 24, 1.2)).toBe(1);
    expect(estimateVerticalColumns("あ".repeat(20), 100, 20, 1.2)).toBe(5);
  });

  it("keeps an autofit size for CJK, emoji and combining marks", () => {
    for (const text of ["日本語のテキスト", "😀😀😀", "e\u0301e\u0301e\u0301", "한국어"]) {
      const size = effectiveFontSize({ ...base, text, autoFit: true });
      expect(size).toBeGreaterThanOrEqual(6);
      expect(Number.isFinite(size)).toBe(true);
    }
  });

  it("does not throw on mixed-script paragraphs", () => {
    const text = "中文\ntext\n日本語\nКириллица";
    expect(estimateLineCount(text, 200, 20)).toBe(4);
    expect(estimateVerticalColumns(text, 200, 20, 1.2)).toBeGreaterThanOrEqual(1);
  });
});
