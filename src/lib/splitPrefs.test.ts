import { describe, expect, it } from "vitest";
import {
  SPLIT_LAYOUT_KEY,
  SPLIT_SYNC_KEY,
  defaultSplitLayout,
  loadSplitLayout,
  loadSplitSync,
  sanitizeSplitLayout,
  saveSplitLayout,
  saveSplitSync,
} from "./splitPrefs";

class MemoryStorage implements Storage {
  private data = new Map<string, string>();
  get length() {
    return this.data.size;
  }
  clear() {
    this.data.clear();
  }
  getItem(key: string) {
    return this.data.get(key) ?? null;
  }
  key(index: number) {
    return Array.from(this.data.keys())[index] ?? null;
  }
  removeItem(key: string) {
    this.data.delete(key);
  }
  setItem(key: string, value: string) {
    this.data.set(key, value);
  }
}

describe("split preferences", () => {
  it("returns safe defaults for empty and corrupt storage", () => {
    const storage = new MemoryStorage();
    expect(loadSplitLayout(storage)).toEqual(defaultSplitLayout());
    storage.setItem(SPLIT_LAYOUT_KEY, "{broken");
    expect(loadSplitLayout(storage)).toEqual(defaultSplitLayout());
    storage.setItem(SPLIT_SYNC_KEY, "[]");
    expect(loadSplitSync(storage).zoom).toBe(true);
  });

  it("sanitizes ratios, sources and layout", () => {
    expect(
      sanitizeSplitLayout({ ratio: 500, layout: "diagonal", leftSource: "" })
    ).toMatchObject({
      ratio: 80,
      layout: "horizontal",
      leftSource: "original",
      rightSource: "current",
    });
    expect(sanitizeSplitLayout({ layout: "vertical", ratio: 30 }).layout).toBe(
      "vertical"
    );
  });

  it("round-trips layout and sync preferences", () => {
    const storage = new MemoryStorage();
    saveSplitLayout(
      { ratio: 65, mobile: true, leftSource: "current", rightSource: "original", layout: "vertical" },
      storage
    );
    expect(loadSplitLayout(storage)).toMatchObject({
      ratio: 65,
      mobile: true,
      leftSource: "current",
      rightSource: "original",
      layout: "vertical",
    });
    saveSplitSync({ zoom: false, pan: true, scroll: false, page: true }, storage);
    expect(loadSplitSync(storage)).toEqual({
      zoom: false,
      pan: true,
      scroll: false,
      page: true,
    });
  });
});
