import type { Selection } from "../types";

export interface Point {
  x: number;
  y: number;
}

export function normalizeRect(start: Point, end: Point): Selection {
  return {
    x: Math.min(start.x, end.x),
    y: Math.min(start.y, end.y),
    w: Math.abs(end.x - start.x),
    h: Math.abs(end.y - start.y),
  };
}

export function clampRect(rect: Selection, width: number, height: number): Selection {
  const x = Math.max(0, Math.min(rect.x, width - 1));
  const y = Math.max(0, Math.min(rect.y, height - 1));
  const w = Math.max(1, Math.min(rect.w, width - x));
  const h = Math.max(1, Math.min(rect.h, height - y));
  return { x, y, w, h };
}

export function pointInRect(point: Point, rect: Selection): boolean {
  return (
    point.x >= rect.x &&
    point.x <= rect.x + rect.w &&
    point.y >= rect.y &&
    point.y <= rect.y + rect.h
  );
}

export function pointInEllipse(point: Point, rect: Selection): boolean {
  const rx = rect.w / 2;
  const ry = rect.h / 2;
  if (rx <= 0 || ry <= 0) return false;
  const dx = (point.x - (rect.x + rx)) / rx;
  const dy = (point.y - (rect.y + ry)) / ry;
  return dx * dx + dy * dy <= 1;
}

export function pointInPolygon(point: Point, polygon: Point[]): boolean {
  if (polygon.length < 3) return false;
  let inside = false;
  for (let i = 0, j = polygon.length - 1; i < polygon.length; j = i, i += 1) {
    const a = polygon[i];
    const b = polygon[j];
    const intersects =
      a.y > point.y !== b.y > point.y &&
      point.x < ((b.x - a.x) * (point.y - a.y)) / (b.y - a.y || Number.EPSILON) + a.x;
    if (intersects) inside = !inside;
  }
  return inside;
}

export function rectIntersects(a: Selection, b: Selection): boolean {
  return !(
    a.x + a.w < b.x ||
    b.x + b.w < a.x ||
    a.y + a.h < b.y ||
    b.y + b.h < a.y
  );
}

/** Returns a new rect after dragging one of the eight crop handles. */
export function resizeRect(
  rect: Selection,
  handle: string,
  point: Point,
  minSize = 8,
  aspect?: number
): Selection {
  let { x, y, w, h } = rect;
  const right = x + w;
  const bottom = y + h;
  if (handle.includes("w")) {
    const nextRight = Math.max(right - minSize, point.x);
    x = Math.min(nextRight, right - minSize);
    w = right - x;
  }
  if (handle.includes("e")) {
    w = Math.max(minSize, point.x - x);
  }
  if (handle.includes("n")) {
    const nextBottom = Math.max(bottom - minSize, point.y);
    y = Math.min(nextBottom, bottom - minSize);
    h = bottom - y;
  }
  if (handle.includes("s")) {
    h = Math.max(minSize, point.y - y);
  }
  if (aspect && aspect > 0) {
    // Anchor the opposite corner while keeping the requested ratio.
    const targetH = Math.max(minSize, w / aspect);
    if (handle.includes("n")) {
      y = bottom - targetH;
    }
    h = targetH;
  }
  return { x, y, w, h };
}

export const CROP_HANDLES = ["nw", "n", "ne", "e", "se", "s", "sw", "w"] as const;

export function cropHandleAt(point: Point, rect: Selection, tolerance: number): string | null {
  const nearLeft = Math.abs(point.x - rect.x) <= tolerance;
  const nearRight = Math.abs(point.x - (rect.x + rect.w)) <= tolerance;
  const nearTop = Math.abs(point.y - rect.y) <= tolerance;
  const nearBottom = Math.abs(point.y - (rect.y + rect.h)) <= tolerance;
  const insideX = point.x >= rect.x - tolerance && point.x <= rect.x + rect.w + tolerance;
  const insideY = point.y >= rect.y - tolerance && point.y <= rect.y + rect.h + tolerance;
  if (!insideX || !insideY) return null;
  if (nearTop && nearLeft) return "nw";
  if (nearTop && nearRight) return "ne";
  if (nearBottom && nearLeft) return "sw";
  if (nearBottom && nearRight) return "se";
  if (nearTop) return "n";
  if (nearBottom) return "s";
  if (nearLeft) return "w";
  if (nearRight) return "e";
  return null;
}

export const CROP_CURSORS: Record<string, string> = {
  nw: "nwse-resize",
  n: "ns-resize",
  ne: "nesw-resize",
  e: "ew-resize",
  se: "nwse-resize",
  s: "ns-resize",
  sw: "nesw-resize",
  w: "ew-resize",
};
