import { describe, expect, it } from "vitest";
import { nudgeDelta, toolForShortcut } from "./shortcuts";

describe("toolForShortcut", () => {
  it("maps every tool key", () => {
    expect(toolForShortcut("v")).toBe("select");
    expect(toolForShortcut("b")).toBe("brush");
    expect(toolForShortcut("x")).toBe("eraser");
    expect(toolForShortcut("f")).toBe("fill");
    expect(toolForShortcut("5")).toBe("arrow");
    expect(toolForShortcut("6")).toBe("polygon");
    expect(toolForShortcut("c")).toBe("crop");
  });

  it("is case insensitive and ignores unknown keys", () => {
    expect(toolForShortcut("T")).toBe("text");
    expect(toolForShortcut("q")).toBeNull();
  });
});

describe("nudgeDelta", () => {
  it("moves by one pixel", () => {
    expect(nudgeDelta("ArrowLeft", false)).toEqual([-1, 0]);
    expect(nudgeDelta("ArrowDown", false)).toEqual([0, 1]);
  });

  it("moves by ten pixels with shift", () => {
    expect(nudgeDelta("ArrowRight", true)).toEqual([10, 0]);
    expect(nudgeDelta("ArrowUp", true)).toEqual([0, -10]);
  });

  it("ignores other keys", () => {
    expect(nudgeDelta("a", false)).toBeNull();
  });
});
