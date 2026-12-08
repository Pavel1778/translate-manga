import { describe, expect, it } from "vitest";
import type { HistoryEntry, HistoryState, TranslationItem } from "../types";
import {
  HISTORY_LIMIT,
  jumpHistoryState,
  pushHistoryState,
  redoHistoryState,
  undoHistoryState,
} from "./history";

const empty: HistoryState = { entries: [], index: 0 };

const vector = (label: string, translations?: TranslationItem[]): HistoryEntry => ({
  type: "vector",
  before: [],
  after: [],
  beforeTranslations: translations,
  afterTranslations: translations,
  label,
});

describe("history state", () => {
  it("pushes entries and keeps the index at the end", () => {
    const state = pushHistoryState(pushHistoryState(empty, vector("a")), vector("b"));
    expect(state.entries.map((entry) => entry.label)).toEqual(["a", "b"]);
    expect(state.index).toBe(2);
  });

  it("undoes and redoes mixed entries in order", () => {
    let state = empty;
    for (const label of ["move", "replace", "glossary", "insert"]) {
      state = pushHistoryState(state, vector(label));
    }
    const undo1 = undoHistoryState(state);
    expect(undo1?.entry.label).toBe("insert");
    expect(undo1?.state.index).toBe(3);
    const undo2 = undoHistoryState(undo1!.state);
    expect(undo2?.entry.label).toBe("glossary");
    expect(undo2?.state.index).toBe(2);
    const redo1 = redoHistoryState(undo2!.state);
    expect(redo1?.entry.label).toBe("glossary");
    expect(redo1?.state.index).toBe(3);
  });

  it("drops the redo branch after a new action", () => {
    let state = pushHistoryState(empty, vector("a"));
    state = pushHistoryState(state, vector("b"));
    state = undoHistoryState(state)!.state;
    expect(state.index).toBe(1);
    state = pushHistoryState(state, vector("c"));
    expect(state.entries.map((entry) => entry.label)).toEqual(["a", "c"]);
    expect(state.index).toBe(2);
    expect(redoHistoryState(state)).toBeNull();
  });

  it("trims old entries and keeps the newest index", () => {
    let state = empty;
    for (let index = 0; index < HISTORY_LIMIT + 5; index += 1) {
      state = pushHistoryState(state, vector(`e${index}`));
    }
    expect(state.entries).toHaveLength(HISTORY_LIMIT);
    expect(state.entries[0].label).toBe("e5");
    expect(state.entries[HISTORY_LIMIT - 1].label).toBe(`e${HISTORY_LIMIT + 4}`);
    expect(state.index).toBe(HISTORY_LIMIT);
  });

  it("returns null at the boundaries", () => {
    expect(undoHistoryState(empty)).toBeNull();
    expect(redoHistoryState(empty)).toBeNull();
  });

  it("jumps to a clamped index", () => {
    const state = pushHistoryState(pushHistoryState(empty, vector("a")), vector("b"));
    expect(jumpHistoryState(state, 1).index).toBe(1);
    expect(jumpHistoryState(state, -5).index).toBe(0);
    expect(jumpHistoryState(state, 99).index).toBe(2);
  });
});
