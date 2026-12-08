import { useCallback, useEffect, useRef, useState } from "react";
import {
  Eye,
  Link2,
  Maximize2,
  Minus,
  Plus,
  Smartphone,
  SplitSquareHorizontal,
  Unlink2,
  X,
} from "lucide-react";
import type {
  DocInfo,
  Item,
  OcrRegion,
  ProjectVersion,
  TextItem,
  Viewport,
} from "../types";
import ViewportPane from "./ViewportPane";

const SYNC_KEY = "zps-split-sync";
const LAYOUT_KEY = "zps-split-layout";

interface Props {
  doc: DocInfo;
  rev: number;
  items: Item[];
  regions: OcrRegion[];
  versions: ProjectVersion[];
  selectedIds: string[];
  onSelectIds: (ids: string[]) => void;
  onMoveItems: (ids: string[], dx: number, dy: number) => void;
  onTransformItem: (
    id: string,
    patch: { x: number; y: number; w: number; h: number; rotation: number }
  ) => void;
  onEditText: (item: TextItem) => void;
  onCreateTextFromRegion?: (region: OcrRegion) => void;
  pageY?: number | null;
  layerOpacity?: Map<string, number>;
  onClose: () => void;
}

interface SyncPrefs {
  zoom: boolean;
  pan: boolean;
}

interface LayoutPrefs {
  ratio: number;
  mobile: boolean;
  leftSource: string;
  rightSource: string;
}

const loadSync = (): SyncPrefs => {
  try {
    const raw = localStorage.getItem(SYNC_KEY);
    if (raw) {
      const parsed = JSON.parse(raw) as Partial<SyncPrefs>;
      return { zoom: parsed.zoom !== false, pan: parsed.pan !== false };
    }
  } catch {
    // ignore malformed preferences
  }
  return { zoom: true, pan: true };
};

const loadLayout = (): LayoutPrefs => {
  try {
    const raw = localStorage.getItem(LAYOUT_KEY);
    if (raw) {
      const parsed = JSON.parse(raw) as Partial<LayoutPrefs>;
      const ratio = Number(parsed.ratio);
      return {
        ratio: Number.isFinite(ratio) ? Math.min(80, Math.max(20, ratio)) : 50,
        mobile: parsed.mobile === true,
        leftSource: parsed.leftSource ?? "original",
        rightSource: parsed.rightSource ?? "current",
      };
    }
  } catch {
    // ignore malformed preferences
  }
  return { ratio: 50, mobile: false, leftSource: "original", rightSource: "current" };
};

export default function SplitView({
  doc,
  rev,
  items,
  regions,
  versions,
  selectedIds,
  onSelectIds,
  onMoveItems,
  onTransformItem,
  onEditText,
  onCreateTextFromRegion,
  pageY,
  layerOpacity,
  onClose,
}: Props) {
  const containerRef = useRef<HTMLDivElement>(null);
  const initialLayout = useRef(loadLayout()).current;
  const [sync, setSync] = useState<SyncPrefs>(loadSync);
  const [ratio, setRatio] = useState(initialLayout.ratio);
  const [mobile, setMobile] = useState(initialLayout.mobile);
  const [left, setLeft] = useState<Viewport>({ x: 24, y: 24, zoom: 0.6 });
  const [right, setRight] = useState<Viewport>({ x: 24, y: 24, zoom: 0.6 });
  const [mobileView, setMobileView] = useState<Viewport>({ x: 10, y: 24, zoom: 0.35 });
  const [selectedRegionId, setSelectedRegionId] = useState<string | null>(null);
  const [rightSource, setRightSource] = useState<string>(initialLayout.rightSource);
  const [leftSource, setLeftSource] = useState<string>(initialLayout.leftSource);
  const dragRef = useRef(false);

  useEffect(() => {
    try {
      localStorage.setItem(SYNC_KEY, JSON.stringify(sync));
    } catch {
      // ignore storage failures
    }
  }, [sync]);

  useEffect(() => {
    try {
      localStorage.setItem(
        LAYOUT_KEY,
        JSON.stringify({ ratio, mobile, leftSource, rightSource })
      );
    } catch {
      // ignore storage failures
    }
  }, [ratio, mobile, leftSource, rightSource]);

  const fit = useCallback(() => {
    const container = containerRef.current;
    const width = container ? container.clientWidth : 900;
    const leftPane = Math.max(160, (width * ratio) / 100 - 40);
    const zoom = Math.min(4, Math.max(0.03, leftPane / Math.max(1, doc.width)));
    const next = { x: 20, y: 20, zoom };
    setLeft(next);
    setRight(next);
    const mobileZoom = Math.min(4, Math.max(0.03, 260 / Math.max(1, doc.width)));
    setMobileView({ x: 10, y: 24, zoom: mobileZoom });
  }, [doc.width, ratio]);

  useEffect(() => {
    fit();
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [doc.width, doc.height]);

  useEffect(() => {
    if (pageY === null || pageY === undefined) return;
    setLeft((previous) => ({ ...previous, y: 24 - pageY * previous.zoom }));
    setRight((previous) => ({ ...previous, y: 24 - pageY * previous.zoom }));
    setMobileView((previous) => ({ ...previous, y: 24 - pageY * previous.zoom }));
  }, [pageY]);

  // Pan is stored in screen pixels. When the panes have different zoom levels the
  // same world point must stay aligned, so the mirrored pan is scaled by the zoom ratio.
  const mirrorPan = (from: Viewport, to: Viewport, targetZoom: number) => {
    if (!sync.pan) return { x: to.x, y: to.y };
    const zoomRatio = targetZoom / from.zoom;
    return { x: from.x * zoomRatio, y: from.y * zoomRatio };
  };

  const applyLeft = (next: Viewport) => {
    setLeft(next);
    setRight((previous) => {
      const zoom = sync.zoom ? next.zoom : previous.zoom;
      const pan = mirrorPan(next, previous, zoom);
      return { x: pan.x, y: pan.y, zoom };
    });
  };

  const applyRight = (next: Viewport) => {
    setRight(next);
    setLeft((previous) => {
      const zoom = sync.zoom ? next.zoom : previous.zoom;
      const pan = mirrorPan(next, previous, zoom);
      return { x: pan.x, y: pan.y, zoom };
    });
  };

  const zoomBy = (factor: number) => {
    const nextLeft = { ...left, zoom: Math.min(8, Math.max(0.03, left.zoom * factor)) };
    applyLeft(nextLeft);
  };

  const zoomPane = (side: "left" | "right" | "mobile", factor: number) => {
    if (side === "left") {
      applyLeft({ ...left, zoom: Math.min(8, Math.max(0.03, left.zoom * factor)) });
    } else if (side === "right") {
      applyRight({ ...right, zoom: Math.min(8, Math.max(0.03, right.zoom * factor)) });
    } else {
      setMobileView((previous) => ({
        ...previous,
        zoom: Math.min(8, Math.max(0.03, previous.zoom * factor)),
      }));
    }
  };

  const beginDrag = (event: React.PointerEvent<HTMLDivElement>) => {
    dragRef.current = true;
    try {
      event.currentTarget.setPointerCapture?.(event.pointerId);
    } catch {
      // pointer capture is optional (older runtimes and jsdom)
    }
  };

  const moveDrag = (event: React.PointerEvent<HTMLDivElement>) => {
    if (!dragRef.current || !containerRef.current) return;
    const rect = containerRef.current.getBoundingClientRect();
    if (rect.width <= 0) return;
    const percent = ((event.clientX - rect.left) / rect.width) * 100;
    setRatio(Math.min(80, Math.max(20, percent)));
  };

  const endDrag = (event: React.PointerEvent<HTMLDivElement>) => {
    dragRef.current = false;
    try {
      event.currentTarget.releasePointerCapture?.(event.pointerId);
    } catch {
      // pointer capture may already be released
    }
  };

  const rightItems = (() => {
    if (rightSource === "current") return items;
    if (rightSource === "original") return [];
    return versions.find((version) => version.id === rightSource)?.items ?? [];
  })();

  const leftItems = (() => {
    if (leftSource === "original") return [];
    if (leftSource === "current") return items;
    return versions.find((version) => version.id === leftSource)?.items ?? [];
  })();

  const leftLayers = leftSource === "original" ? ["original"] : ["clean"];
  const rightLayers = ["clean"];
  // Snapshots and the untouched original are read-only: editing them would
  // silently move objects in the current document.
  const leftEditable = leftSource === "current";
  const rightEditable = rightSource === "current";

  return (
    <div className="flex h-full flex-col bg-ink" ref={containerRef}>
      <div className="flex h-10 shrink-0 items-center gap-2 border-b border-line bg-surface px-2 text-[11px]">
        <span className="flex items-center gap-1.5 font-semibold text-body">
          <SplitSquareHorizontal size={15} /> Split View
        </span>
        <span className="text-muted">Слева: оригинал · Справа: результат</span>
        <div className="ml-auto flex items-center gap-1">
          <button
            className={`icon-btn h-8 w-8 ${mobile ? "icon-btn-active" : ""}`}
            title="Мобильная версия рядом"
            onClick={() => setMobile((value) => !value)}
          >
            <Smartphone size={14} />
          </button>
          <button
            className={`icon-btn h-8 w-8 ${sync.zoom ? "icon-btn-active" : ""}`}
            title="Синхронный зум"
            onClick={() => setSync((value) => ({ ...value, zoom: !value.zoom }))}
          >
            {sync.zoom ? <Link2 size={14} /> : <Unlink2 size={14} />}
          </button>
          <button
            className={`icon-btn h-8 w-8 ${sync.pan ? "icon-btn-active" : ""}`}
            title="Синхронное панорамирование"
            onClick={() => setSync((value) => ({ ...value, pan: !value.pan }))}
          >
            {sync.pan ? <Eye size={14} /> : <Unlink2 size={14} />}
          </button>
          <span className="mx-1 h-5 w-px bg-line" />
          <button className="icon-btn h-8 w-8" title="Отдалить" onClick={() => zoomBy(1 / 1.2)}>
            <Minus size={14} />
          </button>
          <span className="w-11 text-center text-muted">{Math.round(left.zoom * 100)}%</span>
          <button className="icon-btn h-8 w-8" title="Приблизить" onClick={() => zoomBy(1.2)}>
            <Plus size={14} />
          </button>
          <button className="icon-btn h-8 w-8" title="Вписать" onClick={fit}>
            <Maximize2 size={14} />
          </button>
          <span className="mx-1 h-5 w-px bg-line" />
          <button className="icon-btn h-8 w-8" title="Закрыть Split View" onClick={onClose}>
            <X size={15} />
          </button>
        </div>
      </div>

      <div className="flex min-h-0 flex-1 p-1.5">
        <section
          className="flex min-w-0 flex-col overflow-hidden rounded-lg border border-line"
          style={{ flexBasis: `${ratio}%`, flexGrow: 0, flexShrink: 0 }}
        >
          <header className="flex h-8 shrink-0 items-center gap-2 border-b border-line bg-panel px-2 text-[11px]">
            <span className="font-semibold text-body">Оригинал</span>
            <select
              className="ml-auto rounded border border-line bg-field px-1.5 py-0.5 text-[11px] text-body"
              value={leftSource}
              onChange={(event) => setLeftSource(event.target.value)}
              title="Что показывать в левой панели"
            >
              <option value="original">Только рисунок + OCR</option>
              <option value="current">Текущая версия перевода</option>
              {versions.map((version) => (
                <option key={version.id} value={version.id}>
                  {version.name}
                </option>
              ))}
            </select>
            <span className="text-muted">OCR: {regions.length}</span>
            {onCreateTextFromRegion && selectedRegionId && (
              <button
                className="btn h-6 px-1.5 text-[10px]"
                title="Создать текстовый объект из выбранного OCR-блока"
                onClick={() => {
                  const region = regions.find((value) => value.id === selectedRegionId);
                  if (region) onCreateTextFromRegion(region);
                }}
              >
                В текст
              </button>
            )}
            <span className="ml-1 flex items-center gap-0.5">
              <button className="icon-btn h-6 w-6" title="Уменьшить левую панель" onClick={() => zoomPane("left", 1 / 1.2)}>
                <Minus size={11} />
              </button>
              <span className="w-9 text-center text-muted">{Math.round(left.zoom * 100)}%</span>
              <button className="icon-btn h-6 w-6" title="Увеличить левую панель" onClick={() => zoomPane("left", 1.2)}>
                <Plus size={11} />
              </button>
            </span>
          </header>
          <div className="min-h-0 flex-1">
            <ViewportPane
              testId="split-left"
              doc={doc}
              rev={rev}
              viewport={left}
              onViewportChange={applyLeft}
              layers={leftLayers}
              items={leftItems}
              selectedIds={leftEditable ? selectedIds : []}
              onSelectItem={
                leftEditable
                  ? (id, additive) => {
                      if (!id) return onSelectIds([]);
                      onSelectIds(additive ? [...new Set([...selectedIds, id])] : [id]);
                    }
                  : undefined
              }
              onSelectItems={leftEditable ? (ids) => onSelectIds(ids) : undefined}
              onMoveItems={leftEditable ? onMoveItems : undefined}
              onTransformItem={leftEditable ? onTransformItem : undefined}
              onEditText={leftEditable ? onEditText : undefined}
              regions={regions}
              selectedRegionId={selectedRegionId}
              onSelectRegion={(region) => setSelectedRegionId(region?.id ?? null)}
              layerOpacity={leftSource === "current" ? layerOpacity : undefined}
            />
          </div>
        </section>

        <div
          role="separator"
          aria-orientation="vertical"
          title="Перетащите, чтобы изменить ширину панелей"
          className="mx-1 w-1.5 shrink-0 cursor-col-resize rounded bg-line/60 hover:bg-accent/60"
          onPointerDown={beginDrag}
          onPointerMove={moveDrag}
          onPointerUp={endDrag}
          onPointerCancel={endDrag}
        />

        <section className="flex min-w-0 flex-1 flex-col overflow-hidden rounded-lg border border-line">
          <header className="flex h-8 shrink-0 items-center gap-2 border-b border-line bg-panel px-2 text-[11px]">
            <span className="font-semibold text-body">Результат</span>
            <select
              className="ml-auto rounded border border-line bg-field px-1.5 py-0.5 text-[11px] text-body"
              value={rightSource}
              onChange={(event) => setRightSource(event.target.value)}
              title="Что показывать в правой панели"
            >
              <option value="current">Текущая версия перевода</option>
              <option value="original">Только очищенный рисунок</option>
              {versions.map((version) => (
                <option key={version.id} value={version.id}>
                  {version.name}
                </option>
              ))}
            </select>
            <span className="text-muted">Объектов: {rightItems.length}</span>
            <span className="ml-1 flex items-center gap-0.5">
              <button className="icon-btn h-6 w-6" title="Уменьшить правую панель" onClick={() => zoomPane("right", 1 / 1.2)}>
                <Minus size={11} />
              </button>
              <span className="w-9 text-center text-muted">{Math.round(right.zoom * 100)}%</span>
              <button className="icon-btn h-6 w-6" title="Увеличить правую панель" onClick={() => zoomPane("right", 1.2)}>
                <Plus size={11} />
              </button>
            </span>
          </header>
          <div className="min-h-0 flex-1">
            <ViewportPane
              testId="split-right"
              doc={doc}
              rev={rev}
              viewport={right}
              onViewportChange={applyRight}
              layers={rightLayers}
              items={rightItems}
              selectedIds={rightEditable ? selectedIds : []}
              onSelectItem={
                rightEditable
                  ? (id, additive) => {
                      if (!id) return onSelectIds([]);
                      onSelectIds(additive ? [...new Set([...selectedIds, id])] : [id]);
                    }
                  : undefined
              }
              onSelectItems={rightEditable ? (ids) => onSelectIds(ids) : undefined}
              onMoveItems={rightEditable ? onMoveItems : undefined}
              onTransformItem={rightEditable ? onTransformItem : undefined}
              onEditText={rightEditable ? onEditText : undefined}
              layerOpacity={rightEditable ? layerOpacity : undefined}
            />
          </div>
        </section>

        {mobile && (
          <section className="ml-1.5 flex w-[290px] shrink-0 flex-col overflow-hidden rounded-lg border border-line">
            <header className="flex h-8 shrink-0 items-center gap-2 border-b border-line bg-panel px-2 text-[11px]">
              <Smartphone size={12} className="text-accent" />
              <span className="font-semibold text-body">Мобильная</span>
              <span className="text-muted">{Math.round(mobileView.zoom * 100)}%</span>
              <span className="ml-auto flex items-center gap-0.5">
                <button className="icon-btn h-6 w-6" title="Уменьшить мобильную версию" onClick={() => zoomPane("mobile", 1 / 1.2)}>
                  <Minus size={11} />
                </button>
                <button className="icon-btn h-6 w-6" title="Увеличить мобильную версию" onClick={() => zoomPane("mobile", 1.2)}>
                  <Plus size={11} />
                </button>
              </span>
            </header>
            <div className="flex min-h-0 flex-1 justify-center bg-black/60 p-2">
              <div className="h-full w-full max-w-[260px] overflow-hidden rounded-[20px] border-2 border-line bg-black shadow-xl">
                <ViewportPane
                  testId="split-mobile"
                  doc={doc}
                  rev={rev}
                  viewport={mobileView}
                  onViewportChange={setMobileView}
                  layers={rightLayers}
                  items={items}
                  fontScale={1.25}
                  layerOpacity={layerOpacity}
                />
              </div>
            </div>
          </section>
        )}
      </div>
    </div>
  );
}
