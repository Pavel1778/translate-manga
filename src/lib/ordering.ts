import type { Item } from "../types";

export type OrderAction = "front" | "back" | "forward" | "backward";

export function reorderItems(
  items: Item[],
  ids: string[],
  action: OrderAction
): Item[] {
  const selected = new Set(ids);
  if (selected.size === 0) return items;

  if (action === "front") {
    const moving = items.filter((item) => selected.has(item.id));
    const rest = items.filter((item) => !selected.has(item.id));
    return [...rest, ...moving];
  }
  if (action === "back") {
    const moving = items.filter((item) => selected.has(item.id));
    const rest = items.filter((item) => !selected.has(item.id));
    return [...moving, ...rest];
  }

  const next = [...items];
  if (action === "forward") {
    for (let index = next.length - 2; index >= 0; index -= 1) {
      if (selected.has(next[index].id) && !selected.has(next[index + 1].id)) {
        [next[index], next[index + 1]] = [next[index + 1], next[index]];
      }
    }
    return next;
  }

  for (let index = 1; index < next.length; index += 1) {
    if (selected.has(next[index].id) && !selected.has(next[index - 1].id)) {
      [next[index], next[index - 1]] = [next[index - 1], next[index]];
    }
  }
  return next;
}

export type AlignMode =
  | "left"
  | "center-x"
  | "right"
  | "top"
  | "middle-y"
  | "bottom";

export function alignItems(
  items: Item[],
  ids: string[],
  mode: AlignMode
): Item[] {
  const selected = items.filter((item) => ids.includes(item.id));
  if (selected.length < 2) return items;

  const left = Math.min(...selected.map((item) => item.x));
  const right = Math.max(...selected.map((item) => item.x + item.w));
  const top = Math.min(...selected.map((item) => item.y));
  const bottom = Math.max(...selected.map((item) => item.y + item.h));

  return items.map((item) => {
    if (!ids.includes(item.id)) return item;
    switch (mode) {
      case "left":
        return { ...item, x: left };
      case "right":
        return { ...item, x: right - item.w };
      case "center-x":
        return { ...item, x: (left + right) / 2 - item.w / 2 };
      case "top":
        return { ...item, y: top };
      case "bottom":
        return { ...item, y: bottom - item.h };
      case "middle-y":
        return { ...item, y: (top + bottom) / 2 - item.h / 2 };
      default:
        return item;
    }
  });
}

export type DistributeAxis = "x" | "y";

export function distributeItems(
  items: Item[],
  ids: string[],
  axis: DistributeAxis
): Item[] {
  const selected = items
    .filter((item) => ids.includes(item.id))
    .slice()
    .sort((a, b) =>
      axis === "x"
        ? a.x + a.w / 2 - (b.x + b.w / 2)
        : a.y + a.h / 2 - (b.y + b.h / 2)
    );
  if (selected.length < 3) return items;

  const first = selected[0];
  const last = selected[selected.length - 1];
  const start = axis === "x" ? first.x + first.w / 2 : first.y + first.h / 2;
  const end = axis === "x" ? last.x + last.w / 2 : last.y + last.h / 2;
  const step = (end - start) / (selected.length - 1);
  const positions = new Map<string, number>();
  selected.forEach((item, index) => {
    positions.set(item.id, start + step * index);
  });

  return items.map((item) => {
    const center = positions.get(item.id);
    if (center === undefined) return item;
    return axis === "x"
      ? { ...item, x: center - item.w / 2 }
      : { ...item, y: center - item.h / 2 };
  });
}
