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

  it("merges rapid edits of the same property", () => {
    expect(shouldCoalesce({ key, at: 1000 }, key, 1200, vector)).toBe(true);
  });

  it("pushes a new entry after the window closes", () => {
    expect(shouldCoalesce({ key, at: 1000 }, key, 1000 + COALESCE_WINDOW_MS + 1, vector)).toBe(
      false
    );
  });

  it("pushes a new entry for a different item or property", () => {
    expect(shouldCoalesce({ key, at: 1000 }, "item-2:fontSize:x", 1100, vector)).toBe(false);
  });

  it("never merges into a raster or raster-vector entry", () => {
    // Merging here would drop the vector change from the history entirely.
    expect(shouldCoalesce({ key, at: 1000 }, key, 1100, raster)).toBe(false);
    expect(shouldCoalesce({ key, at: 1000 }, key, 1100, rasterVector)).toBe(false);
  });

  it("pushes when there is no previous entry at all", () => {
    expect(shouldCoalesce(null, key, 1100, vector)).toBe(false);
    expect(shouldCoalesce({ key, at: 1000 }, key, 1100, undefined)).toBe(false);
  });
});
