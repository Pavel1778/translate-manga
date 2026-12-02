import {
  forwardRef,
  useCallback,
  useEffect,
  useImperativeHandle,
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
import { applyBrush, applyStamp, getPixel, getTile } from "../lib/api";
import type {
  BrushSettings,
  DocInfo,
  Item,
  LayersState,
  Selection,
  ShapeItem,
  ShapeStyle,
  TextItem,
  TextStyle,
  Tool,
} from "../types";

const TILE = 640;

export interface CanvasHandle {
  zoomIn: () => void;
  zoomOut: () => void;
  fitWidth: () => void;
  actualSize: () => void;
  goToPage: (y: number) => void;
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
  onItemsChange: (next: Item[], label: string) => void;
  onRasterChange: (label: string) => void;
  onTextEdit: (item: TextItem) => void;
  onToolChange: (tool: Tool) => void;
  onColorPicked: (color: string) => void;
  onZoomChange: (zoom: number) => void;
  onCursorChange: (x: number, y: number) => void;
  onSelectionChange: (selection: Selection | null) => void;
  onMessage: (text: string) => void;
  selectedId: string | null;
  setSelectedId: (id: string | null) => void;
}

const clamp = (value: number, min: number, max: number) =>
  Math.min(max, Math.max(min, value));

const toHex = (r: number, g: number, b: number) =>
  `#${[r, g, b]
    .map((channel) => channel.toString(16).padStart(2, "0"))
    .join("")}`;

const rgba = (value: string, alphaOverride?: number) => {
  const hex = value.replace("#", "");
  if (hex.length === 8) {
    const a = parseInt(hex.slice(0, 2), 16);
    const r = parseInt(hex.slice(2, 4), 16);
    const g = parseInt(hex.slice(4, 6), 16);
    const b = parseInt(hex.slice(6, 8), 16);
    return `rgba(${r},${g},${b},${a / 255})`;
  }
  if (hex.length < 6) return `rgba(255,255,255,${(alphaOverride ?? 255) / 255})`;
  const r = parseInt(hex.slice(0, 2), 16);
  const g = parseInt(hex.slice(2, 4), 16);
  const b = parseInt(hex.slice(4, 6), 16);
  return `rgba(${r},${g},${b},${(alphaOverride ?? 255) / 255})`;
};

interface NodeProps {
  item: Item;
  listening: boolean;
  register: (id: string, node: Konva.Group | null) => void;
  onSelect: (id: string) => void;
  onCommit: (item: Item, label: string) => void;
  onEdit: (item: TextItem) => void;
}

function VectorNode({ item, listening, register, onSelect, onCommit, onEdit }: NodeProps) {
  const groupRef = useRef<Konva.Group>(null);

  useEffect(() => {
    register(item.id, groupRef.current);
    return () => register(item.id, null);
  }, [item.id, register]);

  const handleDragEnd = (event: KonvaEventObject<DragEvent>) => {
    const node = event.target;
    onCommit(
      { ...item, x: node.x() - item.w / 2, y: node.y() - item.h / 2 },
      "Перемещение объекта"
    );
  };

  const handleTransformEnd = (event: KonvaEventObject<Event>) => {
    const node = event.target;
    const scaleX = node.scaleX();
    const scaleY = node.scaleY();
    node.scaleX(1);
    node.scaleY(1);
    const width = Math.max(14, item.w * scaleX);
    const height = Math.max(14, item.h * scaleY);
    onCommit(
      {
        ...item,
        x: node.x() - width / 2,
        y: node.y() - height / 2,
        w: width,
        h: height,
        rotation: node.rotation(),
      },
      "Изменение объекта"
    );
  };

  return (
    <Group
      ref={groupRef}
      x={item.x + item.w / 2}
      y={item.y + item.h / 2}
      offsetX={item.w / 2}
      offsetY={item.h / 2}
      rotation={item.rotation}
      draggable={listening}
      listening={listening}
      onMouseDown={() => onSelect(item.id)}
      onTap={() => onSelect(item.id)}
      onDragEnd={handleDragEnd}
      onTransformEnd={handleTransformEnd}
      onDblClick={() => item.kind === "text" && onEdit(item as TextItem)}
      onDblTap={() => item.kind === "text" && onEdit(item as TextItem)}
    >
      {item.kind === "text" ? (
        <>
          {item.bgAlpha > 0 && (
            <Rect
              x={0}
              y={0}
              width={item.w}
              height={item.h}
              fill={rgba(item.bgColor, item.bgAlpha)}
              cornerRadius={10}
              listening={false}
            />
          )}
          <KonvaText
            x={0}
            y={0}
            width={item.w}
            height={item.h}
            text={item.text}
            fontFamily={item.fontFamily}
            fontSize={item.fontSize}
            fontStyle={`${item.bold ? "bold " : ""}${item.italic ? "italic" : ""}`.trim()}
            fill={item.color}
            stroke={item.strokeWidth > 0 ? item.strokeColor : undefined}
            strokeWidth={item.strokeWidth}
            fillAfterStrokeEnabled
            shadowEnabled={item.shadow}
            shadowColor="#000000"
            shadowBlur={4}
            shadowOffsetX={3}
            shadowOffsetY={3}
            align={item.align}
            verticalAlign="middle"
            lineHeight={item.lineSpacing}
            wrap="word"
            listening={false}
          />
        </>
      ) : item.kind === "ellipse" ? (
        <Ellipse
          x={item.w / 2}
          y={item.h / 2}
          radiusX={item.w / 2}
          radiusY={item.h / 2}
          fill={rgba(item.fill)}
          stroke={item.stroke}
          strokeWidth={item.strokeWidth}
          opacity={item.opacity}
          listening={false}
        />
      ) : item.kind === "line" ? (
        <Line
          points={[0, 0, item.w, item.h]}
          stroke={item.stroke}
          strokeWidth={item.strokeWidth}
          opacity={item.opacity}
          lineCap="round"
          listening={false}
        />
      ) : (
        <Rect
          x={0}
          y={0}
          width={item.w}
          height={item.h}
          fill={item.fill}
          stroke={item.stroke}
          strokeWidth={item.strokeWidth}
          cornerRadius={item.kind === "round" ? item.radius : 0}
          opacity={item.opacity}
          listening={false}
        />
      )}
    </Group>
  );
}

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
    onItemsChange,
    onRasterChange,
    onTextEdit,
    onToolChange,
    onColorPicked,
    onZoomChange,
    onCursorChange,
    onSelectionChange,
    onMessage,
    selectedId,
    setSelectedId,
  },
  ref
) {
  const containerRef = useRef<HTMLDivElement>(null);
  const stageRef = useRef<Konva.Stage>(null);
  const transformerRef = useRef<Konva.Transformer>(null);
  const nodesRef = useRef<Map<string, Konva.Group>>(new Map());
  const tilesRef = useRef<Map<string, HTMLCanvasElement>>(new Map());
  const loadingRef = useRef<Set<string>>(new Set());
  const [tileTick, setTileTick] = useState(0);
  const [size, setSize] = useState({ width: 900, height: 700 });
  const [pan, setPan] = useState({ x: 40, y: 24 });
  const [zoom, setZoom] = useState(1);
  const [strokePoints, setStrokePoints] = useState<number[][]>([]);
  const [maskDraft, setMaskDraft] = useState<number[][]>([]);
  const [draft, setDraft] = useState<Selection | null>(null);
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
    const node = selectedId ? nodesRef.current.get(selectedId) : null;
    const transformer = transformerRef.current;
    if (transformer) {
      transformer.nodes(node ? [node] : []);
      transformer.getLayer()?.batchDraw();
    }
  }, [selectedId, items, zoom, tileTick]);

  useEffect(() => {
    if (tool !== "select") setSelectedId(null);
  }, [tool]);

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
      }
    } catch (error) {
      console.error(error);
    }
  };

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
      if (event.target === stage) setSelectedId(null);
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

    if (tool === "brush" || tool === "stamp") {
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
      const item: TextItem = {
        id: crypto.randomUUID(),
        kind: "text",
        x: scene.x,
        y: scene.y,
        w: 300,
        h: 150,
        rotation: 0,
        text: "Текст",
        ...textStyle,
        layer: "text",
      };
      onItemsChange([...items, item], "Добавлен текст");
      onToolChange("select");
      onTextEdit(item);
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
      onToolChange("select");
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
      className="relative h-full w-full overflow-hidden bg-[#0b0d11]"
      style={{
        cursor:
          tool === "select"
            ? "default"
            : tool === "text"
            ? "text"
            : "crosshair",
        backgroundImage:
          "radial-gradient(circle at 1px 1px, rgba(255,255,255,0.055) 1px, transparent 0)",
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

            {items
              .filter((item) =>
                item.layer === "shapes" ? layers.shapes : layers.text
              )
              .map((item) => (
                <VectorNode
                  key={item.id}
                  item={item}
                  listening={tool === "select"}
                  register={register}
                  onSelect={setSelectedId}
                  onCommit={(next, label) =>
                    onItemsChange(
                      items.map((entry) => (entry.id === next.id ? next : entry)),
                      label
                    )
                  }
                  onEdit={onTextEdit}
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
