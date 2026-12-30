/**
 * Content bounds of a page, measured on the thumbnail the backend already
 * provides. `transform_page(trim)` and `split_page_line` crop to the same
 * non-white rectangle, so the frontend needs those bounds to move text blocks
 * and OCR regions with the pixels. The margin matches `pages::content_bounds`.
 */
export interface ThumbnailLike {
  width: number;
  height: number;
  data: Uint8ClampedArray | Uint8Array;
}

export interface ContentBounds {
  x: number;
  y: number;
  w: number;
  h: number;
}

interface BBox {
  minX: number;
  minY: number;
  maxX: number;
  maxY: number;
}

const MARGIN = 2;

function distance(data: Uint8ClampedArray | Uint8Array, offset: number): number {
  return Math.max(255 - data[offset], 255 - data[offset + 1], 255 - data[offset + 2]);
}

function include(box: BBox | null, x: number, y: number): BBox {
  if (!box) return { minX: x, minY: y, maxX: x, maxY: y };
  return {
    minX: Math.min(box.minX, x),
    minY: Math.min(box.minY, y),
    maxX: Math.max(box.maxX, x),
    maxY: Math.max(box.maxY, y),
  };
}

function toPageBounds(
  box: BBox | null,
  scaleX: number,
  scaleY: number,
  pageWidth: number,
  pageHeight: number
): ContentBounds | null {
  if (!box) return null;
  const x = Math.max(0, Math.floor(box.minX * scaleX) - MARGIN);
  const y = Math.max(0, Math.floor(box.minY * scaleY) - MARGIN);
  const right = Math.min(pageWidth, Math.ceil((box.maxX + 1) * scaleX) + MARGIN);
  const bottom = Math.min(pageHeight, Math.ceil((box.maxY + 1) * scaleY) + MARGIN);
  if (right <= x || bottom <= y) return null;
  return { x, y, w: right - x, h: bottom - y };
}

export function contentBoundsFromThumbnail(
  thumb: ThumbnailLike,
  pageWidth: number,
  pageHeight: number,
  threshold = 12
): ContentBounds | null {
  if (thumb.width <= 0 || thumb.height <= 0 || pageWidth <= 0 || pageHeight <= 0) {
    return null;
  }
  let box: BBox | null = null;
  for (let y = 0; y < thumb.height; y += 1) {
    for (let x = 0; x < thumb.width; x += 1) {
      const offset = (y * thumb.width + x) * 4;
      if (distance(thumb.data, offset) > threshold) box = include(box, x, y);
    }
  }
  return toPageBounds(
    box,
    pageWidth / thumb.width,
    pageHeight / thumb.height,
    pageWidth,
    pageHeight
  );
}

/**
 * Bounds of the two sides of an arbitrary split line, using the same
 * classification as `pages::split_page_line` (`cross >= 0` goes to the first
 * half). A side with no ink returns null; the backend then keeps that half
 * untrimmed.
 */
export function splitLineBoundsFromThumbnail(
  thumb: ThumbnailLike,
  line: { x1: number; y1: number; x2: number; y2: number },
  pageWidth: number,
  pageHeight: number,
  // `split_page_line` trims with threshold 8, not the 12 used by `trim`.
  threshold = 8
): [ContentBounds | null, ContentBounds | null] {
  if (thumb.width <= 0 || thumb.height <= 0 || pageWidth <= 0 || pageHeight <= 0) {
    return [null, null];
  }
  const scaleX = pageWidth / thumb.width;
  const scaleY = pageHeight / thumb.height;
  const dx = line.x2 - line.x1;
  const dy = line.y2 - line.y1;
  let first: BBox | null = null;
  let second: BBox | null = null;
  for (let y = 0; y < thumb.height; y += 1) {
    for (let x = 0; x < thumb.width; x += 1) {
      const offset = (y * thumb.width + x) * 4;
      if (distance(thumb.data, offset) <= threshold) continue;
      const pageX = (x + 0.5) * scaleX;
      const pageY = (y + 0.5) * scaleY;
      const cross = dx * (pageY - line.y1) + dy * (line.x1 - pageX);
      if (cross >= 0) first = include(first, x, y);
      else second = include(second, x, y);
    }
  }
  return [
    toPageBounds(first, scaleX, scaleY, pageWidth, pageHeight),
    toPageBounds(second, scaleX, scaleY, pageWidth, pageHeight),
  ];
}
