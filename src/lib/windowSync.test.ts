import { describe, expect, it } from "vitest";
import {
  DEFAULT_SYNC,
  alignToPage,
  clampRatio,
  fitPageWidth,
  mirrorViewport,
  pageHeightAt,
  pageOffset,
  pageTopPan,
  sanitizeSyncPrefs,
} from "./windowSync";

const sync = (patch: Partial<typeof DEFAULT_SYNC> = {}) => ({
  ...DEFAULT_SYNC,
  ...patch,
});

describe("window sync", () => {
  it("sanitizes sync preferences and keeps explicit false values", () => {
    expect(sanitizeSyncPrefs(null)).toEqual(DEFAULT_SYNC);
    expect(sanitizeSyncPrefs({ zoom: false, page: false })).toMatchObject({
      zoom: false,
      pan: true,
      scroll: true,
      page: false,
    });
  });

  it("mirrors zoom and keeps pan when the target zoom changes with sync", () => {
    const next = mirrorViewport(
      { x: 100, y: 50, zoom: 2 },
      { x: 0, y: 0, zoom: 1 },
      sync()
    );
    expect(next.zoom).toBe(2);
    expect(next.x).toBe(100);
    expect(next.y).toBe(50);
  });

  it("scales pan by the zoom ratio when zoom sync is off", () => {
    const next = mirrorViewport(
      { x: 100, y: 50, zoom: 2 },
      { x: 0, y: 0, zoom: 1 },
      sync({ zoom: false })
    );
    expect(next.zoom).toBe(1);
    expect(next.x).toBe(50);
    expect(next.y).toBe(25);
  });

  it("keeps the target zoom when zoom sync is off", () => {
    const next = mirrorViewport(
      { x: 100, y: 50, zoom: 2 },
      { x: 7, y: 9, zoom: 0.5 },
      sync({ zoom: false, pan: false, scroll: false })
    );
    expect(next).toEqual({ x: 7, y: 9, zoom: 0.5 });
  });

  it("syncs only vertical scroll when pan is off", () => {
    const next = mirrorViewport(
      { x: 100, y: 50, zoom: 2 },
      { x: 7, y: 9, zoom: 1 },
      sync({ zoom: false, pan: false, scroll: true })
    );
    expect(next.x).toBe(7);
    expect(next.y).toBe(25);
    expect(next.zoom).toBe(1);
  });

  it("leaves the target untouched when every flag is off", () => {
    const target = { x: 7, y: 9, zoom: 0.5 };
    const next = mirrorViewport(
      { x: 100, y: 50, zoom: 2 },
      target,
      sync({ zoom: false, pan: false, scroll: false, page: false })
    );
    expect(next).toEqual(target);
  });

  it("aligns the top of a page inside the pane", () => {
    expect(pageTopPan(1000, 0.5)).toBe(24 - 500);
    expect(alignToPage({ x: 5, y: 0, zoom: 0.5 }, 1000)).toEqual({
      x: 5,
      y: -476,
      zoom: 0.5,
    });
  });

  it("fits a page width and clamps extreme zooms", () => {
    expect(fitPageWidth(800, 848)).toBeCloseTo(1);
    expect(fitPageWidth(10, 848)).toBe(8);
    expect(clampRatio(5)).toBe(20);
    expect(clampRatio(95)).toBe(80);
    expect(clampRatio(Number.NaN)).toBe(50);
  });

  it("reads page offsets and heights safely", () => {
    const pages = [
      { y: 0, height: 1000 },
      { y: 1000, height: 1200 },
    ];
    expect(pageOffset(pages, 1)).toBe(1000);
    expect(pageOffset(pages, 99)).toBe(1000);
    expect(pageOffset([], 0)).toBe(0);
    expect(pageHeightAt(pages, 1)).toBe(1200);
    expect(pageHeightAt([], 0)).toBe(1);
  });
});
