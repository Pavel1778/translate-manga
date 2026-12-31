import { useEffect, useRef } from "react";
import type Konva from "konva";
import type { KonvaEventObject } from "konva/lib/Node";
import { Ellipse, Group, Line, Rect, Text as KonvaText } from "react-konva";
import { rgba } from "../lib/color";
import { effectiveFontSize, textPadding, textVerticalAlign } from "../lib/textMetrics";
import { layoutVerticalText } from "../lib/verticalText";
import {
  gradientColorAt,
  gradientColorStops,
  gradientPoints,
  sanitizeGradient,
} from "../lib/gradient";
import type { Item, TextItem } from "../types";

export interface VectorNodeProps {
  item: Item;
  listening: boolean;
  register: (id: string, node: Konva.Group | null) => void;
  onSelect: (id: string, additive: boolean) => void;
  onMove: (id: string, dx: number, dy: number) => void;
  onTransform: (
    id: string,
    patch: { x: number; y: number; w: number; h: number; rotation: number }
  ) => void;
  onEdit: (item: TextItem) => void;
  fontScale?: number;
  editing?: boolean;
  opacityScale?: number;
  onContextMenu?: (item: Item, event: KonvaEventObject<MouseEvent>) => void;
}

/**
 * Konva text can use a linear gradient directly; vertical text is drawn glyph by
 * glyph and samples the same gradient in `gradientColorAt`.
 */
function textFillProps(item: TextItem, width: number, height: number) {
  const gradient = sanitizeGradient(item.gradient);
  if (!gradient) return { fill: item.color };
  const { start, end } = gradientPoints(gradient.angle, width, height);
  return {
    fillLinearGradientStartPoint: start,
    fillLinearGradientEndPoint: end,
    fillLinearGradientColorStops: gradientColorStops(gradient),
    fillPriority: "linear-gradient" as const,
  };
}

/**
 * Fill properties for a shape. A gradient (when present and valid) replaces the
 * flat fill; otherwise the shape uses `fill` exactly as before, so projects
 * saved before gradients existed render unchanged.
 */
function fillProps(item: Extract<Item, { kind: "rect" | "round" | "ellipse" | "line" }>) {
  const gradient = sanitizeGradient(item.gradient);
  if (!gradient || item.kind === "line") {
    return { fill: item.kind === "line" ? undefined : rgba(item.fill) };
  }
  const { start, end } = gradientPoints(gradient.angle, item.w, item.h);
  return {
    fillLinearGradientStartPoint: start,
    fillLinearGradientEndPoint: end,
    fillLinearGradientColorStops: gradientColorStops(gradient),
  };
}

export default function VectorNode({
  item,
  listening,
  register,
  onSelect,
  onMove,
  onTransform,
  onEdit,
  fontScale = 1,
  editing = false,
  opacityScale = 1,
  onContextMenu,
}: VectorNodeProps) {
  const groupRef = useRef<Konva.Group>(null);

  useEffect(() => {
    register(item.id, groupRef.current);
    return () => register(item.id, null);
  }, [item.id, register]);

  const handleDragEnd = (event: KonvaEventObject<DragEvent>) => {
    const node = event.target;
    const dx = node.x() - (item.x + item.w / 2);
    const dy = node.y() - (item.y + item.h / 2);
    node.position({ x: item.x + item.w / 2, y: item.y + item.h / 2 });
    if (Math.abs(dx) > 0.01 || Math.abs(dy) > 0.01) onMove(item.id, dx, dy);
  };

  const handleTransformEnd = (event: KonvaEventObject<Event>) => {
    const node = event.target;
    const scaleX = node.scaleX();
    const scaleY = node.scaleY();
    node.scaleX(1);
    node.scaleY(1);
    const width = Math.max(14, item.w * scaleX);
    const height = Math.max(14, item.h * scaleY);
    onTransform(item.id, {
      x: node.x() - width / 2,
      y: node.y() - height / 2,
      w: width,
      h: height,
      rotation: node.rotation(),
    });
  };

  const additive = (event: KonvaEventObject<MouseEvent | TouchEvent>) => {
    const native = event.evt as MouseEvent | TouchEvent;
    return !!(native && "shiftKey" in native && (native.shiftKey || native.ctrlKey || native.metaKey));
  };

  const textGradient = item.kind === "text" ? sanitizeGradient(item.gradient) : null;
  const textInnerWidth =
    item.kind === "text" ? Math.max(1, item.w - textPadding(item) * 2) : 0;
  const textInnerHeight =
    item.kind === "text" ? Math.max(1, item.h - textPadding(item) * 2) : 0;

  return (
    <Group
      ref={groupRef}
      id={item.id}
      x={item.x + item.w / 2}
      y={item.y + item.h / 2}
      offsetX={item.w / 2}
      offsetY={item.h / 2}
      rotation={item.rotation}
      draggable={listening}
      listening={listening}
      opacity={item.visible === false ? 0 : opacityScale}
      onMouseDown={(event) => {
        onSelect(item.id, additive(event));
        event.cancelBubble = true;
      }}
      onTap={(event) => {
        onSelect(item.id, additive(event));
        event.cancelBubble = true;
      }}
      onDragEnd={handleDragEnd}
      onTransformEnd={handleTransformEnd}
      onDblClick={() => item.kind === "text" && onEdit(item as TextItem)}
      onDblTap={() => item.kind === "text" && onEdit(item as TextItem)}
      onContextMenu={(event) => {
        event.evt.preventDefault();
        onContextMenu?.(item, event);
      }}
    >
      {/* Konva only hit-tests shapes, not groups. A nearly transparent rect gives
          the whole object a clickable/draggable area even though its children are
          non-interactive. */}
      <Rect
        x={0}
        y={0}
        width={item.w}
        height={item.h}
        fill="rgba(0,0,0,0.001)"
        listening={listening}
        perfectDrawEnabled={false}
      />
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
              opacity={item.opacity ?? 1}
              listening={false}
            />
          )}
          {(item.highlightAlpha ?? 0) > 0 && (
            <Rect
              x={textPadding(item)}
              y={textPadding(item)}
              width={textInnerWidth}
              height={textInnerHeight}
              fill={rgba(item.highlightColor ?? "#ffe066", item.highlightAlpha ?? 0)}
              cornerRadius={8}
              opacity={item.opacity ?? 1}
              listening={false}
            />
          )}
          {item.direction === "vertical" ? (
            <Group
              x={textPadding(item)}
              y={textPadding(item)}
              opacity={item.opacity ?? 1}
              listening={false}
            >
              {(() => {
                const layout = layoutVerticalText(item.text, {
                  width: Math.max(1, item.w - textPadding(item) * 2),
                  height: Math.max(1, item.h - textPadding(item) * 2),
                  fontSize: effectiveFontSize(item) * fontScale,
                  lineSpacing: item.lineSpacing,
                  letterSpacing: item.letterSpacing ?? 0,
                  align: item.align,
                });
                return layout.glyphs.map((glyph, index) => (
                  <KonvaText
                    key={`v-${index}`}
                    x={glyph.x + layout.cell / 2}
                    y={glyph.y + layout.cell / 2}
                    offsetX={layout.cell / 2}
                    offsetY={layout.cell / 2}
                    width={layout.cell}
                    height={layout.cell}
                    text={glyph.char}
                    fontFamily={item.fontFamily}
                    fontSize={effectiveFontSize(item) * fontScale}
                    fontStyle={`${item.bold ? "bold " : ""}${item.italic ? "italic" : ""}`.trim()}
                    fill={
                      textGradient
                        ? gradientColorAt(
                            textGradient,
                            glyph.x + layout.cell / 2,
                            glyph.y + layout.cell / 2,
                            textInnerWidth,
                            textInnerHeight
                          )
                        : item.color
                    }
                    stroke={item.strokeWidth > 0 ? item.strokeColor : undefined}
                    strokeWidth={item.strokeWidth}
                    fillAfterStrokeEnabled
                    shadowEnabled={item.shadow}
                    shadowColor="#000000"
                    shadowBlur={4}
                    shadowOffsetX={3}
                    shadowOffsetY={3}
                    align="center"
                    verticalAlign="middle"
                    rotation={glyph.rotate ? 90 : 0}
                    listening={false}
                  />
                ));
              })()}
            </Group>
          ) : (
            <KonvaText
              x={textPadding(item)}
              y={textPadding(item)}
              width={Math.max(1, item.w - textPadding(item) * 2)}
              height={Math.max(1, item.h - textPadding(item) * 2)}
              text={item.text}
              fontFamily={item.fontFamily}
              fontSize={effectiveFontSize(item) * fontScale}
              fontStyle={`${item.bold ? "bold " : ""}${item.italic ? "italic" : ""}`.trim()}
              textDecoration={item.underline ? "underline" : ""}
              letterSpacing={item.letterSpacing ?? 0}
              {...textFillProps(item, textInnerWidth, textInnerHeight)}
              stroke={item.strokeWidth > 0 ? item.strokeColor : undefined}
              strokeWidth={item.strokeWidth}
              fillAfterStrokeEnabled
              shadowEnabled={item.shadow}
              shadowColor="#000000"
              shadowBlur={4}
              shadowOffsetX={3}
              shadowOffsetY={3}
              align={item.align}
              verticalAlign={textVerticalAlign(item)}
              lineHeight={item.lineSpacing}
              wrap="word"
              opacity={editing ? 0 : item.opacity ?? 1}
              listening={false}
            />
          )}
        </>
      ) : item.kind === "ellipse" ? (
        <Ellipse
          x={item.w / 2}
          y={item.h / 2}
          radiusX={item.w / 2}
          radiusY={item.h / 2}
          {...fillProps(item)}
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
          {...fillProps(item)}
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
