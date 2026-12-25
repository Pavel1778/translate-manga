import { useCallback, useEffect, useRef, useState } from "react";
import {
  ArrowLeftRight,
  Columns2,
  Eye,
  EyeOff,
  Link2,
  Maximize2,
  Minus,
  Plus,
  RotateCcw,
  Rows2,
  Smartphone,
  SplitSquareHorizontal,
  Unlink2,
  X,
} from "lucide-react";
import type {
  DocInfo,
  Item,
  OcrRegion,
  PageInfo,
  ProjectVersion,
  TextItem,
  Viewport,
} from "../types";
import {
  loadSplitLayout,
  loadSplitSync,
  saveSplitLayout,
  saveSplitSync,
  type SplitLayout,
} from "../lib/splitPrefs";
import {
  alignToPage,
  fitPageWidth,
  mirrorViewport,
  pageOffset,
  type SyncPrefs,
} from "../lib/windowSync";
import ViewportPane from "./ViewportPane";

interface Props {
  doc: DocInfo;
  rev: number;
  items: Item[];
  regions: OcrRegion[];
  versions: ProjectVersion[];
  selectedIds: string[];
  pages?: PageInfo[];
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

type HiddenPane = "none" | "left" | "right";

const EMPTY_PAGES: PageInfo[] = [];

const pageIndexForY = (pages: PageInfo[], y: number): number => {
  let index = 0;
  pages.forEach((page, position) => {
    if (y >= page.y) index = position;
  });
  return index;
};

export default function SplitView({
  doc,
  rev,
  items,
  regions,
  versions,
  selectedIds,
  pages = EMPTY_PAGES,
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
  const initialLayout = useRef(loadSplitLayout()).current;
  const [sync, setSync] = useState<SyncPrefs>(loadSplitSync);
  const [ratio, setRatio] = useState(initialLayout.ratio);
  const [mobile, setMobile] = useState(initialLayout.mobile);
  const [layout, setLayout] = useState<SplitLayout>(initialLayout.layout);
  const [hidden, setHidden] = useState<HiddenPane>("none");
  const [left, setLeft] = useState<Viewport>({ x: 24, y: 24, zoom: 0.6 });
  const [right, setRight] = useState<Viewport>({ x: 24, y: 24, zoom: 0.6 });
  const [mobileView, setMobileView] = useState<Viewport>({ x: 10, y: 24, zoom: 0.35 });
  const [selectedRegionId, setSelectedRegionId] = useState<string | null>(null);
  const [rightSource, setRightSource] = useState<string>(initialLayout.rightSource);
  const [leftSource, setLeftSource] = useState<string>(initialLayout.leftSource);
  const [leftPage, setLeftPage] = useState(0);
  const [rightPage, setRightPage] = useState(0);
  const dragRef = useRef(false);

  useEffect(() => {
    saveSplitSync(sync);
  }, [sync]);

  useEffect(() => {
    saveSplitLayout({ ratio, mobile, leftSource, rightSource, layout });
  }, [ratio, mobile, leftSource, rightSource, layout]);

  const fit = useCallback(() => {
    const container = containerRef.current;
    const width = container ? container.clientWidth : 900;
    const leftPane = Math.max(160, (width * ratio) / 100 - 40);
    const pageWidth = pages[leftPage]?.width ?? doc.width;
    const zoom = fitPageWidth(pageWidth, leftPane);
    const leftPageY = pageOffset(pages, leftPage);
    const rightPageY = pageOffset(pages, rightPage);
    setLeft({ x: 20, y: 20 - leftPageY * zoom, zoom });
    setRight({ x: 20, y: 20 - rightPageY * zoom, zoom });
    const mobileZoom = Math.min(4, Math.max(0.03, 260 / Math.max(1, doc.width)));
    setMobileView({ x: 10, y: 24, zoom: mobileZoom });
  }, [doc.width, leftPage, pages, ratio, rightPage]);

  useEffect(() => {
    fit();
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [doc.width, doc.height]);

  useEffect(() => {
    if (pageY === null || pageY === undefined) return;
    if (!sync.page) return;
    const index = pages.length ? pageIndexForY(pages, pageY) : 0;
    setLeftPage(index);
    setRightPage(index);
    setLeft((previous) => alignToPage(previous, pageOffset(pages, index)));
    setRight((previous) => alignToPage(previous, pageOffset(pages, index)));
    setMobileView((previous) => ({ ...previous, y: 24 - pageY * previous.zoom }));
  }, [pageY, pages, sync.page]);

  useEffect(() => {
    if (!sync.page) return;
    setRightPage(leftPage);
    setRight((previous) => alignToPage(previous, pageOffset(pages, leftPage)));
  }, [sync.page, leftPage, pages]);

  const applyLeft = (next: Viewport) => {
    setLeft(next);
    setRight((previous) => mirrorViewport(next, previous, sync));
  };

  const applyRight = (next: Viewport) => {
    setRight(next);
    setLeft((previous) => mirrorViewport(next, previous, sync));
  };

  const zoomBy = (factor: number) => {
    applyLeft({ ...left, zoom: Math.min(8, Math.max(0.03, left.zoom * factor)) });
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

  const changePage = (side: "left" | "right", index: number) => {
    const pageYValue = pageOffset(pages, index);
    if (side === "left") {
      setLeftPage(index);
      if (sync.page) setRightPage(index);
      setLeft((previous) => alignToPage(previous, pageYValue));
      if (sync.page) {
        setRight((previous) => alignToPage(previous, pageYValue));
      }
    } else {
      setRightPage(index);
      if (sync.page) setLeftPage(index);
      setRight((previous) => alignToPage(previous, pageYValue));
      if (sync.page) {
        setLeft((previous) => alignToPage(previous, pageYValue));
      }
    }
  };

  const swap = () => {
    setLeftSource(rightSource);
    setRightSource(leftSource);
    setLeft(right);
    setRight(left);
    setLeftPage(rightPage);
    setRightPage(leftPage);
    setHidden((value) => (value === "left" ? "right" : value === "right" ? "left" : "none"));
  };

  const resetLayout = () => {
    setLayout("horizontal");
    setRatio(50);
    setHidden("none");
    setSync({ zoom: true, pan: true, scroll: true, page: true });
    fit();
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
  const rightLayers = rightSource === "original" ? ["original"] : ["clean"];
  // Snapshots and the untouched original are read-only: editing them would
  // silently move objects in the current document.
  const leftEditable = leftSource === "current";
  const rightEditable = rightSource === "current";

  const showLeft = hidden !== "left";
  const showRight = hidden !== "right";

  const pageSelect = (side: "left" | "right") => {
    if (pages.length <= 1) return null;
    const value = side === "left" ? leftPage : rightPage;
    return (
      <select
        className="rounded border border-line bg-field px-1.5 py-0.5 text-[11px] text-body"
        value={Math.min(value, pages.length - 1)}
        onChange={(event) => changePage(side, Number(event.target.value))}
        title={side === "left" ? "Страница левой панели" : "Страница правой панели"}
      >
        {pages.map((page, index) => (
          <option key={page.index} value={index}>
            {index + 1}. {page.name}
          </option>
        ))}
      </select>
    );
  };

  return (
    <div className="flex h-full flex-col bg-ink" ref={containerRef}>
      <div className="flex h-10 shrink-0 items-center gap-2 border-b border-line bg-surface px-2 text-[11px]">
        <span className="flex items-center gap-1.5 font-semibold text-body">
          <SplitSquareHorizontal size={15} /> Split View
        </span>
        <span className="hidden text-muted xl:inline">
          Слева: оригинал · Справа: результат
        </span>
        <div className="ml-auto flex items-center gap-1">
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
            className={`icon-btn h-8 w-8 ${hidden === "left" ? "icon-btn-active" : ""}`}
            title={hidden === "left" ? "Показать левую панель" : "Скрыть левую панель"}
            onClick={() => setHidden((value) => (value === "left" ? "none" : "left"))}
          >
            {hidden === "left" ? <EyeOff size={14} /> : <Eye size={14} />}
          </button>
          <button className="icon-btn h-8 w-8" title="Сбросить компоновку" onClick={resetLayout}>
            <RotateCcw size={14} />
          </button>
          <button
            className={`icon-btn h-8 w-8 ${mobile ? "icon-btn-active" : ""}`}
            title="Мобильная версия рядом"
            onClick={() => setMobile((value) => !value)}
          >
            <Smartphone size={14} />
          </button>
          <span className="mx-1 h-5 w-px bg-line" />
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
          <button
            className={`icon-btn h-8 w-8 ${sync.scroll ? "icon-btn-active" : ""}`}
            title="Синхронная прокрутка"
            onClick={() => setSync((value) => ({ ...value, scroll: !value.scroll }))}
          >
            {sync.scroll ? <Link2 size={13} /> : <Unlink2 size={13} />}
          </button>
          <button
            className={`icon-btn h-8 w-8 ${sync.page ? "icon-btn-active" : ""}`}
            title="Синхронизация страниц"
            onClick={() => setSync((value) => ({ ...value, page: !value.page }))}
          >
            <Columns2 size={13} />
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

      <div className={`flex min-h-0 flex-1 p-1.5 ${layout === "horizontal" ? "flex-row" : "flex-col"}`}>
        {showLeft && (
          <section
            className="flex min-h-0 min-w-0 flex-col overflow-hidden rounded-lg border border-line"
            style={{ flexBasis: `${ratio}%`, flexGrow: 0, flexShrink: 0 }}
          >
            <header className="flex h-8 shrink-0 items-center gap-2 border-b border-line bg-panel px-2 text-[11px]">
              <span className="font-semibold text-body">Слева</span>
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
              {pageSelect("left")}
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
        )}

        {showLeft && showRight && (
          <div
            role="separator"
            aria-orientation={layout === "horizontal" ? "vertical" : "horizontal"}
            title="Перетащите, чтобы изменить ширину панелей"
            className={`shrink-0 rounded bg-line/60 hover:bg-accent/60 ${
              layout === "horizontal" ? "mx-1 w-1.5 cursor-col-resize" : "my-1 h-1.5 cursor-row-resize"
            }`}
            onPointerDown={beginDrag}
            onPointerMove={moveDrag}
            onPointerUp={endDrag}
            onPointerCancel={endDrag}
          />
        )}

        {showRight && (
          <section className="flex min-h-0 min-w-0 flex-1 flex-col overflow-hidden rounded-lg border border-line">
            <header className="flex h-8 shrink-0 items-center gap-2 border-b border-line bg-panel px-2 text-[11px]">
              <span className="font-semibold text-body">Справа</span>
              <select
                className="ml-auto rounded border border-line bg-field px-1.5 py-0.5 text-[11px] text-body"
                value={rightSource}
                onChange={(event) => setRightSource(event.target.value)}
                title="Что показывать в правой панели"
              >
                <option value="current">Текущая версия перевода</option>
                <option value="original">Только рисунок + OCR</option>
                {versions.map((version) => (
                  <option key={version.id} value={version.id}>
                    {version.name}
                  </option>
                ))}
              </select>
              {pageSelect("right")}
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
                layerOpacity={rightSource === "current" ? layerOpacity : undefined}
              />
            </div>
          </section>
        )}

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
