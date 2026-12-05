import {
  forwardRef,
  useCallback,
  useEffect,
  useImperativeHandle,
  useRef,
  useState,
  type Dispatch,
  type ReactElement,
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
import {
  applyBrush,
  applyStamp,
  eraseToOriginal,
  floodFill,
  getPixel,
  getTile,
} from "../lib/api";
import { toHex } from "../lib/color";
import { selectInRect, toggleSelection } from "../lib/selection";
import { expandSelectionWithGroups } from "../lib/grouping";
import {
  SHAPES_LAYER_ID,
  TEXT_LAYER_ID,
  itemEditable,
  resolveLayerId,
  visibleItems,
} from "../lib/layers";
import { snapPoint, snapRect, type Guide, type GridSettings } from "../lib/positioning";
import type {
  BrushSettings,
  DocInfo,
  Item,
  Layer as LayerModel,
  LayersState,
  PageInfo,
  Selection,
  ShapeItem,
  ShapeStyle,
  TextItem,
  TextStyle,
  Tool,
} from "../types";
import VectorNode from "./VectorNode";

const TILE = 640;

export interface CanvasHandle {
  zoomIn: () => void;
  zoomOut: () => void;
  fitWidth: () => void;
  actualSize: () => void;
  goToPage: (y: number) => void;
  centerOnItem: (item: Item) => void;
}

interface Props {
  doc: DocInfo;
  rev: number;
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
  layersList: LayerModel[];
  activeLayerId: string;
  grid: GridSettings;
  guides: Guide[];
  onMoveGuide: (id: string, position: number) => void;
  onRemoveGuide: (id: string) => void;
  pages: PageInfo[];
  pageMaskColor: string;
  cropRect: Selection | null;
  onCropRectChange: (rect: Selection | null) => void;
  fillTolerance: number;
  onItemsChange: (next: Item[], label: string) => void;
  onRasterChange: (label: string) => void;
  onTextEdit: (item: TextItem) => void;
  onToolChange: (tool: Tool) => void;
  onColorPicked: (color: string) => void;
  onZoomChange: (zoom: number) => void;
  onCursorChange: (x: number, y: number) => void;
  onSelectionChange: (selection: Selection | null) => void;
  onMessage: (text: string) => void;
  selectedIds: string[];
  setSelectedIds: (ids: string[]) => void;
}

const clamp = (value: number, min: number, max: number) =>
  Math.min(max, Math.max(min, value));

const CanvasStage = forwardRef<CanvasHandle, Props>(function CanvasStage(
  {
    doc,
    rev,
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
    layersList,
    activeLayerId,
    grid,
    guides,
    onMoveGuide,
    onRemoveGuide,
    pages,
    pageMaskColor,
    cropRect,
    onCropRectChange,
    fillTolerance,
    onItemsChange,
    onRasterChange,
    onTextEdit,
    onColorPicked,
    onZoomChange,
    onCursorChange,
    onSelectionChange,
    onMessage,
    selectedIds,
    setSelectedIds,
  },
  ref
) {
  const containerRef = useRef<HTMLDivElement>(null);
  const stageRef = useRef<Konva.Stage>(null);
  const transformerRef = useRef<Konva.Transformer>(null);
  const cropNodeRef = useRef<Konva.Rect>(null);
  const cropTransformerRef = useRef<Konva.Transformer>(null);
  const nodesRef = useRef<Map<string, Konva.Group>>(new Map());
  const tilesRef = useRef<Map<string, HTMLCanvasElement>>(new Map());
  const loadingRef = useRef<Set<string>>(new Set());
  const [tileTick, setTileTick] = useState(0);
  const [size, setSize] = useState({ width: 900, height: 700 });
  const [pan, setPan] = useState({ x: 40, y: 24 });
  const [zoom, setZoom] = useState(1);
  const [strokePoints, setStrokePoints] = useState<number[][]>([]);
  const [maskDraft, setMaskDraft] = useState<number[][]>([]);
  const [polygonPoints, setPolygonPoints] = useState<number[][]>([]);
  const cropStartRef = useRef<{ x: number; y: number } | null>(null);
  const altRef = useRef(false);
  const [draft, setDraft] = useState<Selection | null>(null);
  const [marquee, setMarquee] = useState<Selection | null>(null);
  const marqueeStartRef = useRef<{ x: number; y: number } | null>(null);
  const marqueeAdditiveRef = useRef(false);
  const [stampSource, setStampSource] = useState<[number, number] | null>(null);
  const [tileCount, setTileCount] = useState(0);
  const [tileError, setTileError] = useState<string | null>(null);
  const revRef = useRef(rev);
  const docKeyRef = useRef(`${doc.width}x${doc.height}`);
  revRef.current = rev;
  docKeyRef.current = `${doc.width}x${doc.height}`;

  const strokeRef = useRef<number[][]>([]);
  const maskStrokeRef = useRef<number[][]>([]);
  const selectionStartRef = useRef<{ x: number; y: number } | null>(null);
  const shapeStartRef = useRef<{ x: number; y: number } | null>(null);
  const panningRef = useRef<{ x: number; y: number } | null>(null);
  const spaceRef = useRef(false);
  const strokeSourceRef = useRef<[number, number] | null>(null);
  const drawingRef = useRef(false);

  const register = useCallback((id: string, node: Konva.Group | null) => {
    if (node) nodesRef.current.set(id, node);
    else nodesRef.current.delete(id);
  }, []);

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
      altRef.current = event.altKey;
      if (event.code === "Space") {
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
      }
    };
    const handleKeyUp = (event: KeyboardEvent) => {
      if (event.code === "Space") spaceRef.current = false;
      altRef.current = event.altKey;
    };
    window.addEventListener("keydown", handleKeyDown);
    window.addEventListener("keyup", handleKeyUp);
    return () => {
      window.removeEventListener("keydown", handleKeyDown);
      window.removeEventListener("keyup", handleKeyUp);
    };
  }, []);

  const pointerScene = useCallback((): { x: number; y: number } | null => {
    const stage = stageRef.current;
    if (!stage) return null;
    const pointer = stage.getPointerPosition();
    if (!pointer) return null;
    return { x: (pointer.x - pan.x) / zoom, y: (pointer.y - pan.y) / zoom };
  }, [pan.x, pan.y, zoom]);

  const applyZoom = useCallback(
    (nextZoom: number, anchor: { x: number; y: number }) => {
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
    }),
    [applyZoom, doc.width, onZoomChange, size.height, size.width, zoom]
  );

  useEffect(() => {
    tilesRef.current.clear();
    loadingRef.current.clear();
    setTileTick((value) => value + 1);
  }, [doc.width, doc.height, rev]);

  useEffect(() => {
    const requestRev = rev;
    const requestDocKey = `${doc.width}x${doc.height}`;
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
    const tasks: Array<() => Promise<void>> = [];

    const requestLayers: string[] = [];
    if (layers.original) requestLayers.push("original");
    if (layers.clean) requestLayers.push("clean");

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
                docKeyRef.current !== requestDocKey
              ) {
                return;
              }
              const canvas = document.createElement("canvas");
              canvas.width = w;
              canvas.height = h;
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

    Promise.all(Array.from({ length: 6 }, () => worker())).then(() => {
      if (revRef.current === requestRev && docKeyRef.current === requestDocKey) {
        setTileCount(tilesRef.current.size);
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
  }, [selectedIds, items, zoom, tileTick]);

  useEffect(() => {
    if (tool !== "select") setSelectedIds([]);
  }, [tool, setSelectedIds]);

  useEffect(() => {
    const transformer = cropTransformerRef.current;
    const node = cropNodeRef.current;
    if (!transformer) return;
    transformer.nodes(tool === "crop" && node ? [node] : []);
    transformer.getLayer()?.batchDraw();
  }, [tool, cropRect]);

  const finishStroke = async (points: number[][]) => {
    if (points.length === 0) return;
    try {
      if (tool === "brush") {
        await applyBrush(
          points,
          brush.size,
          brush.hardness,
          brush.color,
          brush.opacity
        );
        onRasterChange("Кисть");
      } else if (tool === "stamp" && strokeSourceRef.current) {
        await applyStamp(points, strokeSourceRef.current, brush.stampSize);
        onRasterChange("Штамп");
      } else if (tool === "eraser") {
        await eraseToOriginal(points, Math.max(1, brush.size / 2));
        onRasterChange("Ластик");
      }
    } catch (error) {
      console.error(error);
    }
  };

  const activeLayerModel = layersList.find((layer) => layer.id === activeLayerId);
  const drawLayerId =
    activeLayerModel &&
    (activeLayerModel.kind === "text" ||
      activeLayerModel.kind === "shapes" ||
      activeLayerModel.kind === "custom")
      ? activeLayerId
      : null;

  const snapInput = {
    grid,
    guides,
    threshold: 8 / zoom,
    disabled: altRef.current,
  };

  const finishPolygon = useCallback(() => {
    if (polygonPoints.length < 3) {
      setPolygonPoints([]);
      return;
    }
    const xs = polygonPoints.map((point) => point[0]);
    const ys = polygonPoints.map((point) => point[1]);
    const minX = Math.min(...xs);
    const minY = Math.min(...ys);
    const maxX = Math.max(...xs);
    const maxY = Math.max(...ys);
    const item: ShapeItem = {
      id: crypto.randomUUID(),
      kind: "polygon",
      points: polygonPoints.map((point) => [point[0], point[1]]),
      x: minX,
      y: minY,
      w: Math.max(14, maxX - minX),
      h: Math.max(14, maxY - minY),
      rotation: 0,
      ...shapeStyle,
      layer: "shapes",
      layerId: drawLayerId ?? SHAPES_LAYER_ID,
    };
    onItemsChange([...items, item], "Добавлен многоугольник");
    setPolygonPoints([]);
  }, [polygonPoints, items, shapeStyle, onItemsChange]);

  useEffect(() => {
    if (tool !== "polygon") setPolygonPoints([]);
  }, [tool]);

  useEffect(() => {
    const handleKeys = (event: KeyboardEvent) => {
      const target = event.target as HTMLElement | null;
      if (
        target &&
        (target.tagName === "INPUT" ||
          target.tagName === "TEXTAREA" ||
          target.isContentEditable)
      ) {
        return;
      }
      if (event.key === "Escape") {
        setPolygonPoints([]);
        setDraft(null);
        setMarquee(null);
        setStrokePoints([]);
        setMaskDraft([]);
        strokeRef.current = [];
        maskStrokeRef.current = [];
        shapeStartRef.current = null;
        selectionStartRef.current = null;
        marqueeStartRef.current = null;
        drawingRef.current = false;
        return;
      }
      if (event.key === "Enter" && polygonPoints.length >= 3) {
        event.preventDefault();
        finishPolygon();
      }
    };
    window.addEventListener("keydown", handleKeys);
    return () => window.removeEventListener("keydown", handleKeys);
  }, [polygonPoints, finishPolygon]);

  const handleMouseDown = (event: KonvaEventObject<MouseEvent>) => {
    const stage = stageRef.current;
    if (!stage) return;
    const pointer = stage.getPointerPosition();
    if (!pointer) return;

    if (event.evt.button === 1 || (spaceRef.current && event.evt.button === 0)) {
      panningRef.current = { x: pointer.x, y: pointer.y };
      return;
    }
    if (event.evt.button !== 0) return;

    const scene = pointerScene();
    if (!scene) return;

    if (tool === "select") {
      marqueeStartRef.current = scene;
      marqueeAdditiveRef.current =
        event.evt.shiftKey || event.evt.ctrlKey || event.evt.metaKey;
      setMarquee({ x: scene.x, y: scene.y, w: 0, h: 0 });
      if (!marqueeAdditiveRef.current) setSelectedIds([]);
      return;
    }

    if (tool === "fill") {
      floodFill(
        Math.round(scene.x),
        Math.round(scene.y),
        brush.color,
        fillTolerance
      )
        .then(() => onRasterChange("Заливка"))
        .catch((error) => onMessage(String(error)));
      return;
    }

    if (tool === "polygon") {
      const point = snapPoint(scene.x, scene.y, snapInput);
      setPolygonPoints((previous) => [...previous, [point.x, point.y]]);
      return;
    }

    if (tool === "pipette") {
      getPixel(Math.round(scene.x), Math.round(scene.y), layers.clean ? "clean" : "original")
        .then(([r, g, b]) => onColorPicked(toHex(r, g, b)))
        .catch((error) => console.error(error));
      return;
    }

    if (tool === "rect") {
      selectionStartRef.current = scene;
      setSelection({ x: scene.x, y: scene.y, w: 0, h: 0 });
      return;
    }

    if (tool === "brush" || tool === "stamp" || tool === "eraser") {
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
      return;
    }

    if (tool === "inpaint") {
      drawingRef.current = true;
      maskStrokeRef.current = [[scene.x, scene.y]];
      setMaskDraft([...maskStrokeRef.current]);
      return;
    }

    if (tool === "text") {
      const point = snapPoint(scene.x, scene.y, snapInput);
      const item: TextItem = {
        id: crypto.randomUUID(),
        kind: "text",
        x: point.x,
        y: point.y,
        w: 300,
        h: 150,
        rotation: 0,
        text: "Текст",
        ...textStyle,
        layer: "text",
        layerId: drawLayerId ?? TEXT_LAYER_ID,
      };
      onItemsChange([...items, item], "Добавлен текст");
      onTextEdit(item);
      return;
    }

    if (tool === "crop") {
      cropStartRef.current = scene;
      onCropRectChange({ x: scene.x, y: scene.y, w: 0, h: 0 });
      return;
    }

    if (
      tool === "shape-rect" ||
      tool === "shape-round" ||
      tool === "shape-ellipse" ||
      tool === "line" ||
      tool === "arrow"
    ) {
      shapeStartRef.current = scene;
      setDraft({ x: scene.x, y: scene.y, w: 0, h: 0 });
    }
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
      setMarquee({
        x: Math.min(start.x, scene.x),
        y: Math.min(start.y, scene.y),
        w: Math.abs(scene.x - start.x),
        h: Math.abs(scene.y - start.y),
      });
      return;
    }

    if (selectionStartRef.current) {
      const start = selectionStartRef.current;
      setSelection({
        x: Math.min(start.x, scene.x),
        y: Math.min(start.y, scene.y),
        w: Math.abs(scene.x - start.x),
        h: Math.abs(scene.y - start.y),
      });
      return;
    }

    if (cropStartRef.current) {
      const start = cropStartRef.current;
      onCropRectChange({
        x: Math.min(start.x, scene.x),
        y: Math.min(start.y, scene.y),
        w: Math.abs(scene.x - start.x),
        h: Math.abs(scene.y - start.y),
      });
      return;
    }

    if (cropStartRef.current) {
      cropStartRef.current = null;
      if (!cropRect || cropRect.w < 8 || cropRect.h < 8) onCropRectChange(null);
      return;
    }

    if (shapeStartRef.current) {
      const start = shapeStartRef.current;
      setDraft({
        x: Math.min(start.x, scene.x),
        y: Math.min(start.y, scene.y),
        w: Math.abs(scene.x - start.x),
        h: Math.abs(scene.y - start.y),
      });
    }
  };

  const handleMouseUp = () => {
    const stage = stageRef.current;
    const pointer = stage?.getPointerPosition();
    if (panningRef.current) {
      panningRef.current = null;
      return;
    }

    if (drawingRef.current) {
      drawingRef.current = false;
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
        finishStroke(points);
      }
      return;
    }

    if (marqueeStartRef.current) {
      const start = marqueeStartRef.current;
      marqueeStartRef.current = null;
      const scene = pointer && stage ? pointerScene() : null;
      const additive = marqueeAdditiveRef.current;
      setMarquee(null);
      if (start && scene) {
        const rect = {
          x: Math.min(start.x, scene.x),
          y: Math.min(start.y, scene.y),
          w: Math.abs(scene.x - start.x),
          h: Math.abs(scene.y - start.y),
        };
        if (rect.w >= 4 && rect.h >= 4) {
          const base = additive ? selectedIds : [];
          const picked = selectInRect(items, rect, base);
          setSelectedIds(expandSelectionWithGroups(items, picked));
        }
      }
      return;
    }

    if (selectionStartRef.current) {
      const start = selectionStartRef.current;
      selectionStartRef.current = null;
      const scene = pointer && stage ? pointerScene() : null;
      if (start && scene) {
        const rect = {
          x: Math.min(start.x, scene.x),
          y: Math.min(start.y, scene.y),
          w: Math.abs(scene.x - start.x),
          h: Math.abs(scene.y - start.y),
        };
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

    if (cropStartRef.current) {
      cropStartRef.current = null;
      if (!cropRect || cropRect.w < 8 || cropRect.h < 8) onCropRectChange(null);
      return;
    }

    if (shapeStartRef.current) {
      const start = shapeStartRef.current;
      shapeStartRef.current = null;
      const scene = pointer && stage ? pointerScene() : null;
      const current = scene
        ? {
            x: Math.min(start.x, scene.x),
            y: Math.min(start.y, scene.y),
            w: Math.abs(scene.x - start.x),
            h: Math.abs(scene.y - start.y),
          }
        : draft;
      setDraft(null);
      if (!current) return;
      const snapped = snapRect(current, snapInput);
      const width = snapped.w < 14 ? 240 : snapped.w;
      const height = snapped.h < 14 ? 150 : snapped.h;
      const kind =
        tool === "shape-round"
          ? "round"
          : tool === "shape-ellipse"
          ? "ellipse"
          : tool === "line"
          ? "line"
          : tool === "arrow"
          ? "arrow"
          : "rect";
      const item: ShapeItem = {
        id: crypto.randomUUID(),
        kind,
        x: snapped.x,
        y: snapped.y,
        w: width,
        h: height,
        rotation: 0,
        ...shapeStyle,
        layer: "shapes",
        layerId: drawLayerId ?? SHAPES_LAYER_ID,
      };
      onItemsChange([...items, item], "Добавлена фигура");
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

  const worldTransform = { x: pan.x, y: pan.y, scaleX: zoom, scaleY: zoom };
  const strokeFlat = strokePoints.flat();
  const maskFlat = maskDraft.flat();

  return (
    <div
      ref={containerRef}
      className="relative h-full w-full overflow-hidden bg-canvas"
      style={{
        cursor:
          tool === "select"
            ? "default"
            : tool === "text"
            ? "text"
            : tool === "fill"
            ? "copy"
            : tool === "eraser"
            ? "cell"
            : "crosshair",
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
        onDblClick={() => {
          if (tool === "polygon") finishPolygon();
        }}
        onWheel={handleWheel}
        onContextMenu={(event) => event.evt.preventDefault()}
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
              if (layer === "clean" && !layers.clean) return null;
              if (layer === "original" && !layers.original) return null;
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
              .filter(
                (page) =>
                  page.width < doc.width &&
                  page.y + page.height >= -pan.y / zoom &&
                  page.y <= (size.height - pan.y) / zoom
              )
              .map((page) => (
                <Rect
                  key={`page-mask-${page.index}`}
                  x={page.width}
                  y={page.y}
                  width={doc.width - page.width}
                  height={page.height}
                  fill={pageMaskColor}
                  listening={false}
                />
              ))}

            {grid.enabled && grid.size >= 2 && (() => {
              const left = Math.max(0, -pan.x / zoom);
              const top = Math.max(0, -pan.y / zoom);
              const right = Math.min(doc.width, (size.width - pan.x) / zoom);
              const bottom = Math.min(doc.height, (size.height - pan.y) / zoom);
              const lines: ReactElement[] = [];
              let guard = 0;
              for (let x = Math.ceil(left / grid.size) * grid.size; x <= right && guard < 400; x += grid.size) {
                lines.push(
                  <Line
                    key={`grid-x-${x}`}
                    points={[x, top, x, bottom]}
                    stroke="rgba(124,156,255,0.22)"
                    strokeWidth={1 / zoom}
                    listening={false}
                  />
                );
                guard += 1;
              }
              for (let y = Math.ceil(top / grid.size) * grid.size; y <= bottom && guard < 400; y += grid.size) {
                lines.push(
                  <Line
                    key={`grid-y-${y}`}
                    points={[left, y, right, y]}
                    stroke="rgba(124,156,255,0.22)"
                    strokeWidth={1 / zoom}
                    listening={false}
                  />
                );
                guard += 1;
              }
              return <>{lines}</>;
            })()}

            {visibleItems(items, layersList).map((item) => (
                <VectorNode
                  key={item.id}
                  item={item}
                  listening={tool === "select" && itemEditable(item, layersList)}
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
                    const primary = items.find((entry) => entry.id === id);
                    let deltaX = dx;
                    let deltaY = dy;
                    if (primary) {
                      const snapped = snapPoint(primary.x + dx, primary.y + dy, snapInput);
                      deltaX = snapped.x - primary.x;
                      deltaY = snapped.y - primary.y;
                    }
                    onItemsChange(
                      items.map((entry) =>
                        moving.includes(entry.id)
                          ? { ...entry, x: entry.x + deltaX, y: entry.y + deltaY }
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
                />
              ))}

            {guides.map((guide) =>
              guide.orientation === "vertical" ? (
                <Line
                  key={guide.id}
                  x={guide.position}
                  points={[0, 0, 0, doc.height]}
                  stroke="#39c07a"
                  strokeWidth={1.5 / zoom}
                  draggable
                  onDragEnd={(event) => {
                    onMoveGuide(guide.id, event.target.x());
                    event.target.x(guide.position);
                  }}
                  onDblClick={() => onRemoveGuide(guide.id)}
                  onDblTap={() => onRemoveGuide(guide.id)}
                />
              ) : (
                <Line
                  key={guide.id}
                  y={guide.position}
                  points={[0, 0, doc.width, 0]}
                  stroke="#39c07a"
                  strokeWidth={1.5 / zoom}
                  draggable
                  onDragEnd={(event) => {
                    onMoveGuide(guide.id, event.target.y());
                    event.target.y(guide.position);
                  }}
                  onDblClick={() => onRemoveGuide(guide.id)}
                  onDblTap={() => onRemoveGuide(guide.id)}
                />
              )
            )}

            {cropRect && cropRect.w > 0 && (
              <>
                <Rect x={0} y={0} width={doc.width} height={Math.max(0, cropRect.y)} fill="rgba(0,0,0,0.45)" listening={false} />
                <Rect
                  x={0}
                  y={cropRect.y + cropRect.h}
                  width={doc.width}
                  height={Math.max(0, doc.height - cropRect.y - cropRect.h)}
                  fill="rgba(0,0,0,0.45)"
                  listening={false}
                />
                <Rect
                  x={0}
                  y={cropRect.y}
                  width={Math.max(0, cropRect.x)}
                  height={cropRect.h}
                  fill="rgba(0,0,0,0.45)"
                  listening={false}
                />
                <Rect
                  x={cropRect.x + cropRect.w}
                  y={cropRect.y}
                  width={Math.max(0, doc.width - cropRect.x - cropRect.w)}
                  height={cropRect.h}
                  fill="rgba(0,0,0,0.45)"
                  listening={false}
                />
                <Rect
                  ref={cropNodeRef}
                  x={cropRect.x}
                  y={cropRect.y}
                  width={cropRect.w}
                  height={cropRect.h}
                  stroke="#ffb84d"
                  strokeWidth={2 / zoom}
                  draggable
                  onDragEnd={(event) =>
                    onCropRectChange({ ...cropRect, x: event.target.x(), y: event.target.y() })
                  }
                  onTransformEnd={(event) => {
                    const node = event.target;
                    const scaleX = node.scaleX();
                    const scaleY = node.scaleY();
                    node.scaleX(1);
                    node.scaleY(1);
                    onCropRectChange({
                      x: node.x(),
                      y: node.y(),
                      w: Math.max(8, cropRect.w * scaleX),
                      h: Math.max(8, cropRect.h * scaleY),
                    });
                  }}
                />
                <Transformer
                  ref={cropTransformerRef}
                  rotateEnabled={false}
                  keepRatio={false}
                  anchorSize={9}
                  anchorStroke="#ffb84d"
                  anchorFill="#0e1014"
                  borderStroke="#ffb84d"
                />
              </>
            )}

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

            {polygonPoints.length > 0 && (
              <>
                <Line
                  points={polygonPoints.flat()}
                  stroke="#7c9cff"
                  strokeWidth={1.5 / zoom}
                  dash={[6 / zoom, 4 / zoom]}
                  listening={false}
                />
                {polygonPoints.map((point, index) => (
                  <Circle
                    key={index}
                    x={point[0]}
                    y={point[1]}
                    radius={4 / zoom}
                    fill="#7c9cff"
                    listening={false}
                  />
                ))}
              </>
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
                stroke={brush.color}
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
          </Group>
        </Layer>
      </Stage>
    </div>
  );
});

export default CanvasStage;
