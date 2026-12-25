import { useEffect, useRef, useState } from "react";
import type Konva from "konva";
import type { KonvaEventObject } from "konva/lib/Node";
import { Group, Image as KonvaImage, Layer, Rect, Stage, Text as KonvaText } from "react-konva";
import { selectInRect } from "../lib/selection";
import { sortedTiles, useTiles } from "../lib/tiles";
import type { DocInfo, Item, OcrRegion, TextItem, Viewport } from "../types";
import VectorNode from "./VectorNode";

interface Props {
  doc: DocInfo;
  rev: number;
  viewport: Viewport;
  onViewportChange: (next: Viewport) => void;
  layers: string[];
  items?: Item[];
  selectedIds?: string[];
  onSelectItem?: (id: string, additive: boolean) => void;
  onSelectItems?: (ids: string[], additive: boolean) => void;
  onMoveItems?: (ids: string[], dx: number, dy: number) => void;
  onTransformItem?: (
    id: string,
    patch: { x: number; y: number; w: number; h: number; rotation: number }
  ) => void;
  onEditText?: (item: TextItem) => void;
  regions?: OcrRegion[];
  selectedRegionId?: string | null;
  onSelectRegion?: (region: OcrRegion | null) => void;
  emptyHint?: string;
  testId?: string;
  fontScale?: number;
  layerOpacity?: Map<string, number>;
}

const clamp = (value: number, min: number, max: number) =>
  Math.min(max, Math.max(min, value));

export default function ViewportPane({
  doc,
  rev,
  viewport,
  onViewportChange,
  layers,
  items = [],
  selectedIds = [],
  onSelectItem,
  onSelectItems,
  onMoveItems,
  onTransformItem,
  onEditText,
  regions = [],
  selectedRegionId = null,
  onSelectRegion,
  emptyHint,
  testId,
  fontScale = 1,
  layerOpacity,
}: Props) {
  const containerRef = useRef<HTMLDivElement>(null);
  const stageRef = useRef<Konva.Stage>(null);
  const nodesRef = useRef<Map<string, Konva.Group>>(new Map());
  const [size, setSize] = useState({ width: 600, height: 600 });
  const [spaceDown, setSpaceDown] = useState(false);
  const [marquee, setMarquee] = useState<{ x: number; y: number; w: number; h: number } | null>(
    null
  );
  const panningRef = useRef<{ x: number; y: number } | null>(null);
  const marqueeStartRef = useRef<{ x: number; y: number } | null>(null);
  const marqueeAdditiveRef = useRef(false);

  const pan = { x: viewport.x, y: viewport.y };
  const zoom = viewport.zoom;
  const { tiles, tick } = useTiles({ doc, rev, pan, zoom, size, layers });

  useEffect(() => {
    const container = containerRef.current;
    if (!container) return;
    const observer = new ResizeObserver(() => {
      setSize({
        width: Math.max(160, container.clientWidth),
        height: Math.max(160, container.clientHeight),
      });
    });
    observer.observe(container);
    setSize({
      width: Math.max(160, container.clientWidth),
      height: Math.max(160, container.clientHeight),
    });
    return () => observer.disconnect();
  }, []);

  useEffect(() => {
    const down = (event: KeyboardEvent) => {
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
        setSpaceDown(true);
        event.preventDefault();
      }
    };
    const up = (event: KeyboardEvent) => {
      if (event.code === "Space") setSpaceDown(false);
    };
    window.addEventListener("keydown", down);
    window.addEventListener("keyup", up);
    return () => {
      window.removeEventListener("keydown", down);
      window.removeEventListener("keyup", up);
    };
  }, []);

  const register = (id: string, node: Konva.Group | null) => {
    if (node) nodesRef.current.set(id, node);
    else nodesRef.current.delete(id);
  };

  const zoomAt = (nextZoom: number, anchor: { x: number; y: number }) => {
    const clamped = clamp(nextZoom, 0.03, 8);
    const world = {
      x: (anchor.x - pan.x) / zoom,
      y: (anchor.y - pan.y) / zoom,
    };
    onViewportChange({
      x: anchor.x - world.x * clamped,
      y: anchor.y - world.y * clamped,
      zoom: clamped,
    });
  };

  const handleWheel = (event: KonvaEventObject<WheelEvent>) => {
    event.evt.preventDefault();
    const stage = stageRef.current;
    const pointer = stage?.getPointerPosition();
    if (!stage || !pointer) return;
    if (event.evt.ctrlKey || event.evt.metaKey) {
      const factor = event.evt.deltaY < 0 ? 1.12 : 1 / 1.12;
      zoomAt(zoom * factor, pointer);
    } else {
      onViewportChange({ ...viewport, y: pan.y - event.evt.deltaY });
    }
  };

  const handleMouseDown = (event: KonvaEventObject<MouseEvent>) => {
    const stage = stageRef.current;
    const pointer = stage?.getPointerPosition();
    if (!stage || !pointer) return;
    if (event.evt.button === 1 || (spaceDown && event.evt.button === 0)) {
      panningRef.current = { x: pointer.x, y: pointer.y };
      return;
    }
    if (event.evt.button === 0 && event.target === stage) {
      if (onSelectItems) {
        const scene = { x: (pointer.x - pan.x) / zoom, y: (pointer.y - pan.y) / zoom };
        marqueeStartRef.current = scene;
        marqueeAdditiveRef.current =
          event.evt.shiftKey || event.evt.ctrlKey || event.evt.metaKey;
        setMarquee({ x: scene.x, y: scene.y, w: 0, h: 0 });
        return;
      }
      onSelectRegion?.(null);
      onSelectItem?.("", false);
    }
  };

  const handleMouseMove = () => {
    const pointer = stageRef.current?.getPointerPosition();
    if (!pointer) return;
    if (marqueeStartRef.current) {
      const start = marqueeStartRef.current;
      const scene = { x: (pointer.x - pan.x) / zoom, y: (pointer.y - pan.y) / zoom };
      setMarquee({
        x: Math.min(start.x, scene.x),
        y: Math.min(start.y, scene.y),
        w: Math.abs(scene.x - start.x),
        h: Math.abs(scene.y - start.y),
      });
      return;
    }
    if (!panningRef.current) return;
    const dx = pointer.x - panningRef.current.x;
    const dy = pointer.y - panningRef.current.y;
    panningRef.current = { x: pointer.x, y: pointer.y };
    onViewportChange({ ...viewport, x: pan.x + dx, y: pan.y + dy });
  };

  const handleMouseUp = () => {
    panningRef.current = null;
    const start = marqueeStartRef.current;
    marqueeStartRef.current = null;
    if (start && marquee) {
      setMarquee(null);
      if (marquee.w >= 4 && marquee.h >= 4) {
        const base = marqueeAdditiveRef.current ? selectedIds : [];
        onSelectItems?.(selectInRect(items, marquee, base), marqueeAdditiveRef.current);
      } else {
        onSelectRegion?.(null);
        onSelectItem?.("", false);
      }
    }
  };

  const selected = items.filter((item) => selectedIds.includes(item.id));

  return (
    <div
      ref={containerRef}
      data-testid={testId}
      data-tick={tick}
      className="relative h-full w-full overflow-hidden bg-canvas"
      style={{
        cursor: spaceDown ? "grab" : onSelectItem ? "default" : "crosshair",
        backgroundImage:
          "radial-gradient(circle at 1px 1px, var(--canvas-dot) 1px, transparent 0)",
        backgroundSize: "22px 22px",
      }}
    >
      <Stage
        ref={stageRef}
        width={size.width}
        height={size.height}
        onWheel={handleWheel}
        onMouseDown={handleMouseDown}
        onMouseMove={handleMouseMove}
        onMouseUp={handleMouseUp}
        onContextMenu={(event) => event.evt.preventDefault()}
      >
        <Layer>
          <Group x={pan.x} y={pan.y} scaleX={zoom} scaleY={zoom}>
            {sortedTiles(tiles).map(([key, canvas]) => {
              const [, xs, ys] = key.split(":");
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
              .filter((item) => item.visible !== false)
              .map((item) => (
                <VectorNode
                  key={item.id}
                  item={item}
                  listening={!!onSelectItem && item.locked !== true}
                  register={register}
                  onSelect={(id, additive) => onSelectItem?.(id, additive)}
                  onMove={(id, dx, dy) => onMoveItems?.([id], dx, dy)}
                  onTransform={(id, patch) => onTransformItem?.(id, patch)}
                  onEdit={(value) => onEditText?.(value)}
                  fontScale={fontScale}
                  opacityScale={item.layerId ? layerOpacity?.get(item.layerId) ?? 1 : 1}
                />
              ))}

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

            {selected.map((item) => (
              <Rect
                key={`sel-${item.id}`}
                x={item.x}
                y={item.y}
                width={item.w}
                height={item.h}
                stroke="#7c9cff"
                strokeWidth={1.5 / zoom}
                dash={[5 / zoom, 4 / zoom]}
                listening={false}
              />
            ))}

            {regions.map((region) => (
              <Group key={region.id} listening={!!onSelectRegion}>
                <Rect
                  x={region.x}
                  y={region.y}
                  width={region.w}
                  height={region.h}
                  stroke={selectedRegionId === region.id ? "#ffb020" : "#39c07a"}
                  strokeWidth={(selectedRegionId === region.id ? 3 : 1.6) / zoom}
                  dash={[7 / zoom, 4 / zoom]}
                  fill={
                    selectedRegionId === region.id
                      ? "rgba(255,176,32,0.18)"
                      : "rgba(57,192,122,0.10)"
                  }
                  onMouseDown={(event) => {
                    onSelectRegion?.(region);
                    event.cancelBubble = true;
                  }}
                />
                {zoom > 0.35 && (
                  <KonvaText
                    x={region.x + 4 / zoom}
                    y={region.y + 3 / zoom}
                    text={`${region.text.slice(0, 40)} · ${Math.round(region.confidence)}%`}
                    fontSize={12 / zoom}
                    fill={selectedRegionId === region.id ? "#ffb020" : "#39c07a"}
                    listening={false}
                  />
                )}
              </Group>
            ))}
          </Group>
        </Layer>
      </Stage>

      {tiles.size === 0 && emptyHint && (
        <div className="pointer-events-none absolute inset-0 flex items-center justify-center text-xs text-muted">
          {emptyHint}
        </div>
      )}
    </div>
  );
}
