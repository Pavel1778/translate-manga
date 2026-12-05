import { describe, expect, it } from "vitest";
import type { Item, ItemGroup } from "../types";
import {
  expandSelectionWithGroups,
  groupSelection,
  pruneGroups,
  ungroupSelection,
} from "./grouping";

const item = (id: string, extra: Partial<Item> = {}): Item =>
  ({
    id,
    kind: "text",
    x: 0,
    y: 0,
    w: 10,
    h: 10,
    rotation: 0,
    text: id,
    fontFamily: "sans",
    fontSize: 12,
    bold: false,
    italic: false,
    color: "#000",
    strokeColor: "#fff",
    strokeWidth: 0,
    shadow: false,
    align: "center",
    lineSpacing: 1,
  letterSpacing: 0,
    bgColor: "#fff",
    bgAlpha: 0,
    layer: "text",
    ...extra,
  }) as Item;

describe("groupSelection", () => {
  it("groups two or more items with a stable id", () => {
    const items = [item("a"), item("b"), item("c")];
    const result = groupSelection(items, ["a", "b"], [], {
      makeId: () => "g1",
      now: 1,
    });
    expect(result.group).toEqual({
      id: "g1",
      name: "Группа 1",
      itemIds: ["a", "b"],
      createdAt: 1,
    });
    expect(result.items.map((value) => value.groupId)).toEqual(["g1", "g1", undefined]);
  });

  it("refuses to group fewer than two items", () => {
    const items = [item("a")];
    const result = groupSelection(items, ["a"], []);
    expect(result.group).toBeNull();
    expect(result.items).toEqual(items);
  });

  it("moves items out of an old group and drops it when empty", () => {
    const items = [item("a", { groupId: "old" }), item("b", { groupId: "old" })];
    const groups: ItemGroup[] = [
      { id: "old", name: "Old", itemIds: ["a", "b"], createdAt: 0 },
    ];
    const result = groupSelection(items, ["a", "b"], groups, {
      makeId: () => "new",
    });
    expect(result.groups.map((group) => group.id)).toEqual(["new"]);
  });
});

describe("ungroupSelection", () => {
  it("clears membership and removes the group", () => {
    const items = [item("a", { groupId: "g" }), item("b", { groupId: "g" })];
    const groups: ItemGroup[] = [
      { id: "g", name: "G", itemIds: ["a", "b"], createdAt: 0 },
    ];
    const result = ungroupSelection(items, groups, ["g"]);
    expect(result.items.every((value) => value.groupId === null)).toBe(true);
    expect(result.groups).toEqual([]);
  });
});

describe("expandSelectionWithGroups", () => {
  it("adds all members of a touched group", () => {
    const items = [
      item("a", { groupId: "g" }),
      item("b", { groupId: "g" }),
      item("c"),
    ];
    expect(expandSelectionWithGroups(items, ["a"]).sort()).toEqual(["a", "b"]);
    expect(expandSelectionWithGroups(items, ["c"])).toEqual(["c"]);
  });
});

describe("pruneGroups", () => {
  it("drops missing members and groups below two members", () => {
    const groups: ItemGroup[] = [
      { id: "keep", name: "K", itemIds: ["a", "b", "gone"], createdAt: 0 },
      { id: "drop", name: "D", itemIds: ["a"], createdAt: 0 },
    ];
    expect(pruneGroups(groups, [item("a"), item("b")])).toEqual([
      { id: "keep", name: "K", itemIds: ["a", "b"], createdAt: 0 },
    ]);
  });
});
