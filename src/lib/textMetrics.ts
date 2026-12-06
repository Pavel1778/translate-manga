import type { TextItem } from "../types";

export const DEFAULT_TEXT_PADDING = 10;

/** Rough Konva-compatible width of a glyph relative to the font size. */
const GLYPH_RATIO = 0.56;

export function estimateLineCount(text: string, width: number, fontSize: number): number {
  const perLine = Math.max(1, Math.floor(width / Math.max(1, fontSize * GLYPH_RATIO)));
  return text.split("\n").reduce((total, paragraph) => {
    if (paragraph.length === 0) return total + 1;
    return total + Math.ceil(paragraph.length / perLine);
  }, 0);
}

export function estimateTextHeight(
  text: string,
  width: number,
  fontSize: number,
  lineSpacing: number
): number {
  return estimateLineCount(text, width, fontSize) * fontSize * lineSpacing;
}

/**
 * Shrinks the font until the text fits the box. This is a deterministic estimate
 * used for both Konva rendering and the DOM editor so they never disagree.
 */
export function effectiveFontSize(item: TextItem): number {
  const padding = item.padding ?? DEFAULT_TEXT_PADDING;
  const availableWidth = Math.max(1, item.w - padding * 2);
  const availableHeight = Math.max(1, item.h - padding * 2);
  if (!item.autoFit) return item.fontSize;
  let size = item.fontSize;
  const minimum = 6;
  while (
    size > minimum &&
    estimateTextHeight(item.text || " ", availableWidth, size, item.lineSpacing) > availableHeight
  ) {
    size -= 1;
  }
  return size;
}

export function textPadding(item: TextItem): number {
  return item.padding ?? DEFAULT_TEXT_PADDING;
}

export function textVerticalAlign(item: TextItem): "top" | "middle" | "bottom" {
  return item.verticalAlign ?? "middle";
}
