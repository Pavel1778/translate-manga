import { describe, expect, it } from "vitest";
import { pushHistoryState, redoHistoryState, undoHistoryState } from "./history";
import type { HistoryEntry, OcrRegion } from "../types";

const vector = (label: string, n: number): HistoryEntry => ({
  type: "vector",
  before: [],
  after: [],
  label: `${label}-${n}`,
});

describe("history ordering", () => {
  it("restores OCR region snapshots across undo and redo", () => {
    const region = (x: number): OcrRegion => ({
      id: "r",
      pageIndex: 0,
      x,
      y: 0,
      w: 10,
      h: 10,
      text: "t",
      confidence: 90,
      language: "chi_auto",
      order: 0,
    });
    const moved: HistoryEntry = {
      type: "vector",
      before: [],
      after: [],
      beforeOcr: [region(10)],
      afterOcr: [region(50)],
      label: "Перемещение OCR-региона",
    };
    let state = pushHistoryState({ entries: [], index: 0 }, moved);
    const undone = undoHistoryState(state);
    expect(undone?.entry.type).toBe("vector");
    if (undone?.entry.type === "vector") {
      expect(undone.entry.beforeOcr?.[0].x).toBe(10);
    }
    const redone = redoHistoryState(undone!.state);
    if (redone?.entry.type === "vector") {
      expect(redone.entry.afterOcr?.[0].x).toBe(50);
    }
  });
  it("keeps undo and redo in lockstep", () => {
    let state = { entries: [] as HistoryEntry[], index: 0 };
    state = pushHistoryState(state, vector("a", 1));
    state = pushHistoryState(state, vector("b", 2));
    state = pushHistoryState(state, vector("c", 3));
    expect(state.index).toBe(3);

    const first = undoHistoryState(state);
    expect(first?.entry.label).toBe("c-3");
    const second = undoHistoryState(first!.state);
    expect(second?.entry.label).toBe("b-2");

    const redo = redoHistoryState(second!.state);
    expect(redo?.entry.label).toBe("b-2");
    const redo2 = redoHistoryState(redo!.state);
    expect(redo2?.entry.label).toBe("c-3");
  });

  it("never redoes past the end or undoes before the start", () => {
    let state = { entries: [] as HistoryEntry[], index: 0 };
    expect(undoHistoryState(state)).toBeNull();
    expect(redoHistoryState(state)).toBeNull();
    state = pushHistoryState(state, vector("a", 1));
    expect(redoHistoryState(state)).toBeNull();
  });

  it("drops the redo tail when a new action follows undo", () => {
    let state = { entries: [] as HistoryEntry[], index: 0 };
    state = pushHistoryState(state, vector("a", 1));
    state = pushHistoryState(state, vector("b", 2));
    const undone = undoHistoryState(state)!;
    const pushed = pushHistoryState(undone.state, vector("c", 3));
    expect(pushed.entries.map((entry) => entry.label)).toEqual(["a-1", "c-3"]);
    expect(pushed.index).toBe(2);
    expect(redoHistoryState(pushed)).toBeNull();
  });

  it("trims to the limit without breaking the index", () => {
    let state = { entries: [] as HistoryEntry[], index: 0 };
    for (let i = 0; i < 80; i += 1) state = pushHistoryState(state, vector("x", i), 60);
    expect(state.entries.length).toBe(60);
    expect(state.index).toBe(60);
    expect(state.entries[59].label).toBe("x-79");
  });
});

describe("interleaved raster and vector history", () => {
  const raster = (label: string): HistoryEntry => ({ type: "raster", label });
  const rasterVector = (label: string): HistoryEntry => ({
    type: "raster-vector",
    before: [],
    after: [],
    label,
  });

  it("brush -> shape -> undo removes the shape and keeps the brush", () => {
    let state = { entries: [] as HistoryEntry[], index: 0 };
    state = pushHistoryState(state, raster("Кисть"));
    state = pushHistoryState(state, vector("Фигура", 1));
    // The first undo targets the vector entry; it must not be a raster undo.
    const undone = undoHistoryState(state)!;
    expect(undone.entry.type).toBe("vector");
    expect(undone.entry.label).toBe("Фигура-1");
    // The brush entry is still there to be undone next.
    const undone2 = undoHistoryState(undone.state)!;
    expect(undone2.entry.type).toBe("raster");
    expect(undone2.entry.label).toBe("Кисть");
  });

  it("raster page op -> undo restores the combined step in one press", () => {
    let state = { entries: [] as HistoryEntry[], index: 0 };
    state = pushHistoryState(state, rasterVector("Обрезка области"));
    const undone = undoHistoryState(state)!;
    // A raster-vector entry is undone as one step (raster + OCR/translations).
    expect(undone.entry.type).toBe("raster-vector");
    expect(undone.state.index).toBe(0);
  });

  it("redo replays the exact undone action across mixed types", () => {
    let state = { entries: [] as HistoryEntry[], index: 0 };
    state = pushHistoryState(state, raster("Кисть"));
    state = pushHistoryState(state, rasterVector("Поворот"));
    state = pushHistoryState(state, vector("Текст", 1));
    const u1 = undoHistoryState(state)!;
    const u2 = undoHistoryState(u1.state)!;
    expect([u1.entry.type, u2.entry.type]).toEqual(["vector", "raster-vector"]);
    const r1 = redoHistoryState(u2.state)!;
    const r2 = redoHistoryState(r1.state)!;
    expect([r1.entry.type, r2.entry.type]).toEqual(["raster-vector", "vector"]);
    expect(r1.entry.label).toBe("Поворот");
    expect(r2.entry.label).toBe("Текст-1");
  });
});
