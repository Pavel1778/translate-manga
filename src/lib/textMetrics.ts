import type { TextItem } from "../types";

export const DEFAULT_TEXT_PADDING = 10;

/** Rough Konva-compatible width of a glyph relative to the font size. */
const GLYPH_RATIO = 0.56;
/** Bold glyphs are wider; underestimating them clips the last wrapped line. */
const BOLD_GLYPH_RATIO = 0.64;

/** Han, kana and fullwidth forms break between characters; Korean keeps spaces. */
function isCjkCodePoint(code: number): boolean {
  return (
    (code >= 0x2e80 && code <= 0x2fdf) ||
    (code >= 0x3000 && code <= 0x30ff) ||
    (code >= 0x31c0 && code <= 0x33ff) ||
    (code >= 0x3400 && code <= 0x4dbf) ||
    (code >= 0x4e00 && code <= 0x9fff) ||
    (code >= 0xf900 && code <= 0xfaff) ||
    (code >= 0xfe30 && code <= 0xfe4f) ||
    (code >= 0xff00 && code <= 0xff9f) ||
    (code >= 0x20000 && code <= 0x3ffff)
  );
}

const NO_LINE_START = ")]}）］｝」』】〉》〕〗”’、。，．！？：；…・,.!?:;々〻ゝゞヽヾ〃｡､･％";
const NO_LINE_END = "([{（［｛「『【〈《〔〖“‘＂";

/** Same break opportunities as Rust `render::is_break_after` and Konva. */
function isBreakAfter(chars: string[], index: number): boolean {
  const current = chars[index];
  const next = chars[index + 1];
  if (current === " " || next === " ") return true;
  if (current === "-" && next !== "-") return true;
  if (next === undefined) return false;
  return (
    (isCjkCodePoint(current.codePointAt(0) ?? 0) ||
      isCjkCodePoint(next.codePointAt(0) ?? 0)) &&
    !NO_LINE_START.includes(next) &&
    !NO_LINE_END.includes(current)
  );
}

/**
 * Line count of the greedy wrap using a uniform glyph width. Mirrors
 * `render::estimate_line_count`, so auto-fit in the editor and in exported
 * pages picks the same size.
 */
function countWrappedLines(text: string, width: number, charWidth: number): number {
  const perLine = Math.max(1, Math.floor(width / charWidth));
  let lines = 0;
  for (const paragraph of text.split("\n")) {
    if (paragraph.length === 0) {
      lines += 1;
      continue;
    }
    const chars = Array.from(paragraph);
    let start = 0;
    while (start < chars.length) {
      const end = Math.min(start + perLine, chars.length);
      if (end === chars.length) {
        lines += 1;
        break;
      }
      let breakEnd = end;
      for (let index = end - 1; index >= start; index -= 1) {
        if (isBreakAfter(chars, index)) {
          breakEnd = index + 1;
          break;
        }
      }
      lines += 1;
      start = breakEnd;
      while (start < chars.length && /\s/.test(chars[start])) start += 1;
    }
  }
  return Math.max(1, lines);
}

export function estimateLineCount(
  text: string,
  width: number,
  fontSize: number,
  glyphRatio = GLYPH_RATIO
): number {
  return countWrappedLines(text, width, Math.max(1, fontSize * glyphRatio));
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
