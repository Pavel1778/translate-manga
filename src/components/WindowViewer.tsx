import { useCallback, useEffect, useMemo, useRef, useState } from "react";
import {
  ArrowLeftRight,
  Columns2,
  Eye,
  EyeOff,
  Link2,
  Loader2,
  Maximize2,
  Minus,
  Plus,
  RotateCcw,
  Rows2,
  Unlink2,
  X,
} from "lucide-react";
import * as api from "../lib/api";
import { sortItemsByLayer } from "../lib/layers";
import {
  isNewerSnapshot,
  isWindowKind,
  type SplitLayout,
  type ViewerKind,
  type WindowSnapshot,
} from "../lib/windowModel";
import {
  DEFAULT_SYNC,
  alignToPage,
  fitPageWidth,
  mirrorViewport,
  pageOffset,
  sanitizeSyncPrefs,
  type SyncPrefs,
} from "../lib/windowSync";
import type { DocInfo, Item, Layer, Viewport } from "../types";
import ViewportPane from "./ViewportPane";

export const SNAPSHOT_EVENT = "zps://window-snapshot";
export const VIEWER_READY_EVENT = "zps://viewer-ready";
export const VIEWER_FOCUSED_EVENT = "zps://viewer-focused";
const SYNC_KEY = "zps-viewer-sync";
const LAYOUT_KEY = "zps-viewer-layout";

export interface ViewParams {
  id: string;
  kind: ViewerKind;
  pageIndex: number;
  title: string;
  documentTitle: string;
  viewer: true;
}

/** Reads the payload injected by the Rust window builder. */
export function readViewParams(source?: unknown): ViewParams | null {
  const raw =
    source ?? (typeof window !== "undefined" ? (window as unknown as { __ZPS_VIEW__?: unknown }).__ZPS_VIEW__ : null);
  if (!raw || typeof raw !== "object") return null;
  const value = raw as { id?: unknown; kind?: unknown; pageIndex?: unknown; title?: unknown; documentTitle?: unknown; viewer?: unknown };
  if (value.viewer !== true) return null;
  if (typeof value.id !== "string" || !value.id) return null;
  const kind = value.kind;
  if (!isWindowKind(kind) || kind === "editor") return null;
  return {
    id: value.id,
    kind,
    pageIndex:
      typeof value.pageIndex === "number" && Number.isFinite(value.pageIndex)
        ? Math.max(0, Math.floor(value.pageIndex))
        : 0,
    title: typeof value.title === "string" ? value.title : "Просмотр",
    documentTitle:
      typeof value.documentTitle === "string" ? value.documentTitle : "Документ",
    viewer: true,
  };
}

interface LayoutPrefs {
  layout: SplitLayout;
  ratio: number;
  sync: SyncPrefs;
}

const loadLayout = (): LayoutPrefs => {
  const fallback: LayoutPrefs = { layout: "horizontal", ratio: 50, sync: { ...DEFAULT_SYNC } };
  try {
    const raw = localStorage.getItem(LAYOUT_KEY);
    if (!raw) return fallback;
    const parsed = JSON.parse(raw) as Partial<LayoutPrefs>;
    const ratio = Number(parsed.ratio);
    return {
      layout: parsed.layout === "vertical" ? "vertical" : "horizontal",
      ratio: Number.isFinite(ratio) ? Math.min(80, Math.max(20, ratio)) : 50,
      sync: sanitizeSyncPrefs(parsed.sync),
    };
  } catch {
    return fallback;
  }
};

const buildDoc = (snapshot: WindowSnapshot): DocInfo => ({
  width: snapshot.width,
  height: snapshot.height,
  rev: snapshot.rev,
  title: snapshot.documentTitle,
  pages: snapshot.pages.length,
  path: snapshot.documentPath,
  pages_info: snapshot.pages,
});

function visibleItemsFrom(items: Item[], layers: Layer[]): Item[] {
  const hiddenLayers = new Set(
    layers.filter((layer) => layer.visible === false).map((layer) => layer.id)
  );
  return items.filter(
    (item) =>
      item.visible !== false &&
      (!item.layerId || !hiddenLayers.has(item.layerId))
  );
}

function visibleItems(snapshot: WindowSnapshot): Item[] {
  return visibleItemsFrom(snapshot.items, snapshot.layers);
}

export default function WindowViewer({ params }: { params: ViewParams }) {
  const initial = useRef(loadLayout()).current;
  const [snapshot, setSnapshot] = useState<WindowSnapshot | null>(null);
  const [error, setError] = useState<string | null>(null);
  const [sync, setSync] = useState<SyncPrefs>(initial.sync);
  const [layout, setLayout] = useState<SplitLayout>(initial.layout);
  const [ratio, setRatio] = useState(initial.ratio);
  const [hidden, setHidden] = useState<"none" | "left" | "right">("none");
  const [leftPage, setLeftPage] = useState(params.pageIndex);
  const [rightPage, setRightPage] = useState(params.pageIndex);
  // A snapshot can arrive after the user has already zoomed or panned. Auto-fit
  // must not overwrite that interaction; the explicit fit button still does.
  const interacted = useRef(false);
  const [left, setLeft] = useState<Viewport>({ x: 24, y: 24, zoom: 0.6 });
  const [right, setRight] = useState<Viewport>({ x: 24, y: 24, zoom: 0.6 });
  const [leftSource, setLeftSource] = useState<string>(
    params.kind === "translation" || params.kind === "page" ? "current" : "original"
  );
  const [rightSource, setRightSource] = useState<string>("current");
  const containerRef = useRef<HTMLDivElement>(null);
  const dragRef = useRef(false);
  const snapshotRef = useRef<WindowSnapshot | null>(null);
  const emitRef = useRef<
    ((event: string, payload?: unknown) => Promise<void>) | null
  >(null);

  const compare = params.kind === "compare";
  const showLeft = compare && hidden !== "left";
  const showRight = !compare || hidden !== "right";

  useEffect(() => {
    try {
      localStorage.setItem(LAYOUT_KEY, JSON.stringify({ layout, ratio, sync }));
    } catch {
      // preferences are best-effort
    }
  }, [layout, ratio, sync]);

  const applySnapshot = useCallback((incoming: WindowSnapshot | null) => {
    if (!incoming) return;
    const current = snapshotRef.current;
    if (!isNewerSnapshot(current, incoming)) return;
    snapshotRef.current = incoming;
    setError(null);
    setSnapshot(incoming);
  }, []);

  const refresh = useCallback(() => {
    api
      .getWindowSnapshot()
      .then((value) => {
        if (value) applySnapshot(value);
      })
      .catch((reason) => setError(String(reason)));
  }, [applySnapshot]);

  useEffect(() => {
    let alive = true;
    let unlisten: (() => void) | undefined;
    let retry = 0;
    refresh();
    import("@tauri-apps/api/event")
      .then(({ listen, emit }) => {
        if (!alive) return;
        emitRef.current = emit;
        listen<WindowSnapshot>(SNAPSHOT_EVENT, (event) => {
          if (alive) applySnapshot(event.payload);
        })
          .then((stop) => {
            if (!alive) {
              stop();
              return;
            }
            unlisten = stop;
          })
          .catch(() => undefined);
        emit(VIEWER_READY_EVENT, { id: params.id }).catch(() => undefined);
        retry = window.setInterval(() => {
          if (!snapshotRef.current) refresh();
        }, 1500);
      })
      .catch(() => undefined);
    const onFocus = () => {
      refresh();
      emitRef.current?.(VIEWER_FOCUSED_EVENT, { id: params.id }).catch(() => undefined);
    };
    const onVisible = () => {
      if (document.visibilityState === "visible") onFocus();
    };
    window.addEventListener("focus", onFocus);
    document.addEventListener("visibilitychange", onVisible);
    return () => {
      alive = false;
      unlisten?.();
      window.clearInterval(retry);
      window.removeEventListener("focus", onFocus);
      document.removeEventListener("visibilitychange", onVisible);
    };
  }, [applySnapshot, params.id, refresh]);

  const doc = useMemo(() => (snapshot ? buildDoc(snapshot) : null), [snapshot]);
  const items = useMemo(() => (snapshot ? visibleItems(snapshot) : []), [snapshot]);
  const layerOpacity = useMemo(() => {
    if (!snapshot) return undefined;
    return new Map(snapshot.layers.map((layer) => [layer.id, layer.opacity]));
  }, [snapshot]);

  const sourceItems = useCallback(
    (source: string): Item[] => {
      if (!snapshot) return [];
      if (source === "original") return [];
      if (source === "current") return sortItemsByLayer(items, snapshot.layers);
      const version = snapshot.versions.find((entry) => entry.id === source);
      if (!version) return [];
      return sortItemsByLayer(
        visibleItemsFrom(version.items, snapshot.layers),
        snapshot.layers
      );
    },
    [items, snapshot]
  );

  const sourceLayers = (source: string) => (source === "original" ? ["original"] : ["clean"]);

  const fit = useCallback(() => {
    if (!snapshot || !doc) return;
    const width = containerRef.current?.clientWidth ?? 900;
    const paneWidth = compare ? Math.max(200, (width * ratio) / 100 - 40) : width - 40;
    const page = snapshot.pages[Math.min(snapshot.pages.length - 1, leftPage)];
    const zoom = fitPageWidth(page?.width ?? doc.width, paneWidth);
    const pageY = pageOffset(snapshot.pages, leftPage);
    setLeft({ x: 20, y: 20 - pageY * zoom, zoom });
    const rightPageY = pageOffset(snapshot.pages, rightPage);
    setRight({ x: 20, y: 20 - rightPageY * zoom, zoom });
  }, [compare, doc, leftPage, ratio, rightPage, snapshot]);

  useEffect(() => {
    if (!snapshot || interacted.current) return;
    fit();
    // Fit only when the document identity changes, never on every snapshot.
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [snapshot?.width, snapshot?.height]);

  const applyLeft = (next: Viewport) => {
    interacted.current = true;
    setLeft(next);
    if (!compare) return;
    setRight((previous) => mirrorViewport(next, previous, sync));
  };

  const applyRight = (next: Viewport) => {
    interacted.current = true;
    setRight(next);
    if (!compare) return;
    setLeft((previous) => mirrorViewport(next, previous, sync));
  };

  const changePage = (side: "left" | "right", index: number) => {
    if (!snapshot) return;
    if (side === "left") {
      setLeftPage(index);
      if (sync.page) setRightPage(index);
      setLeft((previous) => alignToPage(previous, pageOffset(snapshot.pages, index)));
      if (sync.page) {
        setRight((previous) => alignToPage(previous, pageOffset(snapshot.pages, index)));
      }
    } else {
      setRightPage(index);
      if (sync.page) setLeftPage(index);
      setRight((previous) => alignToPage(previous, pageOffset(snapshot.pages, index)));
      if (sync.page) {
        setLeft((previous) => alignToPage(previous, pageOffset(snapshot.pages, index)));
      }
    }
  };

  const zoomPane = (side: "left" | "right", factor: number) => {
    if (side === "left") {
      applyLeft({ ...left, zoom: Math.min(8, Math.max(0.03, left.zoom * factor)) });
    } else {
      applyRight({ ...right, zoom: Math.min(8, Math.max(0.03, right.zoom * factor)) });
    }
  };

  const swap = () => {
    setLeftSource(rightSource);
    setRightSource(leftSource);
    setLeft(right);
    setRight(left);
  };

  const resetLayout = () => {
    setLayout("horizontal");
    setRatio(50);
    setHidden("none");
    setSync({ ...DEFAULT_SYNC });
    fit();
  };

  const beginDrag = (event: React.PointerEvent<HTMLDivElement>) => {
    dragRef.current = true;
    try {
      event.currentTarget.setPointerCapture?.(event.pointerId);
    } catch {
      // pointer capture is optional
    }
  };

  const moveDrag = (event: React.PointerEvent<HTMLDivElement>) => {
    if (!dragRef.current || !containerRef.current) return;
    const rect = containerRef.current.getBoundingClientRect();
    const size = layout === "horizontal" ? rect.width : rect.height;
    if (size <= 0) return;
    const offset =
      layout === "horizontal" ? event.clientX - rect.left : event.clientY - rect.top;
    setRatio(Math.min(80, Math.max(20, (offset / size) * 100)));
  };

  const endDrag = (event: React.PointerEvent<HTMLDivElement>) => {
    dragRef.current = false;
    try {
      event.currentTarget.releasePointerCapture?.(event.pointerId);
    } catch {
      // already released
    }
  };

  const close = () => {
    api.closeViewWindow(params.id).catch((reason) => setError(String(reason)));
  };

  const toggleSync = (key: keyof SyncPrefs) =>
    setSync((previous) => ({ ...previous, [key]: !previous[key] }));

  const pageSelect = (side: "left" | "right") => {
    if (!snapshot) return null;
    const value = side === "left" ? leftPage : rightPage;
    return (
      <select
        className="rounded border border-line bg-field px-1.5 py-0.5 text-[11px] text-body"
        value={Math.min(value, Math.max(0, snapshot.pages.length - 1))}
        onChange={(event) => changePage(side, Number(event.target.value))}
        title="Страница панели"
      >
        {snapshot.pages.map((page, index) => (
          <option key={page.index} value={index}>
            {index + 1}. {page.name}
          </option>
        ))}
      </select>
    );
  };

  const sourceSelect = (side: "left" | "right") => {
    const value = side === "left" ? leftSource : rightSource;
    const setValue = side === "left" ? setLeftSource : setRightSource;
    return (
      <select
        className="rounded border border-line bg-field px-1.5 py-0.5 text-[11px] text-body"
        value={value}
        onChange={(event) => setValue(event.target.value)}
        title="Что показывать в панели"
      >
        <option value="original">Оригинал</option>
        <option value="current">Текущий перевод</option>
        {snapshot?.versions.map((version) => (
          <option key={version.id} value={version.id}>
            {version.name}
          </option>
        ))}
      </select>
    );
  };

  const pane = (side: "left" | "right", viewport: Viewport) => {
    if (!doc || !snapshot) return null;
    const source = side === "left" ? leftSource : rightSource;
    const testId = side === "left" ? "viewer-left" : "viewer-right";
    return (
      <div className="min-h-0 min-w-0 flex-1">
        <ViewportPane
          testId={testId}
          doc={doc}
          rev={snapshot.rev}
          viewport={viewport}
          onViewportChange={side === "left" ? applyLeft : applyRight}
          layers={sourceLayers(source)}
          items={sourceItems(source)}
          regions={source === "original" ? snapshot.ocrRegions : []}
          layerOpacity={source === "current" ? layerOpacity : undefined}
        />
      </div>
    );
  };

  return (
    <div className="flex h-screen w-screen flex-col overflow-hidden bg-ink text-body">
      <header className="flex h-11 shrink-0 items-center gap-2 border-b border-line bg-surface px-3 text-[11px]">
        <span className="truncate font-semibold">{params.title}</span>
        <span className="rounded border border-line bg-panel2 px-1.5 py-0.5 text-muted">
          {params.kind === "compare" ? "Сравнение" : params.kind === "original" ? "Оригинал" : params.kind === "translation" ? "Перевод" : "Страница"}
        </span>
        <span className="text-muted">
          {snapshot ? `Стр. ${Math.min(leftPage + 1, snapshot.pages.length)} / ${snapshot.pages.length}` : "нет данных"}
        </span>
        {sync.page && compare && <span className="text-muted">страницы синхр.</span>}
        <div className="ml-auto flex items-center gap-1">
          {compare && (
            <>
              <button
                className="icon-btn h-8 w-8"
                title={layout === "horizontal" ? "Расположить сверху и снизу" : "Расположить рядом"}
                onClick={() => setLayout((value) => (value === "horizontal" ? "vertical" : "horizontal"))}
              >
                {layout === "horizontal" ? <Rows2 size={14} /> : <Columns2 size={14} />}
              </button>
              <button className="icon-btn h-8 w-8" title="Поменять панели местами" onClick={swap}>
                <ArrowLeftRight size={14} />
              </button>
              <button
                className="icon-btn h-8 w-8"
                title={hidden === "left" ? "Показать левую панель" : "Скрыть левую панель"}
                onClick={() => setHidden((value) => (value === "left" ? "none" : "left"))}
              >
                {hidden === "left" ? <EyeOff size={14} /> : <Eye size={14} />}
              </button>
              <button className="icon-btn h-8 w-8" title="Сбросить компоновку" onClick={resetLayout}>
                <RotateCcw size={14} />
              </button>
              <span className="mx-1 h-5 w-px bg-line" />
            </>
          )}
          <button
            className={`icon-btn h-8 w-8 ${sync.zoom ? "icon-btn-active" : ""}`}
            title="Синхронизация масштаба"
            onClick={() => toggleSync("zoom")}
          >
            {sync.zoom ? <Link2 size={14} /> : <Unlink2 size={14} />}
          </button>
          <button
            className={`icon-btn h-8 w-8 ${sync.pan ? "icon-btn-active" : ""}`}
            title="Синхронизация панорамирования"
            onClick={() => toggleSync("pan")}
          >
            <Eye size={14} />
          </button>
          <button
            className={`icon-btn h-8 w-8 ${sync.scroll ? "icon-btn-active" : ""}`}
            title="Синхронизация прокрутки"
            onClick={() => toggleSync("scroll")}
          >
            {sync.scroll ? <Link2 size={13} /> : <Unlink2 size={13} />}
          </button>
          <button
            className={`icon-btn h-8 w-8 ${sync.page ? "icon-btn-active" : ""}`}
            title="Синхронизация страниц"
            onClick={() => toggleSync("page")}
          >
            <Columns2 size={14} />
          </button>
          <span className="mx-1 h-5 w-px bg-line" />
          <button className="icon-btn h-8 w-8" title="Отдалить" onClick={() => zoomPane("left", 1 / 1.2)}>
            <Minus size={14} />
          </button>
          <span className="w-11 text-center text-muted">{Math.round(left.zoom * 100)}%</span>
          <button className="icon-btn h-8 w-8" title="Приблизить" onClick={() => zoomPane("left", 1.2)}>
            <Plus size={14} />
          </button>
          <button className="icon-btn h-8 w-8" title="Вписать страницу" onClick={fit}>
            <Maximize2 size={14} />
          </button>
          <button className="icon-btn h-8 w-8" title="Закрыть окно" onClick={close}>
            <X size={15} />
          </button>
        </div>
      </header>

      {error && (
        <div className="border-b border-red-500/40 bg-red-500/10 px-3 py-1.5 text-[11px] text-red-300">
          {error}
        </div>
      )}

      {!snapshot ? (
        <div className="flex flex-1 items-center justify-center gap-2 text-xs text-muted">
          <Loader2 size={16} className="animate-spin" /> Ожидание документа из основного окна…
        </div>
      ) : (
        <div ref={containerRef} className="flex min-h-0 flex-1 flex-col p-1.5">
          {compare ? (
            <div
              className={`flex min-h-0 flex-1 ${layout === "horizontal" ? "flex-row" : "flex-col"}`}
            >
              {showLeft && (
                <section
                  className="flex min-h-0 min-w-0 flex-col overflow-hidden rounded-lg border border-line"
                  style={
                    layout === "horizontal"
                      ? { flexBasis: `${ratio}%`, flexGrow: 0, flexShrink: 0 }
                      : { flexBasis: `${ratio}%`, flexGrow: 0, flexShrink: 0 }
                  }
                >
                  <div className="flex h-8 shrink-0 items-center gap-2 border-b border-line bg-panel px-2 text-[11px]">
                    <span className="font-semibold">Слева</span>
                    {sourceSelect("left")}
                    {!sync.page && pageSelect("left")}
                  </div>
                  {pane("left", left)}
                </section>
              )}
              {showLeft && showRight && (
                <div
                  role="separator"
                  aria-orientation={layout === "horizontal" ? "vertical" : "horizontal"}
                  title="Перетащите, чтобы изменить размер панелей"
                  className={`shrink-0 rounded bg-line/60 hover:bg-accent/60 ${
                    layout === "horizontal"
                      ? "mx-1 w-1.5 cursor-col-resize"
                      : "my-1 h-1.5 cursor-row-resize"
                  }`}
                  onPointerDown={beginDrag}
                  onPointerMove={moveDrag}
                  onPointerUp={endDrag}
                  onPointerCancel={endDrag}
                />
              )}
              {showRight && (
                <section className="flex min-h-0 min-w-0 flex-1 flex-col overflow-hidden rounded-lg border border-line">
                  <div className="flex h-8 shrink-0 items-center gap-2 border-b border-line bg-panel px-2 text-[11px]">
                    <span className="font-semibold">Справа</span>
                    {sourceSelect("right")}
                    {!sync.page && pageSelect("right")}
                  </div>
                  {pane("right", right)}
                </section>
              )}
            </div>
          ) : (
            <section className="flex min-h-0 flex-1 flex-col overflow-hidden rounded-lg border border-line">
              <div className="flex h-8 shrink-0 items-center gap-2 border-b border-line bg-panel px-2 text-[11px]">
                {sourceSelect("left")}
                {pageSelect("left")}
              </div>
              {pane("left", left)}
            </section>
          )}
        </div>
      )}
    </div>
  );
}
