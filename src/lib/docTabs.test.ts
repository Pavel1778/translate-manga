import { describe, expect, it } from "vitest";
import {
  anyDirty,
  nextActiveTab,
  removeTab,
  tabLabel,
  upsertTab,
  type DocTab,
} from "./docTabs";

const tab = (id: string, dirty = false): DocTab => ({
  id,
  title: `Doc ${id}`,
  kind: "project",
  dirty,
});

describe("docTabs", () => {
  it("upserts preserving order and updating in place", () => {
    const tabs = [tab("a"), tab("b")];
    expect(upsertTab(tabs, { ...tab("b"), dirty: true }).map((t) => t.dirty)).toEqual([
      false,
      true,
    ]);
    const added = upsertTab(tabs, tab("c"));
    expect(added.map((t) => t.id)).toEqual(["a", "b", "c"]);
  });

  it("removes a tab", () => {
    expect(removeTab([tab("a"), tab("b")], "a").map((t) => t.id)).toEqual(["b"]);
  });

  it("truncates long titles to a single line", () => {
    expect(tabLabel("Короткое имя")).toBe("Короткое имя");
    const long = "Очень длинное название главы манги с продолжением";
    const label = tabLabel(long, 12);
    expect(label.length).toBeLessThanOrEqual(12);
    expect(label.endsWith("…")).toBe(true);
    expect(tabLabel("   ")).toBe("Без названия");
  });

  it("picks the neighbour tab when closing", () => {
    const tabs = [tab("a"), tab("b"), tab("c")];
    expect(nextActiveTab(tabs, "b")).toBe("c");
    expect(nextActiveTab(tabs, "c")).toBe("b");
    expect(nextActiveTab([tab("a")], "a")).toBeNull();
  });

  it("detects dirty tabs", () => {
    expect(anyDirty([tab("a"), tab("b", true)])).toBe(true);
    expect(anyDirty([tab("a")])).toBe(false);
  });
});
