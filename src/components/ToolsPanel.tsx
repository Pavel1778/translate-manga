import { useState, type ReactNode } from "react";
import { Crop, Droplets, Eraser, Grid3x3, Layers, Move3d, Type } from "lucide-react";
import type { Guide, GridSettings } from "../lib/positioning";
import type {
  BrushSettings,
  Item,
  Selection,
  ShapeStyle,
  TextItem,
  TextStyle,
  Tool,
} from "../types";

interface Props {
  tool: Tool;
  setTool: (tool: Tool) => void;
  brush: BrushSettings;
  setBrush: (brush: BrushSettings) => void;
  color: string;
  setColor: (color: string) => void;
  selection: Selection | null;
  maskPoints: number[][];
  onApplyInpaint: () => void;
  onClearMask: () => void;
  onCropTop: (pixels: number) => void;
  onCropBottom: (pixels: number) => void;
  onRemoveBand: () => void;
  onFillSelection: () => void;
  shapeStyle: ShapeStyle;
  setShapeStyle: (style: ShapeStyle) => void;
  textStyle: TextStyle;
  setTextStyle: (style: TextStyle) => void;
  fonts: string[];
  selectedItem: Item | null;
  onApplyTextStyle: () => void;
  onApplyShapeStyle: () => void;
  onApplyPreset: (preset: "dialog" | "thought" | "shout") => void;
  onCreateText: () => void;
  onResetClean: () => void;
  busy: boolean;
  grid: GridSettings;
  setGrid: (grid: GridSettings) => void;
  guides: Guide[];
  onAddGuide: (orientation: "vertical" | "horizontal") => void;
  onClearGuides: () => void;
  cropRect: Selection | null;
  onApplyCrop: () => void;
  onCancelCrop: () => void;
  fillTolerance: number;
  setFillTolerance: (value: number) => void;
}

function Section({
  icon,
  title,
  children,
}: {
  icon: ReactNode;
  title: string;
  children: ReactNode;
}) {
  return (
    <section className="space-y-3 rounded-xl border border-line bg-panel/70 p-3">
      <div className="flex items-center gap-2 text-body">
        <span className="text-accent">{icon}</span>
        <span className="text-xs font-semibold uppercase tracking-widest">{title}</span>
      </div>
      {children}
    </section>
  );
}

function Field({
  label,
  children,
}: {
  label: string;
  children: ReactNode;
}) {
  return (
    <label className="flex items-center justify-between gap-2 text-xs text-body">
      <span className="text-muted">{label}</span>
      <span className="flex items-center gap-2">{children}</span>
    </label>
  );
}

function ColorInput({
  value,
  onChange,
}: {
  value: string;
  onChange: (value: string) => void;
}) {
  return (
    <span className="inline-flex items-center gap-1.5">
      <input
        type="color"
        value={value.length === 8 ? `#${value.slice(2)}` : value}
        onChange={(event) => onChange(event.target.value)}
        className="h-7 w-9 cursor-pointer rounded border border-line bg-transparent"
      />
      <span className="font-mono text-[10px] text-muted">{value.toUpperCase()}</span>
    </span>
  );
}

export default function ToolsPanel({
  tool,
  setTool,
  brush,
  setBrush,
  color,
  setColor,
  selection,
  maskPoints,
  onApplyInpaint,
  onClearMask,
  onCropTop,
  onCropBottom,
  onRemoveBand,
  onFillSelection,
  shapeStyle,
  setShapeStyle,
  textStyle,
  setTextStyle,
  fonts,
  selectedItem,
  onApplyTextStyle,
  onApplyShapeStyle,
  onApplyPreset,
  onCreateText,
  onResetClean,
  busy,
  grid,
  setGrid,
  guides,
  onAddGuide,
  onClearGuides,
  cropRect,
  onApplyCrop,
  onCancelCrop,
  fillTolerance,
  setFillTolerance,
}: Props) {
  const [cropTop, setCropTop] = useState(0);
  const [cropBottom, setCropBottom] = useState(0);
  const selectedText = selectedItem?.kind === "text" ? (selectedItem as TextItem) : null;

  return (
    <div className="space-y-3 p-3">
      <Section icon={<Droplets size={15} />} title="Кисть и штамп">
        <Field label="Цвет">
          <ColorInput value={color} onChange={setColor} />
        </Field>
        <Field label={`Диаметр · ${brush.size} px`}>
          <input
            type="range"
            min={1}
            max={300}
            value={brush.size}
            onChange={(event) => setBrush({ ...brush, size: Number(event.target.value) })}
            className="w-32 accent-[#7c9cff]"
          />
        </Field>
        <Field label={`Жёсткость · ${Math.round(brush.hardness * 100)}%`}>
          <input
            type="range"
            min={0}
            max={100}
            value={Math.round(brush.hardness * 100)}
            onChange={(event) =>
              setBrush({ ...brush, hardness: Number(event.target.value) / 100 })
            }
            className="w-32 accent-[#7c9cff]"
          />
        </Field>
        <Field label={`Прозрачность · ${Math.round(brush.opacity * 100)}%`}>
          <input
            type="range"
            min={0}
            max={100}
            value={Math.round(brush.opacity * 100)}
            onChange={(event) =>
              setBrush({ ...brush, opacity: Number(event.target.value) / 100 })
            }
            className="w-32 accent-[#7c9cff]"
          />
        </Field>
        <Field label="Диаметр штампа">
          <input
            type="number"
            min={4}
            max={800}
            value={brush.stampSize}
            onChange={(event) =>
              setBrush({ ...brush, stampSize: Number(event.target.value) })
            }
            className="field w-20 py-1"
          />
        </Field>
        <div className="flex gap-2 pt-1">
          <button className="btn flex-1" onClick={() => setTool("brush")}>
            Кисть (B)
          </button>
          <button className="btn flex-1" onClick={() => setTool("stamp")}>
            Штамп (S)
          </button>
        </div>
      </Section>

      <Section icon={<Eraser size={15} />} title="Умный inpainting">
        <Field label="Радиус заполнения">
          <input
            type="number"
            min={1}
            max={60}
            value={brush.inpaintRadius}
            onChange={(event) =>
              setBrush({ ...brush, inpaintRadius: Number(event.target.value) })
            }
            className="field w-20 py-1"
          />
        </Field>
        <Field label="Алгоритм">
          <select
            className="field w-36 py-1"
            value={brush.inpaintMethod}
            onChange={(event) =>
              setBrush({
                ...brush,
                inpaintMethod: event.target.value as "telea" | "ns",
              })
            }
          >
            <option value="telea">Telea (быстрый)</option>
            <option value="ns">Navier–Stokes</option>
          </select>
        </Field>
        <label className="flex items-center gap-2 text-xs text-body">
          <input
            type="checkbox"
            checked={brush.smartMask}
            onChange={(event) => setBrush({ ...brush, smartMask: event.target.checked })}
            className="accent-[#7c9cff]"
          />
          Умная маска — удалять только текст и логотипы
        </label>
        <div className="rounded-lg border border-line bg-field px-2 py-1.5 text-[11px] text-muted">
          {selection
            ? `Выделение: ${Math.round(selection.w)}×${Math.round(selection.h)} px`
            : "Выделите бабл рамкой (R) или нарисуйте маску кистью (E)."}
          {maskPoints.length > 0 ? ` · точек маски: ${maskPoints.length}` : ""}
        </div>
        <div className="flex gap-2">
          <button
            className="btn btn-primary flex-1"
            onClick={onApplyInpaint}
            disabled={busy || (!selection && maskPoints.length === 0)}
          >
            Применить inpainting
          </button>
          <button className="btn" onClick={onClearMask} disabled={maskPoints.length === 0}>
            Очистить
          </button>
        </div>
      </Section>

      <Section icon={<Crop size={15} />} title="Обрезка шапок и подвалов">
        <div className="grid grid-cols-2 gap-2">
          <div className="space-y-1">
            <div className="text-[11px] text-muted">Сверху, px</div>
            <input
              type="number"
              min={0}
              value={cropTop}
              onChange={(event) => setCropTop(Number(event.target.value))}
              className="field py-1"
            />
            <button className="btn w-full" onClick={() => onCropTop(cropTop)}>
              Срезать сверху
            </button>
          </div>
          <div className="space-y-1">
            <div className="text-[11px] text-muted">Снизу, px</div>
            <input
              type="number"
              min={0}
              value={cropBottom}
              onChange={(event) => setCropBottom(Number(event.target.value))}
              className="field py-1"
            />
            <button className="btn w-full" onClick={() => onCropBottom(cropBottom)}>
              Срезать снизу
            </button>
          </div>
        </div>
        <button className="btn w-full" onClick={onRemoveBand} disabled={!selection}>
          Удалить выделенную полосу
        </button>
        <button className="btn w-full" onClick={onFillSelection} disabled={!selection}>
          Залить выделение текущим цветом
        </button>
        <button className="btn w-full" onClick={onResetClean}>
          Вернуть оригинал (сбросить клин)
        </button>
      </Section>

      <Section icon={<Layers size={15} />} title="Фигуры">
        <div className="grid grid-cols-2 gap-2">
          <button className="btn" onClick={() => setTool("shape-rect")}>
            Прямоугольник
          </button>
          <button className="btn" onClick={() => setTool("shape-round")}>
            Скруглённая
          </button>
          <button className="btn" onClick={() => setTool("shape-ellipse")}>
            Овал
          </button>
          <button className="btn" onClick={() => setTool("line")}>
            Линия
          </button>
        </div>
        <Field label="Заливка">
          <ColorInput
            value={shapeStyle.fill}
            onChange={(value) => setShapeStyle({ ...shapeStyle, fill: value })}
          />
        </Field>
        <Field label="Обводка">
          <ColorInput
            value={shapeStyle.stroke}
            onChange={(value) => setShapeStyle({ ...shapeStyle, stroke: value })}
          />
        </Field>
        <Field label="Толщина обводки">
          <input
            type="number"
            min={0}
            max={60}
            step={0.5}
            value={shapeStyle.strokeWidth}
            onChange={(event) =>
              setShapeStyle({ ...shapeStyle, strokeWidth: Number(event.target.value) })
            }
            className="field w-20 py-1"
          />
        </Field>
        <Field label="Скругление">
          <input
            type="number"
            min={0}
            max={200}
            value={shapeStyle.radius}
            onChange={(event) =>
              setShapeStyle({ ...shapeStyle, radius: Number(event.target.value) })
            }
            className="field w-20 py-1"
          />
        </Field>
        <Field label={`Прозрачность · ${Math.round(shapeStyle.opacity * 100)}%`}>
          <input
            type="range"
            min={0}
            max={100}
            value={Math.round(shapeStyle.opacity * 100)}
            onChange={(event) =>
              setShapeStyle({ ...shapeStyle, opacity: Number(event.target.value) / 100 })
            }
            className="w-32 accent-[#7c9cff]"
          />
        </Field>
        <button className="btn w-full" onClick={onApplyShapeStyle} disabled={!selectedItem}>
          Применить к выделенной фигуре
        </button>
      </Section>

      <Section icon={<Type size={15} />} title="Тайпсеттинг">
        <Field label="Направление">
          <span className="flex gap-1">
            <button
              className={`btn h-7 px-2 text-[11px] ${
                (textStyle.direction ?? "horizontal") === "horizontal" ? "btn-primary" : ""
              }`}
              onClick={() => setTextStyle({ ...textStyle, direction: "horizontal" })}
            >
              Горизонт.
            </button>
            <button
              className={`btn h-7 px-2 text-[11px] ${
                textStyle.direction === "vertical" ? "btn-primary" : ""
              }`}
              onClick={() => setTextStyle({ ...textStyle, direction: "vertical" })}
            >
              Вертикально
            </button>
          </span>
        </Field>

        <div className="grid grid-cols-3 gap-2">
          <button className="btn text-[11px]" onClick={() => onApplyPreset("dialog")}>
            Обычный диалог
          </button>
          <button className="btn text-[11px]" onClick={() => onApplyPreset("thought")}>
            Мысли
          </button>
          <button className="btn text-[11px]" onClick={() => onApplyPreset("shout")}>
            Звук / Крик
          </button>
        </div>
        <Field label="Шрифт">
          <select
            className="field w-44 py-1"
            value={textStyle.fontFamily}
            onChange={(event) =>
              setTextStyle({ ...textStyle, fontFamily: event.target.value })
            }
          >
            {fonts.map((font) => (
              <option key={font} value={font}>
                {font}
              </option>
            ))}
          </select>
        </Field>
        <div className="grid grid-cols-3 gap-2">
          <Field label="Размер">
            <input
              type="number"
              min={6}
              max={300}
              value={textStyle.fontSize}
              onChange={(event) =>
                setTextStyle({ ...textStyle, fontSize: Number(event.target.value) })
              }
              className="field w-16 py-1"
            />
          </Field>
          <Field label="Интервал">
            <input
              type="number"
              min={0.7}
              max={4}
              step={0.05}
              value={textStyle.lineSpacing}
              onChange={(event) =>
                setTextStyle({ ...textStyle, lineSpacing: Number(event.target.value) })
              }
              className="field w-16 py-1"
            />
          </Field>
          <Field label="Трекинг">
            <input
              type="number"
              min={-5}
              max={30}
              step={0.5}
              value={textStyle.letterSpacing ?? 0}
              onChange={(event) =>
                setTextStyle({
                  ...textStyle,
                  letterSpacing: Number(event.target.value),
                })
              }
              className="field w-16 py-1"
            />
          </Field>
        </div>
        <div className="flex items-center gap-4 text-xs text-body">
          <label className="flex items-center gap-1.5">
            <input
              type="checkbox"
              checked={textStyle.bold}
              onChange={(event) =>
                setTextStyle({ ...textStyle, bold: event.target.checked })
              }
              className="accent-[#7c9cff]"
            />
            Жирный
          </label>
          <label className="flex items-center gap-1.5">
            <input
              type="checkbox"
              checked={textStyle.italic}
              onChange={(event) =>
                setTextStyle({ ...textStyle, italic: event.target.checked })
              }
              className="accent-[#7c9cff]"
            />
            Курсив
          </label>
          <label className="flex items-center gap-1.5">
            <input
              type="checkbox"
              checked={textStyle.shadow}
              onChange={(event) =>
                setTextStyle({ ...textStyle, shadow: event.target.checked })
              }
              className="accent-[#7c9cff]"
            />
            Тень
          </label>
        </div>
        <Field label="Цвет текста">
          <ColorInput
            value={textStyle.color}
            onChange={(value) => setTextStyle({ ...textStyle, color: value })}
          />
        </Field>
        <Field label="Обводка">
          <ColorInput
            value={textStyle.strokeColor}
            onChange={(value) => setTextStyle({ ...textStyle, strokeColor: value })}
          />
        </Field>
        <Field label="Толщина обводки">
          <input
            type="number"
            min={0}
            max={30}
            step={0.5}
            value={textStyle.strokeWidth}
            onChange={(event) =>
              setTextStyle({ ...textStyle, strokeWidth: Number(event.target.value) })
            }
            className="field w-20 py-1"
          />
        </Field>
        <Field label="Выравнивание">
          <select
            className="field w-32 py-1"
            value={textStyle.align}
            onChange={(event) =>
              setTextStyle({
                ...textStyle,
                align: event.target.value as "left" | "center" | "right",
              })
            }
          >
            <option value="center">По центру</option>
            <option value="left">По левому краю</option>
            <option value="right">По правому краю</option>
          </select>
        </Field>
        <Field label="Подложка">
          <ColorInput
            value={textStyle.bgColor}
            onChange={(value) => setTextStyle({ ...textStyle, bgColor: value })}
          />
        </Field>
        <Field label={`Прозрачность подложки · ${textStyle.bgAlpha}`}>
          <input
            type="range"
            min={0}
            max={255}
            value={textStyle.bgAlpha}
            onChange={(event) =>
              setTextStyle({ ...textStyle, bgAlpha: Number(event.target.value) })
            }
            className="w-32 accent-[#7c9cff]"
          />
        </Field>
        {selectedText && (
          <div className="rounded-lg border border-line bg-field px-2 py-1.5 text-[11px] text-muted">
            Выделен текст: «{selectedText.text.slice(0, 60)}»
          </div>
        )}
        <div className="flex gap-2">
          <button className="btn flex-1" onClick={onCreateText}>
            Создать текст (T)
          </button>
          <button
            className="btn btn-primary flex-1"
            onClick={onApplyTextStyle}
            disabled={!selectedText}
          >
            Применить к выделенному
          </button>
        </div>
      </Section>

      <Section icon={<Grid3x3 size={15} />} title="Сетка и направляющие">
        <label className="flex items-center justify-between text-xs text-body">
          <span className="text-muted">Показать сетку</span>
          <input
            type="checkbox"
            checked={grid.enabled}
            onChange={(event) => setGrid({ ...grid, enabled: event.target.checked })}
            className="accent-[#7c9cff]"
          />
        </label>
        <label className="flex items-center justify-between text-xs text-body">
          <span className="text-muted">Привязка (Alt — отключить)</span>
          <input
            type="checkbox"
            checked={grid.snap}
            onChange={(event) => setGrid({ ...grid, snap: event.target.checked })}
            className="accent-[#7c9cff]"
          />
        </label>
        <Field label="Шаг сетки">
          <input
            type="number"
            min={4}
            max={512}
            value={grid.size}
            onChange={(event) =>
              setGrid({ ...grid, size: Math.max(4, Number(event.target.value) || 4) })
            }
            className="field w-16 py-1"
          />
        </Field>
        <div className="grid grid-cols-2 gap-2">
          <button className="btn" onClick={() => onAddGuide("vertical")}>
            + Вертикальная
          </button>
          <button className="btn" onClick={() => onAddGuide("horizontal")}>
            + Горизонтальная
          </button>
        </div>
        <div className="text-[11px] text-muted">
          Направляющих: {guides.length}. Перетащите линию на холсте, двойной клик — удалить.
        </div>
        <button className="btn w-full" onClick={onClearGuides} disabled={!guides.length}>
          Удалить все направляющие
        </button>
      </Section>

      {tool === "crop" && (
        <Section icon={<Crop size={15} />} title="Обрезка страницы">
          <div className="text-[11px] text-muted">
            {cropRect
              ? `Рамка: ${Math.round(cropRect.w)} × ${Math.round(cropRect.h)} px`
              : "Нарисуйте рамку на странице. Маркеры меняют размер, рамку можно двигать."}
          </div>
          <div className="flex gap-2">
            <button
              className="btn btn-primary flex-1"
              onClick={onApplyCrop}
              disabled={!cropRect || busy}
            >
              Применить
            </button>
            <button className="btn flex-1" onClick={onCancelCrop} disabled={!cropRect}>
              Отменить
            </button>
          </div>
        </Section>
      )}

      {tool === "fill" && (
        <Section icon={<Move3d size={15} />} title="Заливка">
          <Field label="Допуск цвета">
            <input
              type="number"
              min={0}
              max={255}
              value={fillTolerance}
              onChange={(event) => setFillTolerance(Number(event.target.value))}
              className="field w-16 py-1"
            />
          </Field>
          <div className="text-[11px] text-muted">
            Клик по области заливает пиксели, близкие по цвету, текущим цветом.
          </div>
        </Section>
      )}
    </div>
  );
}
