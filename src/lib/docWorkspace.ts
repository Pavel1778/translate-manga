/** Per-document view workspace persisted in the multi-document session. */
export interface DocWorkspace {
  page: number;
  pageY: number | null;
  zoom: number;
  splitView: boolean;
  compareMode: boolean;
}

/** Parse an opaque session workspace into a safe, bounded value or `null`. */
export function sanitizeDocWorkspace(raw: unknown): DocWorkspace | null {
  if (!raw || typeof raw !== "object") return null;
  const value = raw as Record<string, unknown>;
  const page =
    typeof value.page === "number" && Number.isFinite(value.page) && value.page >= 0
      ? Math.floor(value.page)
      : 0;
  const pageY =
    typeof value.pageY === "number" && Number.isFinite(value.pageY) ? value.pageY : null;
  const zoom =
    typeof value.zoom === "number" && Number.isFinite(value.zoom) && value.zoom > 0
      ? Math.min(Math.max(value.zoom, 0.1), 4)
      : 1;
  return {
    page,
    pageY,
    zoom,
    splitView: value.splitView === true,
    compareMode: value.compareMode === true,
  };
}
