import {
  Circle,
  CircleDashed,
  Crop,
  Droplets,
  Eraser,
  Hand,
  Lasso,
  Minus,
  MousePointer2,
  PaintBucket,
  Paintbrush,
  Pipette,
  RectangleHorizontal,
  Scissors,
  ScanText,
  Square,
  SquareDashed,
  Stamp,
  Type,
  Wand2,
} from "lucide-react";
import type { Tool } from "../types";
import { TOOL_LABELS, TOOL_SHORTCUTS } from "../types";

interface Props {
  tool: Tool;
  setTool: (tool: Tool) => void;
  color: string;
  setColor: (color: string) => void;
  onToolContextMenu?: (tool: Tool, event: { clientX: number; clientY: number }) => void;
}

const GROUPS: Array<Array<{ id: Tool; icon: typeof MousePointer2 }>> = [
  [
    { id: "select", icon: MousePointer2 },
    { id: "hand", icon: Hand },
  ],
  [
    { id: "crop", icon: Crop },
    { id: "split", icon: Scissors },
    { id: "ocr", icon: ScanText },
  ],
  [
    { id: "rect", icon: SquareDashed },
    { id: "ellipse-select", icon: CircleDashed },
    { id: "lasso", icon: Lasso },
  ],
  [{ id: "text", icon: Type }],
  [
    { id: "brush", icon: Paintbrush },
    { id: "eraser", icon: Eraser },
    { id: "restore", icon: Wand2 },
    { id: "stamp", icon: Stamp },
    { id: "fill", icon: PaintBucket },
    { id: "pipette", icon: Pipette },
  ],
  [
    { id: "shape-rect", icon: Square },
    { id: "shape-round", icon: RectangleHorizontal },
    { id: "shape-ellipse", icon: Circle },
    { id: "line", icon: Minus },
  ],
  [{ id: "inpaint", icon: Droplets }],
];

export default function ToolRail({ tool, setTool, color, setColor, onToolContextMenu }: Props) {
  return (
    <aside
      className="flex w-14 shrink-0 flex-col items-center gap-0.5 overflow-y-auto border-r border-line bg-surface py-2"
      aria-label="Инструменты"
    >
      {GROUPS.map((group, groupIndex) => (
        <div key={`group-${groupIndex}`} className="flex w-full flex-col items-center gap-0.5">
          {groupIndex > 0 && <div className="my-1 h-px w-8 bg-line" />}
          {group.map(({ id, icon: Icon }) => {
            const active = tool === id;
            const shortcut = TOOL_SHORTCUTS[id];
            return (
              <button
                key={id}
                type="button"
                className={`group relative flex h-10 w-10 items-center justify-center rounded-lg border transition ${
                  active
                    ? "border-accent/60 bg-accent/15 text-body"
                    : "border-transparent text-muted hover:bg-panel2 hover:text-body"
                }`}
                onClick={() => setTool(id)}
                onContextMenu={(event) => {
                  if (!onToolContextMenu) return;
                  event.preventDefault();
                  event.stopPropagation();
                  onToolContextMenu(id, {
                    clientX: event.clientX,
                    clientY: event.clientY,
                  });
                }}
                aria-pressed={active}
                title={shortcut ? `${TOOL_LABELS[id]} (${shortcut})` : TOOL_LABELS[id]}
              >
                <Icon size={18} />
                {active && (
                  <span className="absolute left-0 top-1/2 h-5 w-[2px] -translate-y-1/2 rounded-r bg-accent" />
                )}
              </button>
            );
          })}
        </div>
      ))}

      <div className="mt-auto flex flex-col items-center gap-1.5 pt-3">
        <div className="h-px w-8 bg-line" />
        <label
          className="relative flex h-10 w-10 cursor-pointer items-center justify-center rounded-lg border border-line bg-field"
          title={`Цвет: ${color.toUpperCase()}`}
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
            aria-label="Цвет инструмента"
          />
        </label>
        <div className="text-[9px] uppercase tracking-wide text-muted">цвет</div>
      </div>
    </aside>
  );
}
