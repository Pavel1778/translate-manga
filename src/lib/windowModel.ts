import type {
  Item,
  Layer,
  OcrRegion,
  PageInfo,
  ProjectVersion,
  TranslationItem,
} from "../types";
import {
  DEFAULT_SYNC,
  sanitizeSyncPrefs,
  type SyncPrefs,
} from "./windowSync";

export const WORKSPACES_KEY = "zps-workspaces";
export const LAST_WORKSPACE_KEY = "zps-last-workspace";
export const MAX_WINDOWS = 12;
export const MAX_WORKSPACES = 20;

export type WindowKind = "editor" | "original" | "translation" | "compare" | "page";

export type ViewerKind = Exclude<WindowKind, "editor">;

export const VIEWER_KINDS: ViewerKind[] = [
  "original",
  "translation",
  "compare",
  "page",
];

export const WINDOW_KINDS: WindowKind[] = [
  "editor",
  "original",
  "translation",
  "compare",
  "page",
];

const KIND_LABELS: Record<WindowKind, string> = {
  editor: "Редактор",
  original: "Оригинал",
  translation: "Перевод",
  compare: "Сравнение",
  page: "Страница",
};

export const windowKindLabel = (kind: WindowKind): string => KIND_LABELS[kind];

export function isWindowKind(value: unknown): value is WindowKind {
  return typeof value === "string" && (WINDOW_KINDS as string[]).includes(value);
}

/** Collapses whitespace and shortens a document name for a window title. */
export function shortenTitle(title: string, max = 42): string {
  const compact = (title || "").replace(/\s+/g, " ").trim();
  if (compact.length <= max) return compact || "Без названия";
  return `${compact.slice(0, Math.max(1, max - 1)).trimEnd()}…`;
}

export function windowTitle(
  documentTitle: string,
  kind: WindowKind,
  pageIndex = 0
): string {
  const doc = shortenTitle(documentTitle);
  if (kind === "page") {
    return `${doc} — Страница ${Math.max(0, Math.floor(pageIndex)) + 1}`;
  }
  return `${doc} — ${KIND_LABELS[kind]}`;
}

export interface WindowDescriptor {
  /** Tauri window label, also the stable id used by the backend registry. */
  id: string;
  kind: WindowKind;
  pageIndex: number;
  documentTitle: string;
  title: string;
  width: number;
  height: number;
  x?: number;
  y?: number;
  maximized?: boolean;
  createdAt: number;
}

export interface WindowSnapshot {
  /** Monotonic snapshot sequence; older snapshots must never win. */
  seq: number;
  documentTitle: string;
  documentPath: string | null;
  width: number;
  height: number;
  pages: PageInfo[];
  rev: number;
  items: Item[];
  ocrRegions: OcrRegion[];
  translations: TranslationItem[];
  versions: ProjectVersion[];
  layers: Layer[];
  meta: Record<string, unknown>;
  updatedAt: number;
}

export interface WorkspaceWindow {
  kind: WindowKind;
  pageIndex: number;
  width: number;
  height: number;
  x?: number;
  y?: number;
  maximized?: boolean;
}

export type SplitLayout = "horizontal" | "vertical";

export interface WorkspaceView {
  activePage: number;
  zoom: number;
  splitRatio: number;
  splitLayout: SplitLayout;
  splitLeftSource: string;
  splitRightSource: string;
  splitOpen: boolean;
  sync: SyncPrefs;
}

export interface Workspace {
  id: string;
  name: string;
  documentTitle: string;
  documentPath: string | null;
  windows: WorkspaceWindow[];
  view: WorkspaceView;
  createdAt: number;
  updatedAt: number;
}

const isRecord = (value: unknown): value is Record<string, unknown> =>
  !!value && typeof value === "object" && !Array.isArray(value);

const finiteNumber = (value: unknown, fallback: number): number =>
  typeof value === "number" && Number.isFinite(value) ? value : fallback;

const clamp = (value: number, min: number, max: number) =>
  Math.min(max, Math.max(min, value));

export const newWorkspaceId = () =>
  `ws-${Date.now().toString(36)}-${Math.random().toString(36).slice(2, 7)}`;

/** Generates the next free `view-N` label for a new OS window. */
export function nextWindowLabel(windows: Array<{ id: string }>): string {
  let max = 0;
  for (const window of windows) {
    const match = /^view-(\d+)$/.exec(window.id);
    if (match) max = Math.max(max, Number(match[1]));
  }
  return `view-${max + 1}`;
}

export function sanitizeWindowDescriptor(raw: unknown): WindowDescriptor | null {
  if (!isRecord(raw)) return null;
  if (typeof raw.id !== "string" || !raw.id.trim()) return null;
  if (!isWindowKind(raw.kind)) return null;
  const documentTitle =
    typeof raw.documentTitle === "string" && raw.documentTitle.trim()
      ? raw.documentTitle.trim().slice(0, 200)
      : "Без названия";
  const pageIndex = Math.max(0, Math.floor(finiteNumber(raw.pageIndex, 0)));
  const width = clamp(Math.round(finiteNumber(raw.width, 1100)), 320, 4000);
  const height = clamp(Math.round(finiteNumber(raw.height, 900)), 320, 4000);
  const x =
    typeof raw.x === "number" && Number.isFinite(raw.x) ? Math.round(raw.x) : undefined;
  const y =
    typeof raw.y === "number" && Number.isFinite(raw.y) ? Math.round(raw.y) : undefined;
  return {
    id: raw.id.trim().slice(0, 80),
    kind: raw.kind,
    pageIndex,
    documentTitle,
    title:
      typeof raw.title === "string" && raw.title.trim()
        ? raw.title.trim().slice(0, 160)
        : windowTitle(documentTitle, raw.kind, pageIndex),
    width,
    height,
    x,
    y,
    maximized: raw.maximized === true,
    createdAt: Math.max(0, finiteNumber(raw.createdAt, Date.now())),
  };
}

export function normalizeWindows(raw: unknown): WindowDescriptor[] {
  if (!Array.isArray(raw)) return [];
  const seen = new Set<string>();
  const windows: WindowDescriptor[] = [];
  for (const entry of raw) {
    const window = sanitizeWindowDescriptor(entry);
    if (!window || seen.has(window.id)) continue;
    seen.add(window.id);
    windows.push(window);
    if (windows.length >= MAX_WINDOWS) break;
  }
  return windows.sort((left, right) => left.createdAt - right.createdAt);
}

export function upsertWindow(
  windows: WindowDescriptor[],
  window: WindowDescriptor
): WindowDescriptor[] {
  const next = windows.some((entry) => entry.id === window.id)
    ? windows.map((entry) => (entry.id === window.id ? window : entry))
    : [...windows, window];
  return next.slice(0, MAX_WINDOWS);
}

export function removeWindow(
  windows: WindowDescriptor[],
  id: string
): WindowDescriptor[] {
  return windows.filter((window) => window.id !== id);
}

export function sanitizeWorkspaceView(raw: unknown): WorkspaceView {
  const value = isRecord(raw) ? raw : {};
  return {
    activePage: Math.max(0, Math.floor(finiteNumber(value.activePage, 0))),
    zoom: clamp(finiteNumber(value.zoom, 0.6), 0.03, 8),
    splitRatio: clamp(finiteNumber(value.splitRatio, 50), 20, 80),
    splitLayout: value.splitLayout === "vertical" ? "vertical" : "horizontal",
    splitLeftSource:
      typeof value.splitLeftSource === "string" && value.splitLeftSource
        ? value.splitLeftSource.slice(0, 80)
        : "original",
    splitRightSource:
      typeof value.splitRightSource === "string" && value.splitRightSource
        ? value.splitRightSource.slice(0, 80)
        : "current",
    splitOpen: value.splitOpen === true,
    sync: sanitizeSyncPrefs(value.sync),
  };
}

export const defaultWorkspaceView = (): WorkspaceView => ({
  activePage: 0,
  zoom: 0.6,
  splitRatio: 50,
  splitLayout: "horizontal",
  splitLeftSource: "original",
  splitRightSource: "current",
  splitOpen: false,
  sync: { ...DEFAULT_SYNC },
});

export function sanitizeWorkspace(raw: unknown): Workspace | null {
  if (!isRecord(raw)) return null;
  if (typeof raw.id !== "string" || !raw.id.trim()) return null;
  if (typeof raw.name !== "string" || !raw.name.trim()) return null;
  const windows: WorkspaceWindow[] = [];
  if (Array.isArray(raw.windows)) {
    for (const entry of raw.windows) {
      if (!isRecord(entry) || !isWindowKind(entry.kind) || entry.kind === "editor") continue;
      windows.push({
        kind: entry.kind,
        pageIndex: Math.max(0, Math.floor(finiteNumber(entry.pageIndex, 0))),
        width: clamp(Math.round(finiteNumber(entry.width, 1100)), 320, 4000),
        height: clamp(Math.round(finiteNumber(entry.height, 900)), 320, 4000),
        x:
          typeof entry.x === "number" && Number.isFinite(entry.x)
            ? Math.round(entry.x)
            : undefined,
        y:
          typeof entry.y === "number" && Number.isFinite(entry.y)
            ? Math.round(entry.y)
            : undefined,
        maximized: entry.maximized === true,
      });
      if (windows.length >= MAX_WINDOWS) break;
    }
  }
  return {
    id: raw.id.trim().slice(0, 80),
    name: raw.name.trim().slice(0, 80),
    documentTitle:
      typeof raw.documentTitle === "string"
        ? raw.documentTitle.trim().slice(0, 200)
        : "",
    documentPath:
      typeof raw.documentPath === "string" && raw.documentPath
        ? raw.documentPath.slice(0, 1000)
        : null,
    windows,
    view: sanitizeWorkspaceView(raw.view),
    createdAt: Math.max(0, finiteNumber(raw.createdAt, Date.now())),
    updatedAt: Math.max(0, finiteNumber(raw.updatedAt, Date.now())),
  };
}

export function captureWorkspace(
  name: string,
  documentTitle: string,
  documentPath: string | null,
  windows: WindowDescriptor[],
  view: WorkspaceView,
  id = newWorkspaceId()
): Workspace {
  const now = Date.now();
  return {
    id,
    name: name.trim().slice(0, 80) || "Рабочее пространство",
    documentTitle: documentTitle.trim().slice(0, 200),
    documentPath,
    windows: windows.slice(0, MAX_WINDOWS).map((window) => ({
      kind: window.kind,
      pageIndex: window.pageIndex,
      width: window.width,
      height: window.height,
      x: window.x,
      y: window.y,
      maximized: window.maximized === true,
    })),
    view: sanitizeWorkspaceView(view),
    createdAt: now,
    updatedAt: now,
  };
}

export function upsertWorkspace(
  workspaces: Workspace[],
  workspace: Workspace
): Workspace[] {
  const next = workspaces.some((entry) => entry.id === workspace.id)
    ? workspaces.map((entry) => (entry.id === workspace.id ? workspace : entry))
    : [workspace, ...workspaces];
  return next
    .sort((left, right) => right.updatedAt - left.updatedAt)
    .slice(0, MAX_WORKSPACES);
}

export function deleteWorkspace(workspaces: Workspace[], id: string): Workspace[] {
  return workspaces.filter((workspace) => workspace.id !== id);
}

export interface RestorePlan {
  canRestore: boolean;
  reason?: string;
  windows: WindowDescriptor[];
  view: WorkspaceView;
}

/**
 * A workspace is only restored onto the document it was captured from. A
 * missing document must never crash startup or silently open a different
 * chapter, so the caller gets a human-readable reason instead.
 */
export function planWorkspaceRestore(
  workspace: Workspace,
  currentTitle: string,
  currentPath: string | null,
  now = Date.now()
): RestorePlan {
  const view = sanitizeWorkspaceView(workspace.view);
  const pathMatches =
    !!workspace.documentPath &&
    !!currentPath &&
    workspace.documentPath === currentPath;
  const titleMatches =
    !!workspace.documentTitle &&
    !!currentTitle &&
    workspace.documentTitle === currentTitle;
  if ((workspace.documentPath || workspace.documentTitle) && !pathMatches && !titleMatches) {
    return {
      canRestore: false,
      reason: workspace.documentTitle
        ? `Документ «${shortenTitle(workspace.documentTitle, 50)}» не открыт`
        : "Документ рабочего пространства не открыт",
      windows: [],
      view,
    };
  }
  const windows = workspace.windows.map((entry, index) =>
    sanitizeWindowDescriptor({
      id: `view-${index + 1}`,
      kind: entry.kind,
      pageIndex: entry.pageIndex,
      documentTitle: workspace.documentTitle || currentTitle,
      width: entry.width,
      height: entry.height,
      x: entry.x,
      y: entry.y,
      maximized: entry.maximized,
      createdAt: now + index,
    })
  ).filter((entry): entry is WindowDescriptor => !!entry);
  return { canRestore: true, windows, view };
}

export function loadWorkspaces(storage?: Storage): Workspace[] {
  try {
    const store = storage ?? (typeof localStorage !== "undefined" ? localStorage : null);
    if (!store) return [];
    const raw = store.getItem(WORKSPACES_KEY);
    if (!raw) return [];
    const parsed = JSON.parse(raw);
    if (!Array.isArray(parsed)) return [];
    const seen = new Set<string>();
    const workspaces: Workspace[] = [];
    for (const entry of parsed) {
      const workspace = sanitizeWorkspace(entry);
      if (!workspace || seen.has(workspace.id)) continue;
      seen.add(workspace.id);
      workspaces.push(workspace);
      if (workspaces.length >= MAX_WORKSPACES) break;
    }
    return workspaces.sort((left, right) => right.updatedAt - left.updatedAt);
  } catch {
    return [];
  }
}

export function saveWorkspaces(workspaces: Workspace[], storage?: Storage): void {
  try {
    const store = storage ?? (typeof localStorage !== "undefined" ? localStorage : null);
    store?.setItem(WORKSPACES_KEY, JSON.stringify(workspaces.slice(0, MAX_WORKSPACES)));
  } catch {
    // Workspaces are a convenience; storage may be full or unavailable.
  }
}

/** Snapshot sequence, with a fallback for snapshots from older builds. */
export function snapshotSequence(snapshot: WindowSnapshot | null | undefined): number {
  if (!snapshot) return 0;
  return Number.isFinite(snapshot.seq) ? snapshot.seq : 0;
}

/**
 * True when `incoming` is strictly newer than `current`. Sequence wins; the
 * timestamp is only used for legacy snapshots that have no sequence yet.
 */
export function isNewerSnapshot(
  current: WindowSnapshot | null | undefined,
  incoming: WindowSnapshot | null | undefined
): boolean {
  if (!incoming) return false;
  if (!current) return true;
  const currentSeq = snapshotSequence(current);
  const incomingSeq = snapshotSequence(incoming);
  if (incomingSeq !== currentSeq) return incomingSeq > currentSeq;
  if (incomingSeq === 0) {
    return (incoming.updatedAt || 0) > (current.updatedAt || 0);
  }
  return false;
}

/** Keeps a workspace page inside the document after pages were deleted. */
export function clampPageIndex(index: number, pageCount: number): number {
  if (!Number.isFinite(index)) return 0;
  return Math.min(Math.max(0, Math.floor(index)), Math.max(0, pageCount - 1));
}

export function loadLastWorkspaceId(storage?: Storage): string | null {
  try {
    const store = storage ?? (typeof localStorage !== "undefined" ? localStorage : null);
    const value = store?.getItem(LAST_WORKSPACE_KEY);
    return value && value.trim() ? value.trim() : null;
  } catch {
    return null;
  }
}

export function saveLastWorkspaceId(id: string | null, storage?: Storage): void {
  try {
    const store = storage ?? (typeof localStorage !== "undefined" ? localStorage : null);
    if (!store) return;
    if (id) store.setItem(LAST_WORKSPACE_KEY, id);
    else store.removeItem(LAST_WORKSPACE_KEY);
  } catch {
    // best-effort preference
  }
}

/** Returns the last workspace only if it still exists. */
export function pickRestoreOffer(
  workspaces: Workspace[],
  lastId: string | null
): Workspace | null {
  if (!lastId) return null;
  return workspaces.find((workspace) => workspace.id === lastId) ?? null;
}
