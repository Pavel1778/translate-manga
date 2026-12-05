import { describe, expect, it } from "vitest";
import type { Item } from "../types";
import {
  itemSelectable,
  normalizeSelection,
  rectFromPoints,
  rectsIntersect,
  selectInRect,
  toggleSelection,
} from "./selection";

const text = (id: string, x: number, y: number, w = 100, h = 50): Item => ({
  id,
  kind: "text",
  x,
  y,
  w,
  h,
  rotation: 0,
  text: id,
  fontFamily: "sans",
  fontSize: 20,
  bold: false,
  italic: false,
  color: "#000",
  strokeColor: "#fff",
  strokeWidth: 0,
  shadow: false,
  align: "center",
  lineSpacing: 1.1,
  letterSpacing: 0,
  bgColor: "#fff",
  bgAlpha: 0,
  layer: "text",
});

describe("rectFromPoints", () => {
  it("normalizes reverse drags", () => {
    expect(rectFromPoints({ x: 10, y: 10 }, { x: 2, y: 4 })).toEqual({
      x: 2,
      y: 4,
      w: 8,
      h: 6,
    });
  });
});

describe("rectsIntersect", () => {
  it("detects overlap and rejects touching edges", () => {
    expect(
      rectsIntersect({ x: 0, y: 0, w: 10, h: 10 }, { x: 5, y: 5, w: 10, h: 10 })
    ).toBe(true);
    expect(
      rectsIntersect({ x: 0, y: 0, w: 10, h: 10 }, { x: 10, y: 0, w: 10, h: 10 })
    ).toBe(false);
  });
});

describe("selectInRect", () => {
  it("selects only visible unlocked items", () => {
    const items = [
      text("a", 0, 0),
      { ...text("b", 30, 30), locked: true } as Item,
      { ...text("c", 40, 40), visible: false } as Item,
      text("d", 500, 500),
    ];
    expect(selectInRect(items, { x: 0, y: 0, w: 200, h: 200 })).toEqual(["a"]);
  });

  it("keeps the existing selection when additive", () => {
    const items = [text("a", 0, 0), text("b", 300, 0)];
    expect(
      selectInRect(items, { x: 250, y: 0, w: 200, h: 100 }, ["a"])
    ).toEqual(["a", "b"]);
  });
});

describe("toggleSelection", () => {
  it("replaces selection without modifiers", () => {
    expect(toggleSelection(["a", "b"], "c", false)).toEqual(["c"]);
  });

  it("adds and removes with modifier", () => {
    expect(toggleSelection(["a"], "b", true)).toEqual(["a", "b"]);
    expect(toggleSelection(["a", "b"], "a", true)).toEqual(["b"]);
  });
});

describe("normalizeSelection", () => {
  it("drops missing, hidden and locked items", () => {
    const items = [
      text("a", 0, 0),
      { ...text("b", 0, 0), locked: true } as Item,
      { ...text("c", 0, 0), visible: false } as Item,
    ];
    expect(normalizeSelection(["a", "b", "c", "missing"], items)).toEqual(["a"]);
  });

  it("treats undefined visible/locked as selectable", () => {
    expect(itemSelectable(text("a", 0, 0))).toBe(true);
  });
});
