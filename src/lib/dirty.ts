export interface SavedState {
  index: number;
  signature: string;
}

/**
 * A document is dirty when it is not at the history position and vector/meta
 * signature that were persisted last. Undoing back to the saved state clears
 * the flag; undoing past it keeps the document dirty.
 */
export function isDirtyAfterHistory(
  saved: SavedState | null,
  index: number,
  signature: string
): boolean {
  return !saved || index !== saved.index || signature !== saved.signature;
}

/**
 * A committed text edit is dirty only when it actually changed the document.
 * Opening a block and pressing "Готово" without edits must not dirty the file,
 * and an empty fresh insert that is rolled back must return to the saved state.
 */
export function dirtyAfterEdit(
  changed: boolean,
  saved: SavedState | null,
  index: number,
  signature: string
): boolean {
  return changed || isDirtyAfterHistory(saved, index, signature);
}
