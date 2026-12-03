import { describe, expect, it } from "vitest";
import type { Item } from "../types";
import { alignItems, distributeItems, reorderItems } from "./ordering";

const box = (id: string, x: number, y: number, w = 100, h = 50): Item =>
  ({
    id,
    kind: "rect",
    x,
    y,
    w,
    h,
    rotation: 0,
    fill: "#fff",
    stroke: "#000",
    strokeWidth: 1,
    radius: 0,
    opacity: 1,
    layer: "shapes",
  }) as Item;

const ids = (items: Item[]) => items.map((item) => item.id);

describe("reorderItems", () => {
  const items = [box("a", 0, 0), box("b", 0, 0), box("c", 0, 0), box("d", 0, 0)];

  it("moves to front and back", () => {
    expect(ids(reorderItems(items, ["b"], "front"))).toEqual(["a", "c", "d", "b"]);
    expect(ids(reorderItems(items, ["c"], "back"))).toEqual(["c", "a", "b", "d"]);
  });

  it("moves one step forward and backward", () => {
    expect(ids(reorderItems(items, ["a"], "forward"))).toEqual(["b", "a", "c", "d"]);
    expect(ids(reorderItems(items, ["d"], "backward"))).toEqual(["a", "b", "d", "c"]);
  });

  it("keeps relative order of a multi-selection", () => {
    expect(ids(reorderItems(items, ["a", "c"], "front"))).toEqual(["b", "d", "a", "c"]);
  });
});

describe("alignItems", () => {
  it("aligns left edges without touching other items", () => {
    const items = [box("a", 10, 0), box("b", 60, 20), box("c", 300, 300)];
    const result = alignItems(items, ["a", "b"], "left");
    expect(result[0].x).toBe(10);
    expect(result[1].x).toBe(10);
    expect(result[2].x).toBe(300);
  });

  it("aligns centers and bottoms", () => {
    const items = [box("a", 0, 0, 100, 50), box("b", 100, 100, 50, 50)];
    const centered = alignItems(items, ["a", "b"], "center-x");
    expect(centered[0].x).toBe(25);
    expect(centered[1].x).toBe(50);
    const bottom = alignItems(items, ["a", "b"], "bottom");
    expect(bottom[0].y).toBe(100);
    expect(bottom[1].y).toBe(100);
  });
});

describe("distributeItems", () => {
  it("spaces centers evenly between the outer items", () => {
    const items = [box("a", 0, 0, 10, 10), box("b", 20, 0, 10, 10), box("c", 100, 0, 10, 10)];
    const result = distributeItems(items, ["a", "b", "c"], "x");
    expect(result[0].x).toBe(0);
    expect(result[1].x + result[1].w / 2).toBe(55);
    expect(result[2].x).toBe(100);
  });

  it("needs at least three items", () => {
    const items = [box("a", 0, 0), box("b", 20, 0)];
    expect(distributeItems(items, ["a", "b"], "x")).toEqual(items);
  });
});
