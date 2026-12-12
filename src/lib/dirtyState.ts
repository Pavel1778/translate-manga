/**
 * Dirty state is a comparison with the last saved snapshot, not a one-way
 * "something changed" bit. Undo back to the saved state must clear it.
 */
export interface DirtySnapshotInput {
  doc: {
    rev: number;
    width: number;
    height: number;
    pages: number;
    title: string;
  } | null;
  items: unknown;
  groups: unknown;
  layerList: unknown;
  layers: unknown;
  ocr: unknown;
  translations: unknown;
  glossary: unknown;
  versions: unknown;
  meta: unknown;
}

export function buildDirtySnapshot(input: DirtySnapshotInput): string {
  return JSON.stringify(input);
}

export function isDirtySnapshot(
  saved: string | null,
  current: string
): boolean {
  return saved === null || saved !== current;
}
