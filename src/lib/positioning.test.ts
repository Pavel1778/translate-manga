import { describe, expect, it } from "vitest";
import {
  DEFAULT_GRID,
  createGuide,
  moveGuide,
  nearestGuide,
  removeGuide,
  snapPoint,
  snapRect,
} from "./positioning";

const grid = { enabled: true, size: 20, snap: true };

describe("guides", () => {
  it("creates, moves and removes guides", () => {
    const guide = createGuide("vertical", 100.4);
    expect(guide.position).toBe(100);
    const moved = moveGuide([guide], guide.id, 42.6);
    expect(moved[0].position).toBe(43);
    expect(removeGuide(moved, guide.id)).toHaveLength(0);
  });

  it("finds the nearest guide of the requested orientation", () => {
    const guides = [createGuide("vertical", 50), createGuide("horizontal", 80)];
    expect(nearestGuide(53, guides, "vertical", 6)).toBe(50);
    expect(nearestGuide(53, guides, "horizontal", 6)).toBeNull();
  });
});

describe("snapping", () => {
  it("snaps to the grid inside the threshold", () => {
    const result = snapPoint(41, 78, { grid, guides: [], threshold: 6 });
    expect(result).toEqual({ x: 40, y: 80, snappedX: true, snappedY: true });
  });

  it("does not snap outside the threshold", () => {
    const result = snapPoint(49, 51, { grid, guides: [], threshold: 4 });
    expect(result.x).toBe(49);
    expect(result.y).toBe(51);
  });

  it("prefers guides over the grid", () => {
    const guides = [createGuide("vertical", 47)];
    const result = snapPoint(45, 0, { grid, guides, threshold: 5 });
    expect(result.x).toBe(47);
    expect(result.snappedX).toBe(true);
  });

  it("can be disabled temporarily", () => {
    const result = snapPoint(41, 78, { grid, guides: [], threshold: 6, disabled: true });
    expect(result).toEqual({ x: 41, y: 78, snappedX: false, snappedY: false });
  });

  it("snaps rect corners", () => {
    const result = snapRect({ x: 39, y: 39, w: 42, h: 42 }, {
      grid: { ...DEFAULT_GRID, snap: true, size: 20 },
      guides: [],
      threshold: 3,
    });
    expect(result).toEqual({ x: 40, y: 40, w: 40, h: 40 });
  });
});
