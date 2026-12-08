import type { HistoryEntry, HistoryState } from "../types";

export const HISTORY_LIMIT = 60;

/** Appends an entry, dropping redo entries and trimming the oldest snapshots. */
export function pushHistoryState(
  state: HistoryState,
  entry: HistoryEntry,
  limit = HISTORY_LIMIT
): HistoryState {
  const entries = [...state.entries.slice(0, state.index), entry].slice(-limit);
  return { entries, index: entries.length };
}

export function undoHistoryState(
  state: HistoryState
): { state: HistoryState; entry: HistoryEntry } | null {
  if (state.index <= 0) return null;
  const entry = state.entries[state.index - 1];
  if (!entry) return null;
  return { state: { ...state, index: state.index - 1 }, entry };
}

export function redoHistoryState(
  state: HistoryState
): { state: HistoryState; entry: HistoryEntry } | null {
  if (state.index >= state.entries.length) return null;
  const entry = state.entries[state.index];
  if (!entry) return null;
  return { state: { ...state, index: state.index + 1 }, entry };
}

export function jumpHistoryState(state: HistoryState, index: number): HistoryState {
  return {
    ...state,
    index: Math.max(0, Math.min(state.entries.length, Math.round(index))),
  };
}
