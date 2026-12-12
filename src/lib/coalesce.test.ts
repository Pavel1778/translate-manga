import { describe, expect, it } from "vitest";
import { COALESCE_WINDOW_MS, shouldCoalesce } from "./historyCoalesce";
import type { HistoryEntry } from "../types";

const vector: HistoryEntry = { type: "vector", before: [], after: [], label: "Стиль" };
const raster: HistoryEntry = { type: "raster", label: "Обрезка" };
const rasterVector: HistoryEntry = {
  type: "raster-vector",
  before: [],
  after: [],
  label: "Обрезка",
};

describe("history coalescing", () => {
  const key = "item-1:fontSize:Стиль текста";
  const mark = { key, at: 1000, index: 2 };

  it("merges rapid edits of the same property and entry", () => {
    expect(shouldCoalesce(mark, key, 1200, vector, 2)).toBe(true);
  });

  it("does not merge after another history entry was pushed", () => {
    // The unrelated operation moved history.index from 2 to 3.
    expect(shouldCoalesce(mark, key, 1200, vector, 3)).toBe(false);
  });

  it("pushes a new entry after the window closes", () => {
    expect(
      shouldCoalesce(mark, key, 1000 + COALESCE_WINDOW_MS + 1, vector, 2)
    ).toBe(false);
  });

  it("pushes a new entry for a different item or property", () => {
    expect(shouldCoalesce(mark, "item-2:fontSize:x", 1100, vector, 2)).toBe(false);
  });

  it("never merges into a raster or raster-vector entry", () => {
    expect(shouldCoalesce(mark, key, 1100, raster, 2)).toBe(false);
    expect(shouldCoalesce(mark, key, 1100, rasterVector, 2)).toBe(false);
  });

  it("pushes when there is no previous entry at all", () => {
    expect(shouldCoalesce(null, key, 1100, vector, 2)).toBe(false);
    expect(shouldCoalesce(mark, key, 1100, undefined, 2)).toBe(false);
  });
});
