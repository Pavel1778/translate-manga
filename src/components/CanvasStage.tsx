import {
  forwardRef,
  useCallback,
  useEffect,
  useImperativeHandle,
  useMemo,
  useRef,
  useState,
  type Dispatch,
  type SetStateAction,
} from "react";
import type Konva from "konva";
import type { KonvaEventObject } from "konva/lib/Node";
import {
  Circle,
  Ellipse,
  Group,
  Image as KonvaImage,
  Layer,
  Line,
  Rect,
  Stage,
  Text as KonvaText,
  Transformer,
} from "react-konva";
import { applyBrush, applyStamp, fillFlood, getPixel, getTile, inpaintMask, restoreBrush } from "../lib/api";
import { toHex } from "../lib/color";
import { selectInRect, toggleSelection } from "../lib/selection";
import { startFpsSampling } from "../lib/readouts";
import { expandSelectionWithGroups } from "../lib/grouping";
import {
  CROP_CURSORS,
  CROP_HANDLES,
  clampRect,
  cropHandleAt,
  normalizeRect,
  pointInEllipse,
  pointInPolygon,
  pointInRect,
  resizeRect,
  type Point,
} from "../lib/geometry";
import type {
  BrushSettings,
  DocInfo,
  InteractionMode,
  Item,
  LayersState,
  OcrRegion,
  PageInfo,
  Selection,
  ShapeItem,
  ShapeStyle,
  TextItem,
  TextStyle,
  Tool,
} from "../types";
import VectorNode from "./VectorNode";
import TextOverlay from "./editor/TextOverlay";

const TILE = 640;

export interface CanvasHandle {
  zoomIn: () => void;
  zoomOut: () => void;
  fitWidth: () => void;
  actualSize: () => void;
  goToPage: (y: number) => void;
  centerOnItem: (item: Item) => void;
  getViewport: () => { pan: { x: number; y: number }; zoom: number };
  setZoom: (zoom: number, anchor?: Point) => void;
  setPan: (pan: { x: number; y: number }) => void;
  /**
   * Drop cached tiles for one strip rectangle, or all of them when `rect` is
   * omitted. Local edits pass their patch rect so an undo does not refetch the
   * whole chapter.
   */
  invalidateTiles: (rect?: Selection | null) => void;
  /** Scroll by a fraction of the visible height (negative scrolls up). */
  scrollByViewport: (fraction: number) => void;
  /** Total scrollable height in screen pixels at the current zoom. */
  getScrollMetrics: () => { offset: number; total: number; viewport: number };
  /** Scroll to an absolute screen pixel offset. */
  scrollTo: (offset: number) => void;
}

export interface SplitPreview {
  orientation: "horizontal" | "vertical";
  position: number;
}

interface Props {
  doc: DocInfo;
  rev: number;
  /** Stable per-document identity (docId:epoch) so two same-size documents do
   *  not share cached tiles after a switch. */
  docKey?: string;
  items: Item[];
  tool: Tool;
  brush: BrushSettings;
  textStyle: TextStyle;
  shapeStyle: ShapeStyle;
  selection: Selection | null;
  setSelection: (selection: Selection | null) => void;
  maskPoints: number[][];
  setMaskPoints: Dispatch<SetStateAction<number[][]>>;
  layers: LayersState;
  pages?: PageInfo[];
  renderItems?: Item[];
  selectableItems?: Item[];
  layerOpacity?: Map<string, number>;
  ocrRegions?: OcrRegion[];
  selectedRegionId?: string | null;
  showOcr?: boolean;
  onSelectRegion?: (region: OcrRegion | null) => void;
  /** Move or resize an OCR region; coordinates are canvas-global. */
  onRegionMoved?: (id: string, x: number, y: number, w: number, h: number) => void;
  guides?: { horizontal: number[]; vertical: number[] };
  showGrid?: boolean;
  gridSize?: number;
  showPageBounds?: boolean;
  compare?: boolean;
  onToggleCompare?: () => void;
  cropRect?: Selection | null;
  setCropRect?: (rect: Selection | null) => void;
  cropAspect?: number;
  /** Fired when the OCR tool's selection drag ends with a usable rectangle. */
  onOcrSelect?: (rect: Selection) => void;
  /** Recognised lines of the current OCR selection (0..1 fractions of the box). */
  ocrLines?: Array<{ x: number; y: number; w: number; h: number }>;
  splitPreview?: SplitPreview | null;
  editingTextId?: string | null;
  onItemsChange: (next: Item[], label: string) => void;
  onRasterChange: (label: string) => void;
  onTextEdit: (item: TextItem) => void;
  onCreateText?: (x: number, y: number) => void;
  /** Called after a shape is committed so the editor can select and reveal it. */
  onShapeCreated?: (item: Item) => void;
  onTextDraft?: (id: string, text: string) => void;
  onTextCommit?: () => void;
  onTextCancel?: () => void;
  onToggleTextFormat?: (kind: "bold" | "italic" | "underline") => void;
  onToolChange: (tool: Tool) => void;
  onColorPicked: (color: string) => void;
  onZoomChange: (zoom: number) => void;
  onCursorChange: (x: number, y: number) => void;
  /** Reports the scroll position so the page scrollbar can mirror it. */
  onScrollChange?: (metrics: { offset: number; total: number; viewport: number }) => void;
  onSelectionChange: (selection: Selection | null) => void;
  onMessage: (text: string) => void;
  onModeChange?: (mode: InteractionMode) => void;
  onSplitPoint?: (position: number, orientation: "horizontal" | "vertical") => void;
  /**
   * Cut the page under the drag along the drawn line. Coordinates are
   * page-local, because the backend splits a single page.
   */
  onSplitLine?: (line: { x1: number; y1: number; x2: number; y2: number }) => void;
  onEmptyClick?: (y: number) => void;
  onContextMenu?: (payload: {
    x: number;
    y: number;
    screenX: number;
    screenY: number;
    itemId?: string;
  }) => void;
  selectedIds: string[];
  setSelectedIds: (ids: string[]) => void;
}

const clamp = (value: number, min: number, max: number) =>
  Math.min(max, Math.max(min, value));

const CanvasStage = forwardRef<CanvasHandle, Props>(function CanvasStage(
  {
    doc,
    rev,
    docKey,
    items,
    tool,
    brush,
    textStyle,
    shapeStyle,
    selection,
    setSelection,
    maskPoints,
    setMaskPoints,
    layers,
    pages = [],
    renderItems,
    selectableItems,
    layerOpacity,
    ocrRegions = [],
    selectedRegionId = null,
    showOcr = true,
    onSelectRegion,
    onRegionMoved,
    guides = { horizontal: [], vertical: [] },
    showGrid = false,
    gridSize = 100,
    showPageBounds = true,
    compare = false,
    onToggleCompare,
    cropRect = null,
    setCropRect,
    cropAspect = 0,
    onOcrSelect,
    ocrLines,
    splitPreview = null,
    editingTextId = null,
    onItemsChange,
    onRasterChange,
    onTextEdit,
    onCreateText,
    onShapeCreated,
    onTextDraft,
    onTextCommit,
    onTextCancel,
    onToggleTextFormat,
    onColorPicked,
    onZoomChange,
    onCursorChange,
    onScrollChange,
    onSelectionChange,
    onMessage,
    onModeChange,
    onSplitPoint,
    onSplitLine,
    onEmptyClick,
    onContextMenu,
    selectedIds,
    setSelectedIds,
  },
  ref
) {
  const containerRef = useRef<HTMLDivElement>(null);
  const stageRef = useRef<Konva.Stage>(null);
  const transformerRef = useRef<Konva.Transformer>(null);
  const ocrTransformerRef = useRef<Konva.Transformer>(null);
  const regionNodesRef = useRef<Map<string, Konva.Rect>>(new Map());
  const nodesRef = useRef<Map<string, Konva.Group>>(new Map());
  const tilesRef = useRef<Map<string, HTMLCanvasElement>>(new Map());
  const loadingRef = useRef<Set<string>>(new Set());
  const visibleTilesRef = useRef<Set<string>>(new Set());
  const [tileTick, setTileTick] = useState(0);
  const [canvasColor, setCanvasColor] = useState("#0b0d11");

  useEffect(() => {
    const read = () => {
      const raw = getComputedStyle(document.documentElement)
        .getPropertyValue("--c-canvas")
        .trim();
      const parts = raw.split(/\s+/).map(Number);
      if (parts.length === 3 && parts.every(Number.isFinite)) {
        setCanvasColor(`rgb(${parts[0]}, ${parts[1]}, ${parts[2]})`);
      }
    };
    read();
    const observer = new MutationObserver(read);
    observer.observe(document.documentElement, {
      attributes: true,
      attributeFilter: ["data-theme", "class"],
    });
    return () => observer.disconnect();
  }, []);
  const [size, setSize] = useState({ width: 900, height: 700 });
  const [pan, setPan] = useState({ x: 40, y: 24 });
  const [zoom, setZoom] = useState(1);
  const [strokePoints, setStrokePoints] = useState<number[][]>([]);
  const [maskDraft, setMaskDraft] = useState<number[][]>([]);
  const [draft, setDraft] = useState<Selection | null>(null);
  const [marquee, setMarquee] = useState<Selection | null>(null);
  const [ellipseDraft, setEllipseDraft] = useState<Selection | null>(null);
  const [lasso, setLasso] = useState<Point[]>([]);
  const [stampSource, setStampSource] = useState<[number, number] | null>(null);
  const [hoverHandle, setHoverHandle] = useState<string | null>(null);
  const [tileError, setTileError] = useState<string | null>(null);
  const [compareRatio, setCompareRatio] = useState(0.5);
  const [compareDragging, setCompareDragging] = useState(false);
  const identity = docKey ?? `${doc.width}x${doc.height}`;
  const revRef = useRef(rev);
  const docKeyRef = useRef(identity);
  const cropRectRef = useRef<Selection | null>(cropRect);
  revRef.current = rev;
  docKeyRef.current = identity;
  cropRectRef.current = cropRect;

  useEffect(() => {
    if (!compareDragging) return;
    const move = (event: PointerEvent) => {
      const rect = containerRef.current?.getBoundingClientRect();
      if (!rect || rect.width <= 0) return;
      setCompareRatio(
        Math.min(0.98, Math.max(0.02, (event.clientX - rect.left) / rect.width))
      );
    };
    const up = () => setCompareDragging(false);
    window.addEventListener("pointermove", move);
    window.addEventListener("pointerup", up);
    return () => {
      window.removeEventListener("pointermove", move);
      window.removeEventListener("pointerup", up);
    };
  }, [compareDragging]);

  const strokeRef = useRef<number[][]>([]);
  const maskStrokeRef = useRef<number[][]>([]);
  const marqueeStartRef = useRef<{ x: number; y: number } | null>(null);
  const selectionStartRef = useRef<{ x: number; y: number } | null>(null);
  const shapeStartRef = useRef<{ x: number; y: number } | null>(null);
  const panningRef = useRef<{ x: number; y: number } | null>(null);
  const spaceRef = useRef(false);
  const strokeSourceRef = useRef<[number, number] | null>(null);
  const drawingRef = useRef(false);
  const lassoRef = useRef<Point[]>([]);
  const splitDragRef = useRef<{ start: Point; end: Point } | null>(null);
  const [splitLine, setSplitLine] = useState<{ x1: number; y1: number; x2: number; y2: number } | null>(
    null
  );
  const cropDragRef = useRef<
    | { mode: "new"; start: Point }
    | { mode: "move"; start: Point; origin: Selection }
    | { mode: "resize"; handle: string; origin: Selection }
    | null
  >(null);

  const selectable = useMemo(
    () => selectableItems ?? items,
    [items, selectableItems]
  );
  const orderedItems = renderItems ?? items;
  const selectableIds = useMemo(
    () => new Set(selectable.map((item) => item.id)),
    [selectable]
  );
  const editingItem = useMemo(
    () => (editingTextId ? (items.find((item) => item.id === editingTextId) as TextItem | undefined) : undefined),
    [editingTextId, items]
  );

  const setMode = useCallback(
    (mode: InteractionMode) => onModeChange?.(mode),
    [onModeChange]
  );

  const register = useCallback((id: string, node: Konva.Group | null) => {
    if (node) nodesRef.current.set(id, node);
    else nodesRef.current.delete(id);
  }, []);

  useEffect(() => startFpsSampling(), []);

  useEffect(() => {
    const container = containerRef.current;
    if (!container) return;
    const observer = new ResizeObserver(() => {
      setSize({
        width: Math.max(200, container.clientWidth),
        height: Math.max(200, container.clientHeight),
      });
    });
    observer.observe(container);
    setSize({
      width: Math.max(200, container.clientWidth),
      height: Math.max(200, container.clientHeight),
    });
    return () => observer.disconnect();
  }, []);

  useEffect(() => {
    const handleKeyDown = (event: KeyboardEvent) => {
      if (event.code !== "Space") return;
      const target = event.target as HTMLElement | null;
      if (
        target &&
        (target.tagName === "INPUT" ||
          target.tagName === "TEXTAREA" ||
          target.isContentEditable)
      ) {
        return;
      }
      spaceRef.current = true;
      event.preventDefault();
    };
    const handleKeyUp = (event: KeyboardEvent) => {
      if (event.code === "Space") spaceRef.current = false;
    };
    window.addEventListener("keydown", handleKeyDown);
    window.addEventListener("keyup", handleKeyUp);
    return () => {
      window.removeEventListener("keydown", handleKeyDown);
      window.removeEventListener("keyup", handleKeyUp);
    };
  }, []);

  const pointerScene = useCallback((): Point | null => {
    const stage = stageRef.current;
    if (!stage) return null;
    const pointer = stage.getPointerPosition();
    if (!pointer) return null;
    return { x: (pointer.x - pan.x) / zoom, y: (pointer.y - pan.y) / zoom };
  }, [pan.x, pan.y, zoom]);

  const applyZoom = useCallback(
    (nextZoom: number, anchor: Point) => {
      const clamped = clamp(nextZoom, 0.03, 8);
      const world = {
        x: (anchor.x - pan.x) / zoom,
        y: (anchor.y - pan.y) / zoom,
      };
      setPan({
        x: anchor.x - world.x * clamped,
        y: anchor.y - world.y * clamped,
      });
      setZoom(clamped);
      onZoomChange(clamped);
    },
    [onZoomChange, pan.x, pan.y, zoom]
  );

  // A page operation changes the strip geometry, so every cached tile is stale.
  // A local edit (brush, undo of a stroke) only touches one rectangle and must
  // not throw the whole cache away: refetching a long chapter's tiles is the
  // single most expensive part of an undo.
  const invalidateTiles = useCallback((rect?: Selection | null) => {
    if (!rect) {
      tilesRef.current.clear();
      loadingRef.current.clear();
      setTileTick((value) => value + 1);
      return;
    }
    const x0 = Math.max(0, Math.floor(rect.x / TILE));
    const y0 = Math.max(0, Math.floor(rect.y / TILE));
    const x1 = Math.floor((rect.x + rect.w) / TILE);
    const y1 = Math.floor((rect.y + rect.h) / TILE);
    for (let ty = y0; ty <= y1; ty += 1) {
      for (let tx = x0; tx <= x1; tx += 1) {
        for (const layer of ["clean", "original"]) {
          const key = `${layer}:${tx * TILE}:${ty * TILE}`;
          tilesRef.current.delete(key);
          loadingRef.current.delete(key);
        }
      }
    }
    setTileTick((value) => value + 1);
  }, []);

  useImperativeHandle(
    ref,
    () => ({
      zoomIn: () => applyZoom(zoom * 1.2, { x: size.width / 2, y: size.height / 2 }),
      zoomOut: () => applyZoom(zoom / 1.2, { x: size.width / 2, y: size.height / 2 }),
      fitWidth: () => {
        const next = clamp((size.width - 56) / doc.width, 0.03, 8);
        setZoom(next);
        setPan({ x: 28, y: 24 });
        onZoomChange(next);
      },
      actualSize: () => {
        setZoom(1);
        setPan({ x: 28, y: 24 });
        onZoomChange(1);
      },
      goToPage: (y: number) => {
        setPan({ x: 28, y: 24 - y * zoom });
      },
      centerOnItem: (item: Item) => {
        setPan({
          x: size.width / 2 - (item.x + item.w / 2) * zoom,
          y: size.height / 2 - (item.y + item.h / 2) * zoom,
        });
      },
      getViewport: () => ({ pan, zoom }),
      setZoom: (next: number, anchor?: Point) =>
        applyZoom(next, anchor ?? { x: size.width / 2, y: size.height / 2 }),
      setPan: (next: { x: number; y: number }) => setPan(next),
      invalidateTiles,
      scrollByViewport: (fraction: number) => {
        setPan((previous) => ({
          ...previous,
          y: clamp(
            previous.y - fraction * size.height,
            Math.min(0, size.height - doc.height * zoom - 24),
            24
          ),
        }));
      },
      getScrollMetrics: () => ({
        offset: Math.max(0, -pan.y),
        total: Math.max(0, doc.height * zoom),
        viewport: size.height,
      }),
      scrollTo: (offset: number) => {
        setPan((previous) => ({
          ...previous,
          y: clamp(
            -offset,
            Math.min(0, size.height - doc.height * zoom - 24),
            24
          ),
        }));
      },
    }),
    [applyZoom, doc.height, doc.width, invalidateTiles, onZoomChange, pan, size.height, size.width, zoom]
  );

  useEffect(() => {
    invalidateTiles(null);
  }, [doc.width, doc.height, rev, identity, invalidateTiles]);

  useEffect(() => {
    const requestRev = rev;
    const requestDocKey = identity;
    const left = Math.max(0, Math.floor(-pan.x / zoom / TILE));
    const top = Math.max(0, Math.floor(-pan.y / zoom / TILE));
    const right = Math.min(
      Math.ceil(doc.width / TILE),
      Math.ceil((size.width - pan.x) / zoom / TILE) + 1
    );
    const bottom = Math.min(
      Math.ceil(doc.height / TILE),
      Math.ceil((size.height - pan.y) / zoom / TILE) + 1
    );
    const visible = new Set<string>();
    visibleTilesRef.current = visible;
    const tasks: Array<() => Promise<void>> = [];

    const requestLayers: string[] = [];
    if (compare) {
      requestLayers.push("original", "clean");
    } else {
      if (layers.original) requestLayers.push("original");
      if (layers.clean) requestLayers.push("clean");
    }

    for (const layer of requestLayers) {
      for (let ty = top; ty < bottom; ty += 1) {
        for (let tx = left; tx < right; tx += 1) {
          const x = tx * TILE;
          const y = ty * TILE;
          const w = Math.min(TILE, doc.width - x);
          const h = Math.min(TILE, doc.height - y);
          if (w <= 0 || h <= 0) continue;
          const key = `${layer}:${x}:${y}`;
          visible.add(key);
          if (tilesRef.current.has(key) || loadingRef.current.has(key)) continue;
          loadingRef.current.add(key);
          tasks.push(async () => {
            try {
              const data = await getTile(x, y, w, h, layer);
              if (
                revRef.current !== requestRev ||
                docKeyRef.current !== requestDocKey ||
                !visibleTilesRef.current.has(key)
              ) {
                return;
              }
              const canvas = document.createElement("canvas");
              // Use the actual tile size: the backend may clamp it to the live
              // document, so the requested w/h can differ.
              canvas.width = data.width;
              canvas.height = data.height;
              canvas.getContext("2d")?.putImageData(data, 0, 0);
              tilesRef.current.set(key, canvas);
            } catch (error) {
              console.error("Не удалось загрузить тайл", error);
              setTileError(String(error));
            } finally {
              loadingRef.current.delete(key);
            }
          });
        }
      }
    }

    const worker = async () => {
      while (tasks.length > 0) {
        const task = tasks.shift();
        if (task) await task();
      }
    };

    if (tasks.length === 0) {
      // Nothing to fetch: a tick-driven re-run (after a partial invalidation)
      // must not schedule another one, or the effect would loop forever.
      return () => undefined;
    }
    Promise.all(Array.from({ length: 6 }, () => worker())).then(() => {
      if (revRef.current === requestRev && docKeyRef.current === requestDocKey) {
        setTileTick((value) => value + 1);
      }
    });

    for (const key of Array.from(tilesRef.current.keys())) {
      if (!visible.has(key)) tilesRef.current.delete(key);
    }

    return () => undefined;
  }, [
    doc.width,
    doc.height,
    rev,
    pan.x,
    pan.y,
    zoom,
    size.width,
    size.height,
    layers.original,
    layers.clean,
    compare,
    identity,
    // `invalidateTiles` bumps this after dropping specific tiles; without it the
    // effect would not re-run and the dropped tiles would stay blank.
    tileTick,
  ]);

  useEffect(() => {
    const nodes = selectedIds
      .map((id) => nodesRef.current.get(id))
      .filter((node): node is Konva.Group => !!node);
    const transformer = transformerRef.current;
    if (transformer) {
      transformer.nodes(nodes);
      transformer.getLayer()?.batchDraw();
    }
  }, [selectedIds, orderedItems, zoom, tileTick]);

  useEffect(() => {
    const transformer = ocrTransformerRef.current;
    if (!transformer) return;
    const node = selectedRegionId ? regionNodesRef.current.get(selectedRegionId) : undefined;
    transformer.nodes(node ? [node] : []);
    transformer.getLayer()?.batchDraw();
  }, [selectedRegionId, ocrRegions, showOcr, zoom]);

  useEffect(() => {
    if (tool !== "select") setSelectedIds([]);
  }, [tool, setSelectedIds]);

  const finishStroke = async (points: number[][]) => {
    if (points.length === 0) return;
    try {
      if (tool === "brush") {
        await applyBrush(points, brush.size, brush.hardness, brush.color, brush.opacity);
        onRasterChange("Кисть");
      } else if (tool === "eraser") {
        await restoreBrush(points, brush.size, brush.hardness);
        onRasterChange("Ластик");
      } else if (tool === "restore") {
        await inpaintMask(points, brush.inpaintRadius, brush.inpaintMethod);
        onRasterChange("Восстановление");
      } else if (tool === "stamp" && strokeSourceRef.current) {
        await applyStamp(points, strokeSourceRef.current, brush.stampSize);
        onRasterChange("Штамп");
      }
    } catch (error) {
      console.error(error);
      onMessage(`Ошибка инструмента: ${String(error)}`);
    }
  };

  const handleCropDown = (scene: Point) => {
    if (!setCropRect) return;
    const tolerance = 9 / zoom;
    if (cropRect) {
      const handle = cropHandleAt(scene, cropRect, tolerance);
      if (handle) {
        cropDragRef.current = { mode: "resize", handle, origin: cropRect };
        return;
      }
      if (pointInRect(scene, cropRect)) {
        cropDragRef.current = { mode: "move", start: scene, origin: cropRect };
        return;
      }
    }
    cropDragRef.current = { mode: "new", start: scene };
    const initial = clampRect(
      { x: scene.x, y: scene.y, w: 0, h: 0 },
      doc.width,
      doc.height
    );
    cropRectRef.current = initial;
    setCropRect(initial);
  };

  const handleMouseDown = (event: KonvaEventObject<MouseEvent>) => {
    const stage = stageRef.current;
    if (!stage) return;
    const pointer = stage.getPointerPosition();
    if (!pointer) return;

    if (
      event.evt.button === 1 ||
      (spaceRef.current && event.evt.button === 0) ||
      (tool === "hand" && event.evt.button === 0)
    ) {
      panningRef.current = { x: pointer.x, y: pointer.y };
      setMode("panning");
      return;
    }
    if (event.evt.button !== 0) return;

    const scene = pointerScene();
    if (!scene) return;

    if (tool === "crop" || tool === "ocr") {
      handleCropDown(scene);
      setMode("crop");
      return;
    }

    if (tool === "split") {
      // Shift keeps the old click-to-preview behaviour (axis-aligned cut);
      // a plain drag draws the cut line and performs it on release.
      if (event.evt.shiftKey) {
        const orientation = "vertical" as const;
        onSplitPoint?.(scene.y, orientation);
        setMode("split");
        return;
      }
      splitDragRef.current = { start: scene, end: scene };
      setSplitLine({ x1: scene.x, y1: scene.y, x2: scene.x, y2: scene.y });
      setMode("split");
      return;
    }

    if (tool === "select") {
      marqueeStartRef.current = scene;
      setMarquee({ x: scene.x, y: scene.y, w: 0, h: 0 });
      setMode("marquee");
      return;
    }

    if (tool === "pipette") {
      getPixel(
        Math.round(scene.x),
        Math.round(scene.y),
        layers.clean ? "clean" : "original"
      )
        .then(([r, g, b]) => onColorPicked(toHex(r, g, b)))
        .catch((error) => console.error(error));
      return;
    }

    if (tool === "fill") {
      fillFlood(Math.round(scene.x), Math.round(scene.y), brush.color, brush.fillTolerance ?? 24)
        .then(() => onRasterChange("Заливка"))
        .catch((error) => onMessage(`Заливка не удалась: ${String(error)}`));
      return;
    }

    if (tool === "rect" || tool === "ellipse-select") {
      selectionStartRef.current = scene;
      setSelection({ x: scene.x, y: scene.y, w: 0, h: 0 });
      setMode("marquee");
      return;
    }

    if (tool === "lasso") {
      lassoRef.current = [scene];
      setLasso([scene]);
      setMode("marquee");
      return;
    }

    if (tool === "brush" || tool === "eraser" || tool === "restore" || tool === "stamp") {
      if (tool === "stamp" && event.evt.altKey) {
        setStampSource([Math.round(scene.x), Math.round(scene.y)]);
        onMessage("Источник штампа задан. Alt+клик меняет источник.");
        return;
      }
      if (tool === "stamp" && !stampSource) {
        onMessage("Штамп: сначала зажмите Alt и кликните по участку фона-образцу.");
        return;
      }
      drawingRef.current = true;
      strokeRef.current = [[scene.x, scene.y]];
      strokeSourceRef.current = stampSource;
      setStrokePoints([...strokeRef.current]);
      setMode("drawing");
      return;
    }

    if (tool === "inpaint") {
      drawingRef.current = true;
      maskStrokeRef.current = [[scene.x, scene.y]];
      setMaskDraft([...maskStrokeRef.current]);
      setMode("drawing");
      return;
    }

    if (tool === "text") {
      if (onCreateText) onCreateText(scene.x, scene.y);
      else {
        const item: TextItem = {
          id: crypto.randomUUID(),
          kind: "text",
          x: scene.x,
          y: scene.y,
          w: 300,
          h: 150,
          rotation: 0,
          text: "",
          padding: 10,
          verticalAlign: "middle",
          autoFit: true,
          underline: false,
          letterSpacing: 0,
          ...textStyle,
          layer: "text",
        };
        onItemsChange([...items, item], "Добавлен текст");
        onTextEdit(item);
      }
      return;
    }

    if (
      tool === "shape-rect" ||
      tool === "shape-round" ||
      tool === "shape-ellipse" ||
      tool === "line"
    ) {
      shapeStartRef.current = scene;
      setDraft({ x: scene.x, y: scene.y, w: 0, h: 0 });
      setMode("drawing");
      return;
    }

    if (onEmptyClick) onEmptyClick(scene.y);
  };

  const handleMouseMove = () => {
    const stage = stageRef.current;
    if (!stage) return;
    const pointer = stage.getPointerPosition();
    if (!pointer) return;

    if (panningRef.current) {
      const dx = pointer.x - panningRef.current.x;
      const dy = pointer.y - panningRef.current.y;
      panningRef.current = { x: pointer.x, y: pointer.y };
      setPan((previous) => ({ x: previous.x + dx, y: previous.y + dy }));
      return;
    }

    const scene = pointerScene();
    if (!scene) return;
    onCursorChange(Math.round(scene.x), Math.round(scene.y));

    if (splitDragRef.current) {
      splitDragRef.current.end = scene;
      setSplitLine({
        x1: splitDragRef.current.start.x,
        y1: splitDragRef.current.start.y,
        x2: scene.x,
        y2: scene.y,
      });
      return;
    }

    if (tool === "crop" || tool === "ocr") {
      const drag = cropDragRef.current;
      if (drag && setCropRect) {
        let next: Selection;
        if (drag.mode === "new") {
          next = clampRect(normalizeRect(drag.start, scene), doc.width, doc.height);
        } else if (drag.mode === "move") {
          const dx = scene.x - drag.start.x;
          const dy = scene.y - drag.start.y;
          next = clampRect(
            { ...drag.origin, x: drag.origin.x + dx, y: drag.origin.y + dy },
            doc.width,
            doc.height
          );
        } else {
          next = clampRect(
            resizeRect(drag.origin, drag.handle, scene, 8 / zoom, cropAspect || undefined),
            doc.width,
            doc.height
          );
        }
        // Keep the latest rectangle in a ref: mouseup can run before React
        // re-renders, and OCR must see the selection made by this drag.
        cropRectRef.current = next;
        setCropRect(next);
        return;
      }
      if (cropRect) setHoverHandle(cropHandleAt(scene, cropRect, 9 / zoom));
      return;
    }

    if (drawingRef.current) {
      if (tool === "inpaint") {
        maskStrokeRef.current.push([scene.x, scene.y]);
        setMaskDraft([...maskStrokeRef.current]);
      } else {
        strokeRef.current.push([scene.x, scene.y]);
        setStrokePoints([...strokeRef.current]);
      }
      return;
    }

    if (marqueeStartRef.current) {
      const start = marqueeStartRef.current;
      const rect = normalizeRect(start, scene);
      setMarquee(rect);
      if (tool === "ellipse-select") setEllipseDraft(rect);
      return;
    }

    if (lassoRef.current.length > 0) {
      lassoRef.current = [...lassoRef.current, scene];
      setLasso(lassoRef.current);
      return;
    }

    if (selectionStartRef.current) {
      const start = selectionStartRef.current;
      setSelection(normalizeRect(start, scene));
      return;
    }

    if (shapeStartRef.current) {
      const start = shapeStartRef.current;
      setDraft(normalizeRect(start, scene));
    }
  };

  const finishSelection = (rect: Selection, additive: boolean) => {
    if (rect.w < 4 || rect.h < 4) return;
    if (tool === "ellipse-select") {
      const center = { x: rect.x + rect.w / 2, y: rect.y + rect.h / 2 };
      const picked = selectable.filter((item) =>
        pointInEllipse({ x: item.x + item.w / 2, y: item.y + item.h / 2 }, rect) ||
        pointInEllipse(center, { x: item.x, y: item.y, w: item.w, h: item.h })
      );
      setSelectedIds(
        expandSelectionWithGroups(
          items,
          additive ? Array.from(new Set([...selectedIds, ...picked.map((item) => item.id)])) : picked.map((item) => item.id)
        )
      );
    } else {
      const base = additive ? selectedIds : [];
      const picked = selectInRect(selectable, rect, base);
      setSelectedIds(expandSelectionWithGroups(items, picked));
    }
  };

  const handleMouseUp = () => {
    const stage = stageRef.current;
    const pointer = stage?.getPointerPosition();
    if (panningRef.current) {
      panningRef.current = null;
      setMode("idle");
      return;
    }

    if (splitDragRef.current) {
      const line = splitDragRef.current;
      splitDragRef.current = null;
      setSplitLine(null);
      setMode("idle");
      // Ignore accidental clicks: a cut needs a real line.
      if (Math.hypot(line.end.x - line.start.x, line.end.y - line.start.y) >= 8) {
        onSplitLine?.({
          x1: line.start.x,
          y1: line.start.y,
          x2: line.end.x,
          y2: line.end.y,
        });
      }
      return;
    }

    if (cropDragRef.current) {
      cropDragRef.current = null;
      setMode("idle");
      const rect = cropRectRef.current;
      if (tool === "ocr" && rect && rect.w >= 4 && rect.h >= 4) {
        onOcrSelect?.(rect);
      }
      return;
    }

    if (drawingRef.current) {
      drawingRef.current = false;
      setMode("idle");
      if (tool === "inpaint") {
        const stroke = maskStrokeRef.current;
        maskStrokeRef.current = [];
        setMaskDraft([]);
        if (stroke.length > 0) {
          setMaskPoints((previous) => [...previous, ...stroke]);
          onMessage("Маска готова. Нажмите «Применить inpainting».");
        }
      } else {
        const points = strokeRef.current;
        strokeRef.current = [];
        setStrokePoints([]);
        void finishStroke(points);
      }
      return;
    }

    if (marqueeStartRef.current) {
      const start = marqueeStartRef.current;
      marqueeStartRef.current = null;
      const additive = false;
      const scene = pointer && stage ? pointerScene() : null;
      setMarquee(null);
      setEllipseDraft(null);
      setMode("idle");
      if (start && scene) {
        const rect = normalizeRect(start, scene);
        if (rect.w >= 4 && rect.h >= 4) finishSelection(rect, additive);
      }
      return;
    }

    if (lassoRef.current.length > 0) {
      const polygon = lassoRef.current;
      lassoRef.current = [];
      setLasso([]);
      setMode("idle");
      if (polygon.length >= 3) {
        const picked = selectable.filter((item) =>
          pointInPolygon(
            { x: item.x + item.w / 2, y: item.y + item.h / 2 },
            polygon
          )
        );
        setSelectedIds(
          expandSelectionWithGroups(items, picked.map((item) => item.id))
        );
      }
      return;
    }

    if (selectionStartRef.current) {
      const start = selectionStartRef.current;
      selectionStartRef.current = null;
      const scene = pointer && stage ? pointerScene() : null;
      setMode("idle");
      if (start && scene) {
        const rect = normalizeRect(start, scene);
        if (rect.w < 5 || rect.h < 5) {
          setSelection(null);
          onSelectionChange(null);
        } else {
          setSelection(rect);
          onSelectionChange(rect);
        }
      }
      return;
    }

    if (shapeStartRef.current) {
      const start = shapeStartRef.current;
      shapeStartRef.current = null;
      const scene = pointer && stage ? pointerScene() : null;
      const current = scene ? normalizeRect(start, scene) : draft;
      setDraft(null);
      setMode("idle");
      if (!current) return;
      const width = current.w < 14 ? 240 : current.w;
      const height = current.h < 14 ? 150 : current.h;
      const kind =
        tool === "shape-round"
          ? "round"
          : tool === "shape-ellipse"
          ? "ellipse"
          : tool === "line"
          ? "line"
          : "rect";
      const item: ShapeItem = {
        id: crypto.randomUUID(),
        kind,
        x: current.x,
        y: current.y,
        w: width,
        h: height,
        rotation: 0,
        ...shapeStyle,
        layer: "shapes",
      };
      onItemsChange([...items, item], "Добавлена фигура");
      onShapeCreated?.(item);
    }
  };

  const handleWheel = (event: KonvaEventObject<WheelEvent>) => {
    event.evt.preventDefault();
    const stage = stageRef.current;
    if (!stage) return;
    const pointer = stage.getPointerPosition();
    if (!pointer) return;
    if (event.evt.ctrlKey || event.evt.metaKey) {
      const factor = event.evt.deltaY < 0 ? 1.12 : 1 / 1.12;
      applyZoom(zoom * factor, pointer);
    } else {
      setPan((previous) => ({ ...previous, y: previous.y - event.evt.deltaY }));
    }
  };

  useEffect(() => {
    onScrollChange?.({
      offset: Math.max(0, -pan.y),
      total: Math.max(0, doc.height * zoom),
      viewport: size.height,
    });
  }, [doc.height, onScrollChange, pan.y, size.height, zoom]);

  const worldTransform = { x: pan.x, y: pan.y, scaleX: zoom, scaleY: zoom };
  const strokeFlat = strokePoints.flat();
  const maskFlat = [...maskPoints, ...maskDraft].flat();
  const visibleWorld = {
    x0: -pan.x / zoom,
    y0: -pan.y / zoom,
    x1: (size.width - pan.x) / zoom,
    y1: (size.height - pan.y) / zoom,
  };
  const gridLines: Array<{ points: number[]; key: string }> = [];
  if (showGrid) {
    const step = Math.max(10, gridSize);
    const startX = Math.max(0, Math.floor(visibleWorld.x0 / step) * step);
    const endX = Math.min(doc.width, visibleWorld.x1);
    const startY = Math.max(0, Math.floor(visibleWorld.y0 / step) * step);
    const endY = Math.min(doc.height, visibleWorld.y1);
    for (let x = startX; x <= endX && gridLines.length < 400; x += step) {
      gridLines.push({ points: [x, Math.max(0, visibleWorld.y0), x, Math.min(doc.height, visibleWorld.y1)], key: `gx-${x}` });
    }
    for (let y = startY; y <= endY && gridLines.length < 400; y += step) {
      gridLines.push({ points: [Math.max(0, visibleWorld.x0), y, Math.min(doc.width, visibleWorld.x1), y], key: `gy-${y}` });
    }
  }

  const cursor = (() => {
    if (tool === "hand") return panningRef.current ? "grabbing" : "grab";
    if (tool === "crop") return hoverHandle ? CROP_CURSORS[hoverHandle] : "crosshair";
    if (tool === "text") return "text";
    if (tool === "select") return "default";
    return "crosshair";
  })();

  return (
    <div
      ref={containerRef}
      className="relative h-full w-full overflow-hidden bg-canvas"
      style={{
        cursor,
        backgroundImage:
          "radial-gradient(circle at 1px 1px, var(--canvas-dot) 1px, transparent 0)",
        backgroundSize: "22px 22px",
      }}
    >
      <Stage
        ref={stageRef}
        width={size.width}
        height={size.height}
        onMouseDown={handleMouseDown}
        onMouseMove={handleMouseMove}
        onMouseUp={handleMouseUp}
        onWheel={handleWheel}
        onContextMenu={(event) => {
          event.evt.preventDefault();
          const scene = pointerScene();
          if (!scene) return;
          const stage = stageRef.current;
          const pointer = stage?.getPointerPosition() ?? { x: 0, y: 0 };
          const target = stage?.getIntersection(pointer);
          const nodeId = target?.findAncestor?.("Group")?.id?.() ?? undefined;
          // The menu is rendered in screen space: pass the client position too,
          // otherwise it drifts away from the cursor at any zoom or pan.
          const clientX = event.evt.clientX;
          const clientY = event.evt.clientY;
          onContextMenu?.({
            x: scene.x,
            y: scene.y,
            screenX: clientX,
            screenY: clientY,
            itemId: nodeId,
          });
        }}
      >
        <Layer>
          <Group {...worldTransform}>
            {Array.from(tilesRef.current.entries())
              .sort(
                ([left], [right]) =>
                  (left.startsWith("original") ? 0 : 1) -
                  (right.startsWith("original") ? 0 : 1)
              )
              .map(([key, canvas]) => {
                const [layer, xs, ys] = key.split(":");
                if (compare) {
                  if (layer === "original") return null;
                } else {
                  if (layer === "clean" && !layers.clean) return null;
                  if (layer === "original" && !layers.original) return null;
                }
                return (
                  <KonvaImage
                    key={key}
                    image={canvas}
                    x={Number(xs)}
                    y={Number(ys)}
                    listening={false}
                  />
                );
              })}

            {pages
              .filter((page) => page.width < doc.width)
              .map((page) => (
                <Rect
                  key={`page-mask-${page.index}`}
                  x={page.width}
                  y={page.y}
                  width={doc.width - page.width}
                  height={page.height}
                  fill={canvasColor}
                  listening={false}
                />
              ))}

            {showPageBounds &&
              pages.map((page, index) => (
                <Group key={`page-${page.index}-${index}`} listening={false}>
                  <Line
                    points={[0, page.y, doc.width, page.y]}
                    stroke="rgba(124,156,255,0.35)"
                    strokeWidth={1 / zoom}
                    dash={[8 / zoom, 6 / zoom]}
                    listening={false}
                  />
                  <KonvaText
                    x={6 / zoom}
                    y={page.y + 4 / zoom}
                    text={`${index + 1}`}
                    fontSize={11 / zoom}
                    fill="rgba(124,156,255,0.9)"
                    listening={false}
                  />
                </Group>
              ))}

            {guides.horizontal.map((y, index) => (
              <Line
                key={`guide-h-${index}`}
                points={[0, y, doc.width, y]}
                stroke="rgba(0,200,255,0.75)"
                strokeWidth={1 / zoom}
                listening={false}
              />
            ))}
            {guides.vertical.map((x, index) => (
              <Line
                key={`guide-v-${index}`}
                points={[x, 0, x, doc.height]}
                stroke="rgba(0,200,255,0.75)"
                strokeWidth={1 / zoom}
                listening={false}
              />
            ))}

            {gridLines.map((line) => (
              <Line
                key={line.key}
                points={line.points}
                stroke="rgba(124,156,255,0.16)"
                strokeWidth={1 / zoom}
                listening={false}
              />
            ))}

            {showOcr &&
              ocrRegions.map((region) => {
                const selected = region.id === selectedRegionId;
                const low = region.confidence < 60;
                return (
                  <Rect
                    key={`ocr-${region.id}`}
                    ref={(node) => {
                      if (node) regionNodesRef.current.set(region.id, node);
                      else regionNodesRef.current.delete(region.id);
                    }}
                    x={region.x}
                    y={region.y}
                    width={region.w}
                    height={region.h}
                    stroke={selected ? "#ffd24d" : low ? "#ff8a5c" : "#39c07a"}
                    strokeWidth={(selected ? 2 : 1.2) / zoom}
                    dash={selected ? undefined : [5 / zoom, 3 / zoom]}
                    fill={selected ? "rgba(255,210,77,0.10)" : "rgba(57,192,122,0.05)"}
                    listening={onSelectRegion != null}
                    draggable={selected && onRegionMoved != null}
                    onMouseDown={(event) => {
                      event.cancelBubble = true;
                      onSelectRegion?.(region);
                    }}
                    onDragEnd={(event) => {
                      const node = event.target as Konva.Rect;
                      onRegionMoved?.(region.id, node.x(), node.y(), region.w, region.h);
                    }}
                    onTransformEnd={(event) => {
                      const node = event.target as Konva.Rect;
                      const width = Math.max(8, region.w * node.scaleX());
                      const height = Math.max(8, region.h * node.scaleY());
                      node.scaleX(1);
                      node.scaleY(1);
                      onRegionMoved?.(region.id, node.x(), node.y(), width, height);
                    }}
                  />
                );
              })}

            {orderedItems
              .filter((item) => {
                const layerVisible = item.layer === "shapes" ? layers.shapes : layers.text;
                return item.visible !== false && layerVisible;
              })
              .map((item) => (
                <VectorNode
                  key={item.id}
                  item={item}
                  listening={tool === "select" && selectableIds.has(item.id)}
                  editing={item.id === editingTextId}
                  register={register}
                  onSelect={(id, additive) => {
                    if (!id) {
                      setSelectedIds([]);
                      return;
                    }
                    const next = toggleSelection(selectedIds, id, additive);
                    setSelectedIds(expandSelectionWithGroups(items, next));
                  }}
                  onMove={(id, dx, dy) => {
                    const moving = selectedIds.includes(id) ? selectedIds : [id];
                    onItemsChange(
                      items.map((entry) =>
                        moving.includes(entry.id)
                          ? { ...entry, x: entry.x + dx, y: entry.y + dy }
                          : entry
                      ),
                      "Перемещение объекта"
                    );
                  }}
                  onTransform={(id, patch) =>
                    onItemsChange(
                      items.map((entry) =>
                        entry.id === id ? { ...entry, ...patch } : entry
                      ),
                      "Изменение объекта"
                    )
                  }
                  onEdit={onTextEdit}
                  opacityScale={item.layerId ? layerOpacity?.get(item.layerId) ?? 1 : 1}
                  onContextMenu={(target, event) => {
                    const scene = pointerScene();
                    if (!scene) return;
                    event.cancelBubble = true;
                    onContextMenu?.({
                      x: scene.x,
                      y: scene.y,
                      screenX: event.evt.clientX,
                      screenY: event.evt.clientY,
                      itemId: target.id,
                    });
                  }}
                />
              ))}

            {selection && selection.w > 1 && selection.h > 1 && (
              <Rect
                x={selection.x}
                y={selection.y}
                width={selection.w}
                height={selection.h}
                stroke="#7c9cff"
                strokeWidth={1.5 / zoom}
                dash={[6 / zoom, 4 / zoom]}
                fill="rgba(124,156,255,0.12)"
                listening={false}
              />
            )}

            {marquee && marquee.w > 1 && marquee.h > 1 && (
              <Rect
                x={marquee.x}
                y={marquee.y}
                width={marquee.w}
                height={marquee.h}
                stroke="#39c07a"
                strokeWidth={1.5 / zoom}
                dash={[6 / zoom, 4 / zoom]}
                fill="rgba(57,192,122,0.12)"
                listening={false}
              />
            )}

            {ellipseDraft && ellipseDraft.w > 1 && ellipseDraft.h > 1 && (
              <Ellipse
                x={ellipseDraft.x + ellipseDraft.w / 2}
                y={ellipseDraft.y + ellipseDraft.h / 2}
                radiusX={ellipseDraft.w / 2}
                radiusY={ellipseDraft.h / 2}
                stroke="#39c07a"
                strokeWidth={1.5 / zoom}
                dash={[6 / zoom, 4 / zoom]}
                fill="rgba(57,192,122,0.12)"
                listening={false}
              />
            )}

            {lasso.length > 1 && (
              <Line
                points={lasso.flatMap((point) => [point.x, point.y])}
                stroke="#39c07a"
                strokeWidth={1.5 / zoom}
                closed
                fill="rgba(57,192,122,0.12)"
                listening={false}
              />
            )}

            {draft && (
              <Rect
                x={draft.x}
                y={draft.y}
                width={draft.w}
                height={draft.h}
                stroke="#7c9cff"
                strokeWidth={1.5 / zoom}
                dash={[6 / zoom, 4 / zoom]}
                fill="rgba(124,156,255,0.12)"
                listening={false}
              />
            )}

            {strokeFlat.length >= 2 && (
              <Line
                points={strokeFlat}
                stroke={tool === "eraser" ? "#ff8a8a" : brush.color}
                strokeWidth={tool === "stamp" ? brush.stampSize : brush.size}
                opacity={brush.opacity * 0.55}
                lineCap="round"
                lineJoin="round"
                listening={false}
              />
            )}

            {maskFlat.length >= 2 && (
              <Line
                points={maskFlat}
                stroke="rgba(255,80,80,0.45)"
                strokeWidth={brush.size}
                lineCap="round"
                lineJoin="round"
                listening={false}
              />
            )}

            {stampSource && (
              <Circle
                x={stampSource[0]}
                y={stampSource[1]}
                radius={brush.stampSize / 2}
                stroke="#7c9cff"
                strokeWidth={1.5 / zoom}
                dash={[6 / zoom, 4 / zoom]}
                listening={false}
              />
            )}

            {splitLine &&
              Math.hypot(splitLine.x2 - splitLine.x1, splitLine.y2 - splitLine.y1) > 2 && (
                <Line
                  points={[splitLine.x1, splitLine.y1, splitLine.x2, splitLine.y2]}
                  stroke="#ffb84d"
                  strokeWidth={2 / zoom}
                  dash={[10 / zoom, 6 / zoom]}
                  listening={false}
                />
              )}

            {splitPreview && (
              <Line
                points={
                  splitPreview.orientation === "horizontal"
                    ? [0, splitPreview.position, doc.width, splitPreview.position]
                    : [splitPreview.position, 0, splitPreview.position, doc.height]
                }
                stroke="#ffb84d"
                strokeWidth={2 / zoom}
                dash={[10 / zoom, 6 / zoom]}
                listening={false}
              />
            )}

            {cropRect && cropRect.w > 1 && cropRect.h > 1 && (
              <Group listening={false}>
                <Rect x={0} y={0} width={doc.width} height={Math.max(0, cropRect.y)} fill="rgba(0,0,0,0.45)" />
                <Rect
                  x={0}
                  y={cropRect.y + cropRect.h}
                  width={doc.width}
                  height={Math.max(0, doc.height - cropRect.y - cropRect.h)}
                  fill="rgba(0,0,0,0.45)"
                />
                <Rect x={0} y={cropRect.y} width={Math.max(0, cropRect.x)} height={cropRect.h} fill="rgba(0,0,0,0.45)" />
                <Rect
                  x={cropRect.x + cropRect.w}
                  y={cropRect.y}
                  width={Math.max(0, doc.width - cropRect.x - cropRect.w)}
                  height={cropRect.h}
                  fill="rgba(0,0,0,0.45)"
                />
                <Rect
                  x={cropRect.x}
                  y={cropRect.y}
                  width={cropRect.w}
                  height={cropRect.h}
                  stroke="#ffffff"
                  strokeWidth={1.5 / zoom}
                  listening={false}
                />
                <Line
                  points={[
                    cropRect.x + cropRect.w / 3,
                    cropRect.y,
                    cropRect.x + cropRect.w / 3,
                    cropRect.y + cropRect.h,
                  ]}
                  stroke="rgba(255,255,255,0.45)"
                  strokeWidth={1 / zoom}
                  listening={false}
                />
                <Line
                  points={[
                    cropRect.x + (cropRect.w * 2) / 3,
                    cropRect.y,
                    cropRect.x + (cropRect.w * 2) / 3,
                    cropRect.y + cropRect.h,
                  ]}
                  stroke="rgba(255,255,255,0.45)"
                  strokeWidth={1 / zoom}
                  listening={false}
                />
                <Line
                  points={[
                    cropRect.x,
                    cropRect.y + cropRect.h / 3,
                    cropRect.x + cropRect.w,
                    cropRect.y + cropRect.h / 3,
                  ]}
                  stroke="rgba(255,255,255,0.45)"
                  strokeWidth={1 / zoom}
                  listening={false}
                />
                <Line
                  points={[
                    cropRect.x,
                    cropRect.y + (cropRect.h * 2) / 3,
                    cropRect.x + cropRect.w,
                    cropRect.y + (cropRect.h * 2) / 3,
                  ]}
                  stroke="rgba(255,255,255,0.45)"
                  strokeWidth={1 / zoom}
                  listening={false}
                />
                {CROP_HANDLES.map((handle) => {
                  const size = 9 / zoom;
                  const x =
                    handle.includes("w")
                      ? cropRect.x
                      : handle.includes("e")
                      ? cropRect.x + cropRect.w
                      : cropRect.x + cropRect.w / 2;
                  const y =
                    handle.includes("n")
                      ? cropRect.y
                      : handle.includes("s")
                      ? cropRect.y + cropRect.h
                      : cropRect.y + cropRect.h / 2;
                  return (
                    <Rect
                      key={handle}
                      x={x - size / 2}
                      y={y - size / 2}
                      width={size}
                      height={size}
                      fill="#ffffff"
                      stroke="#7c9cff"
                      strokeWidth={1 / zoom}
                      listening={false}
                    />
                  );
                })}
                {tool === "ocr" &&
                  ocrLines?.map((line, index) => (
                    <Rect
                      key={`ocr-line-${index}`}
                      x={cropRect.x + line.x * cropRect.w}
                      y={cropRect.y + line.y * cropRect.h}
                      width={Math.max(1, line.w * cropRect.w)}
                      height={Math.max(1, line.h * cropRect.h)}
                      stroke="#22d3ee"
                      strokeWidth={1.5 / zoom}
                      fill="rgba(34,211,238,0.12)"
                      listening={false}
                    />
                  ))}
              </Group>
            )}

            {compare && (
              <Group
                clipX={0}
                clipY={0}
                clipWidth={Math.max(0, (size.width * compareRatio - pan.x) / zoom)}
                clipHeight={doc.height}
                listening={false}
              >
                {Array.from(tilesRef.current.entries())
                  .filter(([key]) => key.startsWith("original:"))
                  .map(([key, canvas]) => {
                    const [, xs, ys] = key.split(":");
                    return (
                      <KonvaImage
                        key={`compare-${key}`}
                        image={canvas}
                        x={Number(xs)}
                        y={Number(ys)}
                        listening={false}
                      />
                    );
                  })}
              </Group>
            )}

            <Transformer
              ref={transformerRef}
              rotateEnabled
              keepRatio={false}
              anchorSize={9}
              anchorStroke="#7c9cff"
              anchorFill="#0e1014"
              borderStroke="#7c9cff"
              borderDash={[4, 4]}
              enabledAnchors={[
                "top-left",
                "top-center",
                "top-right",
                "middle-left",
                "middle-right",
                "bottom-left",
                "bottom-center",
                "bottom-right",
              ]}
            />
            {showOcr && selectedRegionId && onRegionMoved && (
              <Transformer
                ref={ocrTransformerRef}
                rotateEnabled={false}
                keepRatio={false}
                anchorSize={8}
                anchorStroke="#ffd24d"
                anchorFill="#0e1014"
                borderStroke="#ffd24d"
                borderDash={[3, 3]}
                ignoreStroke
                enabledAnchors={[
                  "top-left",
                  "top-center",
                  "top-right",
                  "middle-left",
                  "middle-right",
                  "bottom-left",
                  "bottom-center",
                  "bottom-right",
                ]}
              />
            )}
          </Group>
        </Layer>
      </Stage>

      {compare && (
        <div className="pointer-events-none absolute inset-0 z-20">
          <span className="absolute bottom-2 left-2 rounded bg-black/65 px-2 py-0.5 text-[10px] font-medium text-white">
            До
          </span>
          <span className="absolute bottom-2 right-2 rounded bg-black/65 px-2 py-0.5 text-[10px] font-medium text-white">
            После
          </span>
          <div
            className="pointer-events-auto absolute bottom-0 top-0 w-3 cursor-ew-resize"
            style={{ left: size.width * compareRatio - 6 }}
            onPointerDown={(event) => {
              event.preventDefault();
              setCompareDragging(true);
            }}
            title="Перетащите, чтобы сравнить оригинал и результат"
          >
            <div className="absolute bottom-0 left-1/2 top-0 w-px -translate-x-1/2 bg-accent shadow-[0_0_8px_rgba(124,156,255,0.9)]" />
            <div className="absolute left-1/2 top-1/2 flex h-8 w-8 -translate-x-1/2 -translate-y-1/2 items-center justify-center rounded-full border border-accent bg-panel/95 text-[10px] text-body shadow-xl">
              ⇔
            </div>
          </div>
        </div>
      )}

      {onToggleCompare && (
        <button
          className={`absolute right-2 top-2 z-30 rounded-md border px-2 py-1 text-[10px] shadow ${
            compare
              ? "border-accent bg-accent/20 text-body"
              : "border-line bg-panel/90 text-muted hover:text-body"
          }`}
          onClick={onToggleCompare}
          title="Сравнить оригинал и результат (\\)"
        >
          До / После
        </button>
      )}

      {editingItem && onTextDraft && onTextCommit && onTextCancel && onToggleTextFormat && (
        <TextOverlay
          item={editingItem}
          pan={pan}
          zoom={zoom}
          onChange={(text) => onTextDraft(editingItem.id, text)}
          onCommit={onTextCommit}
          onCancel={onTextCancel}
          onToggleFormat={onToggleTextFormat}
        />
      )}

      {tileError && (
        <div className="pointer-events-none absolute bottom-2 left-2 max-w-md rounded border border-rose-500/40 bg-panel/90 px-2 py-1 text-[10px] text-rose-300">
          Ошибка загрузки тайлов: {tileError}
        </div>
      )}
    </div>
  );
});

export default CanvasStage;
