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
