import { useCallback, useEffect, useRef, useState } from "react";
import { Eye, Link2, Maximize2, Minus, Plus, SplitSquareHorizontal, Unlink2, X } from "lucide-react";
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
  onClose: () => void;
}

interface SyncPrefs {
  zoom: boolean;
  pan: boolean;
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
  onClose,
}: Props) {
  const containerRef = useRef<HTMLDivElement>(null);
  const [width, setWidth] = useState(900);
  const [sync, setSync] = useState<SyncPrefs>(loadSync);
  const [left, setLeft] = useState<Viewport>({ x: 24, y: 24, zoom: 0.6 });
  const [right, setRight] = useState<Viewport>({ x: 24, y: 24, zoom: 0.6 });
  const [selectedRegionId, setSelectedRegionId] = useState<string | null>(null);
  const [rightSource, setRightSource] = useState<string>("current");
  const [leftSource, setLeftSource] = useState<string>("original");

  useEffect(() => {
    try {
      localStorage.setItem(SYNC_KEY, JSON.stringify(sync));
    } catch {
      // ignore storage failures
    }
  }, [sync]);

  useEffect(() => {
    const container = containerRef.current;
    if (!container) return;
    const observer = new ResizeObserver(() => {
      setWidth(Math.max(320, container.clientWidth));
    });
    observer.observe(container);
    setWidth(Math.max(320, container.clientWidth));
    return () => observer.disconnect();
  }, []);

  const paneWidth = Math.max(160, (width - 12) / 2);

  const fit = useCallback(() => {
    const zoom = Math.min(4, Math.max(0.03, (paneWidth - 40) / Math.max(1, doc.width)));
    const next = { x: 20, y: 20, zoom };
    setLeft(next);
    setRight(next);
  }, [doc.width, paneWidth]);

  useEffect(() => {
    fit();
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [doc.width, doc.height]);

  useEffect(() => {
    if (pageY === null || pageY === undefined) return;
    setLeft((previous) => ({ ...previous, y: 24 - pageY * previous.zoom }));
    setRight((previous) => ({ ...previous, y: 24 - pageY * previous.zoom }));
  }, [pageY]);

  // Pan is stored in screen pixels. When the panes have different zoom levels the
  // same world point must stay aligned, so the mirrored pan is scaled by the zoom ratio.
  const mirrorPan = (from: Viewport, to: Viewport, targetZoom: number) => {
    if (!sync.pan) return { x: to.x, y: to.y };
    const ratio = targetZoom / from.zoom;
    return { x: from.x * ratio, y: from.y * ratio };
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

  const zoomPane = (side: "left" | "right", factor: number) => {
    if (side === "left") {
      applyLeft({ ...left, zoom: Math.min(8, Math.max(0.03, left.zoom * factor)) });
    } else {
      applyRight({ ...right, zoom: Math.min(8, Math.max(0.03, right.zoom * factor)) });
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

  return (
    <div className="flex h-full flex-col bg-ink" ref={containerRef}>
      <div className="flex h-10 shrink-0 items-center gap-2 border-b border-line bg-surface px-2 text-[11px]">
        <span className="flex items-center gap-1.5 font-semibold text-body">
          <SplitSquareHorizontal size={15} /> Split View
        </span>
        <span className="text-muted">Слева: оригинал · Справа: результат</span>
        <div className="ml-auto flex items-center gap-1">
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

      <div className="flex min-h-0 flex-1 gap-1.5 p-1.5">
        <section className="flex min-w-0 flex-1 flex-col overflow-hidden rounded-lg border border-line">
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
              layers={["original"]}
              items={leftItems}
              selectedIds={leftSource === "original" ? [] : selectedIds}
              onSelectItem={leftSource === "original" ? undefined : (id, additive) => {
                if (!id) return onSelectIds([]);
                onSelectIds(additive ? [...new Set([...selectedIds, id])] : [id]);
              }}
              onSelectItems={
                leftSource === "original"
                  ? undefined
                  : (ids) => onSelectIds(ids)
              }
              onMoveItems={leftSource === "original" ? undefined : onMoveItems}
              onTransformItem={leftSource === "original" ? undefined : onTransformItem}
              onEditText={onEditText}
              regions={regions}
              selectedRegionId={selectedRegionId}
              onSelectRegion={(region) => setSelectedRegionId(region?.id ?? null)}
            />
          </div>
        </section>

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
              layers={["clean"]}
              items={rightItems}
              selectedIds={selectedIds}
              onSelectItem={(id, additive) => {
                if (!id) return onSelectIds([]);
                onSelectIds(additive ? [...new Set([...selectedIds, id])] : [id]);
              }}
              onSelectItems={(ids) => onSelectIds(ids)}
              onMoveItems={onMoveItems}
              onTransformItem={onTransformItem}
              onEditText={onEditText}
            />
          </div>
        </section>
      </div>
    </div>
  );
}
