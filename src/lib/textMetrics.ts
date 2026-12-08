import type { TextItem } from "../types";

export const DEFAULT_TEXT_PADDING = 10;

/** Rough Konva-compatible width of a glyph relative to the font size. */
const GLYPH_RATIO = 0.56;
/** Bold glyphs are wider; underestimating them clips the last wrapped line. */
const BOLD_GLYPH_RATIO = 0.64;

export function estimateLineCount(
  text: string,
  width: number,
  fontSize: number,
  glyphRatio = GLYPH_RATIO
): number {
  const perLine = Math.max(1, Math.floor(width / Math.max(1, fontSize * glyphRatio)));
  return text.split("\n").reduce((total, paragraph) => {
    if (paragraph.length === 0) return total + 1;
    return total + Math.ceil(paragraph.length / perLine);
  }, 0);
}

export function estimateTextHeight(
  text: string,
  width: number,
  fontSize: number,
  lineSpacing: number,
  glyphRatio = GLYPH_RATIO
): number {
  return estimateLineCount(text, width, fontSize, glyphRatio) * fontSize * lineSpacing;
}

/** Number of right-to-left columns a vertical layout needs at this font size. */
export function estimateVerticalColumns(
  text: string,
  height: number,
  fontSize: number,
  lineSpacing: number,
  letterSpacing = 0
): number {
  const cell = Math.max(4, fontSize);
  const charAdvance = Math.max(cell * 0.6, cell * lineSpacing + letterSpacing);
  const maxRows = Math.max(1, Math.floor(height / charAdvance));
  let columns = 0;
  for (const paragraph of text.split("\n")) {
    const length = Array.from(paragraph).length;
    columns += length === 0 ? 1 : Math.ceil(length / maxRows);
  }
  return Math.max(1, columns);
}

/**
 * Shrinks the font until the text fits the box. This is a deterministic estimate
 * used for both Konva rendering and the DOM editor so they never disagree.
 * Vertical text wraps into right-to-left columns, so it is measured on the
 * perpendicular axis instead of the horizontal line-count estimate.
 */
export function effectiveFontSize(item: TextItem): number {
  const padding = item.padding ?? DEFAULT_TEXT_PADDING;
  const availableWidth = Math.max(1, item.w - padding * 2);
  const availableHeight = Math.max(1, item.h - padding * 2);
  if (item.autoFit === false) return item.fontSize;
  const glyphRatio = item.bold ? BOLD_GLYPH_RATIO : GLYPH_RATIO;
  const letterSpacing = item.letterSpacing ?? 0;
  let size = item.fontSize;
  const minimum = 6;
  while (size > minimum) {
    const fits =
      item.direction === "vertical"
        ? (() => {
            const cell = Math.max(4, size);
            const charAdvance = Math.max(
              cell * 0.6,
              cell * item.lineSpacing + letterSpacing
            );
            const columnAdvance = Math.max(
              cell,
              cell * item.lineSpacing + letterSpacing
            );
            const columns = estimateVerticalColumns(
              item.text || " ",
              availableHeight,
              size,
              item.lineSpacing,
              letterSpacing
            );
            return (
              columns * columnAdvance <= availableWidth &&
              charAdvance <= availableHeight
            );
          })()
        : estimateTextHeight(
            item.text || " ",
            availableWidth,
            size,
            item.lineSpacing,
            glyphRatio
          ) <= availableHeight;
    if (fits) break;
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
