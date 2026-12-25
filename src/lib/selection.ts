import type { Item } from "../types";

export interface Rect {
  x: number;
  y: number;
  w: number;
  h: number;
}

export const itemVisible = (item: Item) => item.visible !== false;

export const itemLocked = (item: Item) => item.locked === true;

export const itemSelectable = (item: Item) => itemVisible(item) && !itemLocked(item);

export function rectFromPoints(
  a: { x: number; y: number },
  b: { x: number; y: number }
): Rect {
  return {
    x: Math.min(a.x, b.x),
    y: Math.min(a.y, b.y),
    w: Math.abs(b.x - a.x),
    h: Math.abs(b.y - a.y),
  };
}

export function rectsIntersect(a: Rect, b: Rect): boolean {
  return (
    a.x < b.x + b.w &&
    a.x + a.w > b.x &&
    a.y < b.y + b.h &&
    a.y + a.h > b.y
  );
}

export function itemBounds(item: Item): Rect {
  return { x: item.x, y: item.y, w: item.w, h: item.h };
}

export function selectInRect(
  items: Item[],
  rect: Rect,
  base: string[] = []
): string[] {
  const result = new Set(base);
  for (const item of items) {
    if (!itemSelectable(item)) continue;
    if (rectsIntersect(itemBounds(item), rect)) result.add(item.id);
  }
  return Array.from(result);
}

export function toggleSelection(
  selection: string[],
  id: string,
  additive: boolean
): string[] {
  if (!additive) return [id];
  return selection.includes(id)
    ? selection.filter((value) => value !== id)
    : [...selection, id];
}

export function normalizeSelection(ids: string[], items: Item[]): string[] {
  const available = new Map(items.map((item) => [item.id, item]));
  return ids.filter((id) => {
    const item = available.get(id);
    return !!item && itemSelectable(item);
  });
}
