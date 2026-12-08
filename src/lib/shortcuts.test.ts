import { describe, expect, it } from "vitest";
import { isTypingTarget, shortcutFor } from "./shortcuts";

const key = (value: string, options: Partial<KeyboardEvent> = {}) =>
  ({
    key: value,
    ctrlKey: false,
    metaKey: false,
    shiftKey: false,
    altKey: false,
    ...options,
  }) as KeyboardEvent;

describe("shortcuts", () => {
  it("maps standard editing shortcuts", () => {
    expect(shortcutFor(key("z", { ctrlKey: true }))).toBe("edit.undo");
    expect(shortcutFor(key("z", { ctrlKey: true, shiftKey: true }))).toBe("edit.redo");
    expect(shortcutFor(key("y", { ctrlKey: true }))).toBe("edit.redo");
    expect(shortcutFor(key("s", { ctrlKey: true }))).toBe("file.save");
    expect(shortcutFor(key("s", { ctrlKey: true, shiftKey: true }))).toBe("file.saveAs");
    expect(shortcutFor(key("o", { ctrlKey: true }))).toBe("file.open");
    expect(shortcutFor(key("a", { ctrlKey: true }))).toBe("edit.selectAll");
    expect(shortcutFor(key("x", { ctrlKey: true }))).toBe("edit.cut");
    expect(shortcutFor(key("b", { ctrlKey: true }))).toBe("edit.bold");
    expect(shortcutFor(key("i", { ctrlKey: true }))).toBe("edit.italic");
    expect(shortcutFor(key("u", { ctrlKey: true }))).toBe("edit.underline");
    expect(shortcutFor(key("d", { ctrlKey: true }))).toBe("edit.duplicate");
    expect(shortcutFor(key("d", { ctrlKey: true, shiftKey: true }))).toBe("view.split");
    expect(shortcutFor(key("g", { ctrlKey: true }))).toBe("edit.group");
    expect(shortcutFor(key("g", { ctrlKey: true, shiftKey: true }))).toBe("edit.ungroup");
    expect(shortcutFor(key("Delete"))).toBe("edit.delete");
    expect(shortcutFor(key("Backspace"))).toBe("edit.delete");
  });

  it("maps tool keys", () => {
    expect(shortcutFor(key("v"))).toBe("tool.select");
    expect(shortcutFor(key("b"))).toBe("tool.brush");
    expect(shortcutFor(key("e"))).toBe("tool.eraser");
    expect(shortcutFor(key("E", { shiftKey: true }))).toBe("tool.inpaint");
    expect(shortcutFor(key("r"))).toBe("tool.rect");
    expect(shortcutFor(key("R", { shiftKey: true }))).toBe("tool.ellipse-select");
    expect(shortcutFor(key("l"))).toBe("tool.lasso");
    expect(shortcutFor(key("c"))).toBe("tool.crop");
    expect(shortcutFor(key("k"))).toBe("tool.split");
    expect(shortcutFor(key("t"))).toBe("tool.text");
  });

  it("does not treat Ctrl+1 as a tool shortcut", () => {
    expect(shortcutFor(key("1", { ctrlKey: true }))).toBe("view.actual");
    expect(shortcutFor(key("1"))).toBe("tool.shape-rect");
  });

  it("ignores unknown keys", () => {
    expect(shortcutFor(key("q"))).toBeNull();
    expect(shortcutFor(key("Shift", { shiftKey: true }))).toBeNull();
  });

  it("detects text inputs", () => {
    const input = document.createElement("input");
    const textarea = document.createElement("textarea");
    const div = document.createElement("div");
    const editable = document.createElement("div");
    editable.setAttribute("contenteditable", "true");
    expect(isTypingTarget(input)).toBe(true);
    expect(isTypingTarget(textarea)).toBe(true);
    expect(isTypingTarget(editable)).toBe(true);
    expect(isTypingTarget(div)).toBe(false);
    expect(isTypingTarget(null)).toBe(false);
  });
});

describe("redo and navigation keys", () => {
  const key = (init: KeyboardEventInit) =>
    new KeyboardEvent("keydown", { bubbles: true, cancelable: true, ...init });

  it("maps Ctrl+Y to redo", () => {
    expect(shortcutFor(key({ key: "y", ctrlKey: true }))).toBe("edit.redo");
  });

  it("maps Ctrl+Shift+Z to redo as well", () => {
    expect(shortcutFor(key({ key: "z", ctrlKey: true, shiftKey: true }))).toBe("edit.redo");
  });

  it("leaves arrows and paging to the navigation handler", () => {
    for (const value of ["ArrowDown", "ArrowUp", "PageDown", "PageUp", "Home", "End"]) {
      expect(shortcutFor(key({ key: value }))).toBeNull();
    }
  });

  it("does not turn a plain letter into a shortcut while typing", () => {
    const input = document.createElement("input");
    expect(isTypingTarget(input)).toBe(true);
    const area = document.createElement("textarea");
    expect(isTypingTarget(area)).toBe(true);
    expect(isTypingTarget(document.createElement("div"))).toBe(false);
  });
});
