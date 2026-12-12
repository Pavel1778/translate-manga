import { describe, expect, it } from "vitest";
import { buildDirtySnapshot, isDirtySnapshot } from "./dirtyState";

const base = {
  doc: { rev: 3, width: 800, height: 1920, pages: 3, title: "Глава" },
  items: [{ id: "text-1", text: "Привет" }],
  groups: [],
  layerList: [{ id: "text", visible: true }],
  layers: { original: true, clean: true, shapes: true, text: true },
  ocr: [],
  translations: [],
  glossary: [],
  versions: [],
  meta: { title: "Глава" },
};

describe("dirty state", () => {
  it("is clean when the current snapshot equals the saved one", () => {
    const saved = buildDirtySnapshot(base);
    expect(isDirtySnapshot(saved, buildDirtySnapshot(base))).toBe(false);
  });

  it("is dirty after a content change", () => {
    const saved = buildDirtySnapshot(base);
    const changed = { ...base, items: [{ id: "text-1", text: "Привет!" }] };
    expect(isDirtySnapshot(saved, buildDirtySnapshot(changed))).toBe(true);
  });

  it("is clean again after undo restores the saved snapshot", () => {
    const saved = buildDirtySnapshot(base);
    const changed = { ...base, items: [{ id: "text-1", text: "Привет!" }] };
    expect(isDirtySnapshot(saved, buildDirtySnapshot(changed))).toBe(true);
    expect(isDirtySnapshot(saved, buildDirtySnapshot(base))).toBe(false);
  });

  it("is dirty again after redo", () => {
    const saved = buildDirtySnapshot(base);
    const changed = { ...base, items: [{ id: "text-1", text: "Привет!" }] };
    expect(isDirtySnapshot(saved, buildDirtySnapshot(changed))).toBe(true);
  });

  it("treats a new save as a new baseline", () => {
    const firstSave = buildDirtySnapshot(base);
    const changed = { ...base, items: [{ id: "text-1", text: "Привет!" }] };
    const secondSave = buildDirtySnapshot(changed);
    expect(isDirtySnapshot(firstSave, secondSave)).toBe(true);
    expect(isDirtySnapshot(secondSave, buildDirtySnapshot(changed))).toBe(false);
    expect(isDirtySnapshot(secondSave, buildDirtySnapshot(base))).toBe(true);
  });

  it("is dirty when a raster revision changed", () => {
    const saved = buildDirtySnapshot(base);
    const cropped = { ...base, doc: { ...base.doc, rev: 4, height: 1500 } };
    expect(isDirtySnapshot(saved, buildDirtySnapshot(cropped))).toBe(true);
  });

  it("is dirty when there is no saved baseline", () => {
    expect(isDirtySnapshot(null, buildDirtySnapshot(base))).toBe(true);
  });
});
