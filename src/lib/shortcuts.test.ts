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
    expect(shortcutFor(key("o"))).toBe("tool.ocr");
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

describe("Russian (and other) keyboard layouts", () => {
  // On a Russian layout the produced character changes (z -> я, b -> и, …)
  // while the physical key and event.code stay the same. Shortcuts must follow
  // the physical key, otherwise Ctrl+Z silently stops working.
  const ru = (code: string, key: string, extra: Partial<KeyboardEvent> = {}) =>
    ({
      code,
      key,
      ctrlKey: false,
      metaKey: false,
      shiftKey: false,
      altKey: false,
      ...extra,
    }) as KeyboardEvent;

  it("keeps Ctrl+Z / Ctrl+Y working when the layout produces Cyrillic", () => {
    expect(shortcutFor(ru("KeyZ", "я", { ctrlKey: true }))).toBe("edit.undo");
    expect(shortcutFor(ru("KeyY", "н", { ctrlKey: true }))).toBe("edit.redo");
    expect(shortcutFor(ru("KeyZ", "Я", { ctrlKey: true, shiftKey: true }))).toBe("edit.redo");
    expect(shortcutFor(ru("KeyS", "ы", { ctrlKey: true }))).toBe("file.save");
    expect(shortcutFor(ru("KeyC", "с", { ctrlKey: true }))).toBe("edit.copy");
    expect(shortcutFor(ru("KeyV", "м", { ctrlKey: true }))).toBe("edit.paste");
    expect(shortcutFor(ru("KeyX", "ч", { ctrlKey: true }))).toBe("edit.cut");
    expect(shortcutFor(ru("KeyA", "ф", { ctrlKey: true }))).toBe("edit.selectAll");
  });

  it("maps tool keys by physical position (U/Г, B/И, C/С, K/Л …)", () => {
    expect(shortcutFor(ru("KeyU", "г"))).toBe("tool.shape-rect");
    expect(shortcutFor(ru("KeyB", "и"))).toBe("tool.brush");
    expect(shortcutFor(ru("KeyC", "с"))).toBe("tool.crop");
    expect(shortcutFor(ru("KeyK", "л"))).toBe("tool.split");
    expect(shortcutFor(ru("KeyV", "м"))).toBe("tool.select");
    expect(shortcutFor(ru("KeyT", "е"))).toBe("tool.text");
    expect(shortcutFor(ru("KeyO", "щ"))).toBe("tool.ocr");
    expect(shortcutFor(ru("KeyE", "у", { shiftKey: true }))).toBe("tool.inpaint");
    expect(shortcutFor(ru("KeyR", "к", { shiftKey: true }))).toBe("tool.ellipse-select");
  });

  it("still falls back to the produced key when event.code is missing", () => {
    expect(shortcutFor(ru("", "z", { ctrlKey: true }))).toBe("edit.undo");
    expect(shortcutFor(ru("", "u"))).toBe("tool.shape-rect");
  });
});

describe("Ctrl+Shift+D/G and archive import regression", () => {
  const event = (init: KeyboardEventInit) =>
    new KeyboardEvent("keydown", { bubbles: true, cancelable: true, ...init });

  it("keeps Split View and Ungroup separate from Duplicate and Group", () => {
    expect(shortcutFor(event({ key: "d", ctrlKey: true, shiftKey: true }))).toBe("view.split");
    expect(shortcutFor(event({ key: "d", ctrlKey: true }))).toBe("edit.duplicate");
    expect(shortcutFor(event({ key: "g", ctrlKey: true, shiftKey: true }))).toBe("edit.ungroup");
    expect(shortcutFor(event({ key: "g", ctrlKey: true }))).toBe("edit.group");
  });

  it("does not mix the two Shift combinations", () => {
    expect(shortcutFor(event({ key: "D", code: "KeyD", ctrlKey: true, shiftKey: true }))).not.toBe(
      "edit.duplicate"
    );
    expect(shortcutFor(event({ key: "G", code: "KeyG", ctrlKey: true, shiftKey: true }))).not.toBe(
      "edit.group"
    );
    expect(shortcutFor(event({ key: "d", code: "KeyD", ctrlKey: true, shiftKey: true }))).toBe(
      "view.split"
    );
    expect(shortcutFor(event({ key: "g", code: "KeyG", ctrlKey: true, shiftKey: true }))).toBe(
      "edit.ungroup"
    );
  });

  it("works on the Russian layout through physical key codes", () => {
    expect(
      shortcutFor(event({ key: "в", code: "KeyD", ctrlKey: true, shiftKey: true }))
    ).toBe("view.split");
    expect(
      shortcutFor(event({ key: "п", code: "KeyG", ctrlKey: true, shiftKey: true }))
    ).toBe("edit.ungroup");
  });

  it("maps Ctrl+Shift+I to archive import without stealing Ctrl+I", () => {
    expect(shortcutFor(event({ key: "i", ctrlKey: true, shiftKey: true }))).toBe(
      "file.openArchive"
    );
    expect(shortcutFor(event({ key: "i", ctrlKey: true }))).toBe("edit.italic");
    expect(shortcutFor(event({ key: "i", shiftKey: true }))).not.toBe("file.openArchive");
  });

  it("returns exactly one command for a single key press", () => {
    const pressed = event({ key: "d", ctrlKey: true, shiftKey: true });
    const first = shortcutFor(pressed);
    const second = shortcutFor(pressed);
    expect(first).toBe(second);
    expect([first]).toEqual(["view.split"]);
  });
});

describe("AltGr and Alt combinations", () => {
  const event = (init: KeyboardEventInit) =>
    new KeyboardEvent("keydown", { bubbles: true, cancelable: true, ...init });

  it("ignores Ctrl+Alt combinations produced by AltGr", () => {
    expect(shortcutFor(event({ key: "i", ctrlKey: true, altKey: true }))).toBeNull();
    expect(shortcutFor(event({ key: "z", ctrlKey: true, altKey: true }))).toBeNull();
    expect(shortcutFor(event({ key: "s", ctrlKey: true, altKey: true }))).toBeNull();
  });

  it("ignores Alt+letter tool keys", () => {
    expect(shortcutFor(event({ key: "b", altKey: true }))).toBeNull();
    expect(shortcutFor(event({ key: "t", altKey: true }))).toBeNull();
  });
});

describe("multi-window shortcuts", () => {
  it("maps window commands without stealing editor shortcuts", () => {
    expect(shortcutFor(key("n", { ctrlKey: true, shiftKey: true }))).toBe("window.new");
    expect(shortcutFor(key("p", { ctrlKey: true, shiftKey: true }))).toBe("window.page");
    expect(shortcutFor(key("m", { ctrlKey: true, shiftKey: true }))).toBe("window.original");
    expect(shortcutFor(key("t", { ctrlKey: true, shiftKey: true }))).toBe("window.translation");
    expect(shortcutFor(key("w", { ctrlKey: true, shiftKey: true }))).toBe("window.close");
    expect(shortcutFor(key("0", { ctrlKey: true, shiftKey: true }))).toBe("window.syncZoom");
    expect(shortcutFor(key("9", { ctrlKey: true, shiftKey: true }))).toBe("window.syncPan");
  });

  it("keeps Ctrl+Shift+D and Ctrl+Shift+G for the editor", () => {
    expect(shortcutFor(key("d", { ctrlKey: true, shiftKey: true }))).toBe("view.split");
    expect(shortcutFor(key("g", { ctrlKey: true, shiftKey: true }))).toBe("edit.ungroup");
    expect(shortcutFor(key("n", { ctrlKey: true }))).toBe("file.new");
    expect(shortcutFor(key("0", { ctrlKey: true }))).toBe("view.fit");
  });

  it("cycles windows with Ctrl+Tab only without Shift", () => {
    expect(shortcutFor(key("Tab", { ctrlKey: true }))).toBe("window.next");
    expect(shortcutFor(key("Tab", { ctrlKey: true, shiftKey: true }))).toBeNull();
  });

  it("never treats Alt-based window combinations as commands", () => {
    expect(shortcutFor(key("n", { ctrlKey: true, altKey: true }))).toBeNull();
    expect(shortcutFor(key("p", { ctrlKey: true, altKey: true }))).toBeNull();
  });
});
