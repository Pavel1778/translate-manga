export type GuideOrientation = "vertical" | "horizontal";

export interface Guide {
  id: string;
  orientation: GuideOrientation;
  position: number;
}

export interface GridSettings {
  enabled: boolean;
  size: number;
  snap: boolean;
}

export const DEFAULT_GRID: GridSettings = { enabled: false, size: 32, snap: false };

export const createGuide = (orientation: GuideOrientation, position: number): Guide => ({
  id: `guide-${Date.now().toString(36)}-${Math.random().toString(36).slice(2, 6)}`,
  orientation,
  position: Math.round(position),
});

export const moveGuide = (guides: Guide[], id: string, position: number): Guide[] =>
  guides.map((guide) =>
    guide.id === id ? { ...guide, position: Math.round(position) } : guide
  );

export const removeGuide = (guides: Guide[], id: string): Guide[] =>
  guides.filter((guide) => guide.id !== id);

export const nearestGuide = (
  value: number,
  guides: Guide[],
  orientation: GuideOrientation,
  threshold: number
): number | null => {
  let best: number | null = null;
  let distance = threshold;
  for (const guide of guides) {
    if (guide.orientation !== orientation) continue;
    const delta = Math.abs(guide.position - value);
    if (delta <= distance) {
      distance = delta;
      best = guide.position;
    }
  }
  return best;
};

export interface SnapInput {
  grid: GridSettings;
  guides: Guide[];
  threshold: number;
  disabled?: boolean;
}

export interface SnapResult {
  x: number;
  y: number;
  snappedX: boolean;
  snappedY: boolean;
}

export const snapPoint = (x: number, y: number, input: SnapInput): SnapResult => {
  if (input.disabled) return { x, y, snappedX: false, snappedY: false };
  let nextX = x;
  let nextY = y;
  let snappedX = false;
  let snappedY = false;

  const guideX = nearestGuide(x, input.guides, "vertical", input.threshold);
  if (guideX !== null) {
    nextX = guideX;
    snappedX = true;
  } else if (input.grid.snap && input.grid.size > 0) {
    const candidate = Math.round(x / input.grid.size) * input.grid.size;
    if (Math.abs(candidate - x) <= input.threshold) {
      nextX = candidate;
      snappedX = true;
    }
  }

  const guideY = nearestGuide(y, input.guides, "horizontal", input.threshold);
  if (guideY !== null) {
    nextY = guideY;
    snappedY = true;
  } else if (input.grid.snap && input.grid.size > 0) {
    const candidate = Math.round(y / input.grid.size) * input.grid.size;
    if (Math.abs(candidate - y) <= input.threshold) {
      nextY = candidate;
      snappedY = true;
    }
  }

  return { x: nextX, y: nextY, snappedX, snappedY };
};

/** Snaps a rect's origin and size, which is what creation and resizing need. */
export const snapRect = (
  rect: { x: number; y: number; w: number; h: number },
  input: SnapInput
): { x: number; y: number; w: number; h: number } => {
  const origin = snapPoint(rect.x, rect.y, input);
  const corner = snapPoint(rect.x + rect.w, rect.y + rect.h, input);
  return {
    x: origin.x,
    y: origin.y,
    w: Math.max(1, corner.x - origin.x),
    h: Math.max(1, corner.y - origin.y),
  };
};
