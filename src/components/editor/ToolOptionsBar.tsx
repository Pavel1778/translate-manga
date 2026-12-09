import type { BrushSettings, ShapeStyle, TextStyle, Tool } from "../../types";
import { TOOL_LABELS } from "../../types";

interface Props {
  tool: Tool;
  brush: BrushSettings;
  setBrush: (next: BrushSettings) => void;
  shapeStyle: ShapeStyle;
  setShapeStyle: (next: ShapeStyle) => void;
  textStyle: TextStyle;
  setTextStyle: (next: TextStyle) => void;
  onApplyInpaint?: () => void;
  canApplyInpaint?: boolean;
  onClearMask?: () => void;
}

function Num({
  label,
  value,
  min,
  max,
  step = 1,
  onChange,
}: {
  label: string;
  value: number;
  min: number;
  max: number;
  step?: number;
  onChange: (value: number) => void;
}) {
  return (
    <label className="flex items-center gap-1 text-[11px] text-muted">
      <span className="whitespace-nowrap">{label}</span>
      <input
        type="range"
        className="h-1 w-20 accent-[#7c9cff]"
        min={min}
        max={max}
        step={step}
        value={value}
        onChange={(event) => onChange(Number(event.target.value))}
      />
      <span className="w-7 text-right font-mono text-[10px] text-body">{value}</span>
    </label>
  );
}

/**
 * Options for the active tool, shown directly above the canvas.
 *
 * These used to live only in the right-hand "Инструмент" tab, so every brush
 * tweak forced the user to leave the properties/history panel they were
 * working in. Only the tool that is actually active contributes controls.
 */
export default function ToolOptionsBar({
  tool,
  brush,
  setBrush,
  shapeStyle,
  setShapeStyle,
  textStyle,
  setTextStyle,
  onApplyInpaint,
  canApplyInpaint,
  onClearMask,
}: Props) {
  const brushLike = tool === "brush" || tool === "eraser" || tool === "restore";
  const shapeLike =
    tool === "shape-rect" || tool === "shape-round" || tool === "shape-ellipse" || tool === "line";
  const showInpaint = tool === "inpaint";

  if (!brushLike && !shapeLike && tool !== "stamp" && tool !== "fill" && tool !== "text" && !showInpaint) {
    return null;
  }

  return (
    <div className="flex h-8 shrink-0 items-center gap-3 overflow-x-auto border-b border-line bg-surface px-3">
      <span className="whitespace-nowrap text-[10px] uppercase tracking-wide text-muted">
        {TOOL_LABELS[tool]}
      </span>
      <span className="h-4 w-px shrink-0 bg-line" />

      {brushLike && (
        <>
          <Num label="Размер" value={brush.size} min={1} max={200} onChange={(size) => setBrush({ ...brush, size })} />
          <Num
            label="Жёсткость"
            value={Math.round(brush.hardness * 100)}
            min={0}
            max={100}
            onChange={(value) => setBrush({ ...brush, hardness: value / 100 })}
          />
          <Num
            label="Прозрачность"
            value={Math.round(brush.opacity * 100)}
            min={5}
            max={100}
            onChange={(value) => setBrush({ ...brush, opacity: value / 100 })}
          />
        </>
      )}

      {tool === "stamp" && (
        <Num
          label="Размер штампа"
          value={brush.stampSize}
          min={4}
          max={300}
          onChange={(stampSize) => setBrush({ ...brush, stampSize })}
        />
      )}

      {tool === "fill" && (
        <Num
          label="Допуск заливки"
          value={brush.fillTolerance ?? 24}
          min={0}
          max={120}
          onChange={(fillTolerance) => setBrush({ ...brush, fillTolerance })}
        />
      )}

      {showInpaint && (
        <>
          <Num
            label="Радиус"
            value={brush.inpaintRadius}
            min={1}
            max={40}
            onChange={(inpaintRadius) => setBrush({ ...brush, inpaintRadius })}
          />
          <label className="flex items-center gap-1 text-[11px] text-muted">
            <span>Алгоритм</span>
            <select
              className="field h-6 px-1 py-0 text-[11px]"
              value={brush.inpaintMethod}
              onChange={(event) =>
                setBrush({ ...brush, inpaintMethod: event.target.value as "telea" | "ns" })
              }
            >
              <option value="telea">Telea</option>
              <option value="ns">Navier–Stokes</option>
            </select>
          </label>
          <button
            className="btn h-6 px-2 text-[10px]"
            disabled={!canApplyInpaint}
            onClick={onApplyInpaint}
            title="Применить маску inpainting"
          >
            Применить
          </button>
          <button className="btn h-6 px-2 text-[10px]" onClick={onClearMask}>
            Очистить маску
          </button>
        </>
      )}

      {shapeLike && (
        <>
          <label className="flex items-center gap-1 text-[11px] text-muted">
            <span>Заливка</span>
            <input
              type="color"
              className="h-5 w-6 rounded border border-line bg-transparent"
              value={shapeStyle.fill}
              onChange={(event) => setShapeStyle({ ...shapeStyle, fill: event.target.value })}
            />
          </label>
          <label className="flex items-center gap-1 text-[11px] text-muted">
            <span>Обводка</span>
            <input
              type="color"
              className="h-5 w-6 rounded border border-line bg-transparent"
              value={shapeStyle.stroke}
              onChange={(event) => setShapeStyle({ ...shapeStyle, stroke: event.target.value })}
            />
          </label>
          <Num
            label="Толщина"
            value={shapeStyle.strokeWidth}
            min={0}
            max={30}
            step={0.5}
            onChange={(strokeWidth) => setShapeStyle({ ...shapeStyle, strokeWidth })}
          />
        </>
      )}

      {tool === "text" && (
        <>
          <Num
            label="Размер"
            value={textStyle.fontSize}
            min={8}
            max={200}
            onChange={(fontSize) => setTextStyle({ ...textStyle, fontSize })}
          />
          <label className="flex items-center gap-1 text-[11px] text-muted">
            <span>Цвет</span>
            <input
              type="color"
              className="h-5 w-6 rounded border border-line bg-transparent"
              value={textStyle.color}
              onChange={(event) => setTextStyle({ ...textStyle, color: event.target.value })}
            />
          </label>
        </>
      )}
    </div>
  );
}
