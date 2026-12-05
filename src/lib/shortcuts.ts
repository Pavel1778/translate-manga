import type { Tool } from "../types";

export const TOOL_SHORTCUTS: Record<string, Tool> = {
  v: "select",
  i: "pipette",
  b: "brush",
  x: "eraser",
  s: "stamp",
  e: "inpaint",
  f: "fill",
  r: "rect",
  t: "text",
  "1": "shape-rect",
  "2": "shape-round",
  "3": "shape-ellipse",
  "4": "line",
  "5": "arrow",
  "6": "polygon",
  c: "crop",
};

export function toolForShortcut(key: string): Tool | null {
  return TOOL_SHORTCUTS[key.toLowerCase()] ?? null;
}

export function nudgeDelta(key: string, shift: boolean): [number, number] | null {
  const step = shift ? 10 : 1;
  switch (key) {
    case "ArrowLeft":
      return [-step, 0];
    case "ArrowRight":
      return [step, 0];
    case "ArrowUp":
      return [0, -step];
    case "ArrowDown":
      return [0, step];
    default:
      return null;
  }
}
