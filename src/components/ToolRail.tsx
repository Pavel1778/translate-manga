import {
  Circle,
  Crop,
  Eraser,
  Minus,
  MousePointer2,
  MoveUpRight,
  PaintBucket,
  Paintbrush,
  Pentagon,
  Pipette,
  RectangleHorizontal,
  Square,
  SquareDashed,
  Stamp,
  Type,
} from "lucide-react";
import type { Tool } from "../types";

interface Props {
  tool: Tool;
  setTool: (tool: Tool) => void;
  color: string;
  setColor: (color: string) => void;
}

const TOOLS: Array<{
  id: Tool;
  icon: typeof MousePointer2;
  label: string;
  shortcut: string;
}> = [
  { id: "select", icon: MousePointer2, label: "Выбор и перемещение", shortcut: "V" },
  { id: "pipette", icon: Pipette, label: "Пипетка", shortcut: "I" },
  { id: "brush", icon: Paintbrush, label: "Кисть", shortcut: "B" },
  { id: "eraser", icon: Eraser, label: "Ластик — вернуть оригинал", shortcut: "X" },
  { id: "stamp", icon: Stamp, label: "Штамп (Alt+клик — источник)", shortcut: "S" },
  { id: "inpaint", icon: SquareDashed, label: "Умный ластик / Inpainting", shortcut: "E" },
  { id: "fill", icon: PaintBucket, label: "Заливка области", shortcut: "F" },
  { id: "rect", icon: SquareDashed, label: "Прямоугольное выделение", shortcut: "R" },
  { id: "text", icon: Type, label: "Текст", shortcut: "T" },
  { id: "shape-rect", icon: Square, label: "Прямоугольник", shortcut: "1" },
  { id: "shape-round", icon: RectangleHorizontal, label: "Скруглённая плашка", shortcut: "2" },
  { id: "shape-ellipse", icon: Circle, label: "Овал (пустой бабл)", shortcut: "3" },
  { id: "line", icon: Minus, label: "Линия", shortcut: "4" },
  { id: "arrow", icon: MoveUpRight, label: "Стрелка", shortcut: "5" },
  { id: "polygon", icon: Pentagon, label: "Многоугольник (Enter — завершить)", shortcut: "6" },
  { id: "crop", icon: Crop, label: "Обрезка страницы", shortcut: "C" },
];

export default function ToolRail({ tool, setTool, color, setColor }: Props) {
  return (
    <aside className="flex w-16 shrink-0 flex-col items-center gap-1 border-r border-line bg-surface py-3">
      {TOOLS.map((entry, index) => {
        const Icon = entry.icon;
        const active = tool === entry.id;
        return (
          <div key={entry.id} className="contents">
            {index === 8 && <div className="my-1 h-px w-8 bg-line" />}
            <button
              className={`icon-btn h-10 w-10 ${active ? "icon-btn-active" : ""}`}
              onClick={() => setTool(entry.id)}
              title={`${entry.label} (${entry.shortcut})`}
            >
              <Icon size={19} />
            </button>
          </div>
        );
      })}

      <div className="mt-auto flex flex-col items-center gap-2">
        <div className="h-px w-8 bg-line" />
        <label
          className="relative flex h-10 w-10 cursor-pointer items-center justify-center rounded-lg border border-line bg-field"
          title="Текущий цвет"
        >
          <span
            className="h-6 w-6 rounded-md border border-white/20"
            style={{ background: color }}
          />
          <input
            type="color"
            value={color}
            onChange={(event) => setColor(event.target.value)}
            className="absolute inset-0 h-full w-full cursor-pointer opacity-0"
          />
        </label>
        <div className="text-[10px] uppercase tracking-wide text-muted">цвет</div>
      </div>
    </aside>
  );
}
