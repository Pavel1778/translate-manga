export type TextAlign = "left" | "center" | "right";

export interface VerticalGlyph {
  char: string;
  x: number;
  y: number;
  rotate: boolean;
}

export interface VerticalOptions {
  width: number;
  height: number;
  fontSize: number;
  lineSpacing: number;
  letterSpacing: number;
  align: TextAlign;
}

export interface VerticalLayout {
  glyphs: VerticalGlyph[];
  cell: number;
  charAdvance: number;
  columnAdvance: number;
  columns: number;
}

const ASCII = /[A-Za-z0-9]/;

/**
 * Lays text out in vertical columns that advance right-to-left, the way CJK
 * manga lettering reads. Latin letters and digits are rotated 90° clockwise.
 * The Rust exporter mirrors this function exactly.
 */
export function layoutVerticalText(text: string, options: VerticalOptions): VerticalLayout {
  const cell = Math.max(4, options.fontSize);
  const charAdvance = Math.max(cell * 0.6, cell * options.lineSpacing + options.letterSpacing);
  const columnAdvance = Math.max(cell, cell * options.lineSpacing + options.letterSpacing);
  const maxRows = Math.max(1, Math.floor(options.height / charAdvance));

  const columns: string[][] = [];
  for (const paragraph of text.split("\n")) {
    const chars = Array.from(paragraph);
    if (chars.length === 0) {
      columns.push([]);
      continue;
    }
    for (let index = 0; index < chars.length; index += maxRows) {
      columns.push(chars.slice(index, index + maxRows));
    }
  }
  if (columns.length === 0) columns.push([]);

  const glyphs: VerticalGlyph[] = [];
  columns.forEach((column, columnIndex) => {
    const x = options.width - cell - columnIndex * columnAdvance;
    const rows = column.length;
    const block = rows * charAdvance;
    const offset =
      options.align === "left"
        ? 0
        : options.align === "right"
        ? options.height - block
        : (options.height - block) / 2;
    column.forEach((char, rowIndex) => {
      glyphs.push({
        char,
        x,
        y: offset + rowIndex * charAdvance,
        rotate: ASCII.test(char),
      });
    });
  });

  return { glyphs, cell, charAdvance, columnAdvance, columns: columns.length };
}
