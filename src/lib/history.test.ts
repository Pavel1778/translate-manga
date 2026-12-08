import { describe, expect, it } from "vitest";
import { pushHistoryState, redoHistoryState, undoHistoryState } from "./history";
import type { HistoryEntry } from "../types";

const vector = (label: string, n: number): HistoryEntry => ({
  type: "vector",
  before: [],
  after: [],
  label: `${label}-${n}`,
});

describe("history ordering", () => {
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
