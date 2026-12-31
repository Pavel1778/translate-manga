import type { ShapeGradient } from "../types";

export const DEFAULT_GRADIENT: ShapeGradient = {
  stops: [
    { offset: 0, color: "#ffffff" },
    { offset: 1, color: "#8fb3ff" },
  ],
  angle: 90,
};

/**
 * Konva needs absolute start/end points for a linear gradient inside a shape of
 * the given size. The angle is clockwise from the +x axis, in degrees.
 */
export function gradientPoints(
  angle: number,
  width: number,
  height: number
): { start: { x: number; y: number }; end: { x: number; y: number } } {
  const radians = (angle * Math.PI) / 180;
  const dx = Math.cos(radians);
  const dy = Math.sin(radians);
  // Project the shape box onto the gradient direction so the ramp always spans
  // the full shape at any angle.
  const half = (Math.abs(dx) * width + Math.abs(dy) * height) / 2;
  const cx = width / 2;
  const cy = height / 2;
  return {
    start: { x: cx - dx * half, y: cy - dy * half },
    end: { x: cx + dx * half, y: cy + dy * half },
  };
}

/** Konva wants a flat `[offset, colour, offset, colour]` array. */
export function gradientColorStops(gradient: ShapeGradient): Array<number | string> {
  const stops = [...gradient.stops].sort((a, b) => a.offset - b.offset);
  if (stops.length === 0) return [0, "#ffffff", 1, "#ffffff"];
  if (stops.length === 1) return [0, stops[0].color, 1, stops[0].color];
  const flat: Array<number | string> = [];
  for (const stop of stops) {
    flat.push(Math.min(1, Math.max(0, stop.offset)), stop.color);
  }
  return flat;
}

/** Normalise a gradient loaded from an old project or a hand-edited file. */
export function sanitizeGradient(value: unknown): ShapeGradient | null {
  if (!value || typeof value !== "object") return null;
  const candidate = value as Partial<ShapeGradient>;
  if (!Array.isArray(candidate.stops) || candidate.stops.length === 0) return null;
  const stops = candidate.stops
    .filter(
      (stop): stop is { offset: number; color: string } =>
        !!stop &&
        typeof stop.offset === "number" &&
        Number.isFinite(stop.offset) &&
        typeof stop.color === "string"
    )
    .map((stop) => ({
      offset: Math.min(1, Math.max(0, stop.offset)),
      color: stop.color,
    }));
  if (!stops.length) return null;
  const angle =
    typeof candidate.angle === "number" && Number.isFinite(candidate.angle)
      ? candidate.angle
      : 90;
  return { stops, angle };
}

function parseHexColor(color: string): [number, number, number] {
  const text = color.trim().replace(/^#/, "");
  if (text.length === 3) {
    return [
      parseInt(text[0] + text[0], 16),
      parseInt(text[1] + text[1], 16),
      parseInt(text[2] + text[2], 16),
    ];
  }
  if (text.length >= 6) {
    return [
      parseInt(text.slice(0, 2), 16),
      parseInt(text.slice(2, 4), 16),
      parseInt(text.slice(4, 6), 16),
    ];
  }
  return [255, 255, 255];
}

function toHexColor(rgb: [number, number, number]): string {
  return `#${rgb
    .map((value) => Math.round(Math.min(255, Math.max(0, value))).toString(16).padStart(2, "0"))
    .join("")}`;
}

/**
 * Colour of a linear gradient at a point inside a box. Used by the vertical
 * text renderer, which draws one glyph at a time and therefore needs a concrete
 * colour per glyph instead of Konva's gradient fill.
 */
export function gradientColorAt(
  gradient: ShapeGradient,
  x: number,
  y: number,
  width: number,
  height: number
): string {
  const stops = [...gradient.stops].sort((a, b) => a.offset - b.offset);
  if (!stops.length) return "#ffffff";
  const { start, end } = gradientPoints(gradient.angle, width, height);
  const dx = end.x - start.x;
  const dy = end.y - start.y;
  const lengthSquared = dx * dx + dy * dy;
  const t =
    lengthSquared <= 0.000001
      ? 0
      : Math.min(1, Math.max(0, ((x - start.x) * dx + (y - start.y) * dy) / lengthSquared));
  let left = stops[0];
  let right = stops[stops.length - 1];
  for (let index = 1; index < stops.length; index += 1) {
    if (stops[index].offset >= t) {
      left = stops[index - 1];
      right = stops[index];
      break;
    }
  }
  const span = right.offset - left.offset;
  const local = span <= 0.000001 ? 0 : (t - left.offset) / span;
  const a = parseHexColor(left.color);
  const b = parseHexColor(right.color);
  return toHexColor([
    a[0] + (b[0] - a[0]) * local,
    a[1] + (b[1] - a[1]) * local,
    a[2] + (b[2] - a[2]) * local,
  ]);
}
