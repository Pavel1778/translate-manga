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
