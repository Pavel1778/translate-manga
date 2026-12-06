import { History, Redo2, Undo2 } from "lucide-react";
import type { HistoryEntry } from "../../types";

interface Props {
  entries: HistoryEntry[];
  index: number;
  onUndo: () => void;
  onRedo: () => void;
  onJump: (index: number) => void;
}

export default function HistoryPanel({ entries, index, onUndo, onRedo, onJump }: Props) {
  const rows = entries.map((entry, position) => ({ entry, position })).reverse();
  return (
    <div className="flex h-full flex-col text-[11px]">
      <div className="flex items-center gap-1 border-b border-line px-2 py-1.5">
        <History size={13} className="text-accent" />
        <span className="panel-title">История</span>
        <span className="ml-auto text-[10px] text-muted">
          {index}/{entries.length}
        </span>
        <button
          className="icon-btn h-6 w-6"
          onClick={onUndo}
          disabled={index === 0}
          title="Отменить (Ctrl+Z)"
        >
          <Undo2 size={13} />
        </button>
        <button
          className="icon-btn h-6 w-6"
          onClick={onRedo}
          disabled={index >= entries.length}
          title="Повторить (Ctrl+Shift+Z)"
        >
          <Redo2 size={13} />
        </button>
      </div>
      <div className="min-h-0 flex-1 overflow-y-auto">
        <button
          className={`flex w-full items-center gap-2 border-b border-line/50 px-2 py-1.5 text-left ${
            index === 0 ? "bg-accent/12 text-body" : "text-muted hover:bg-panel2/60"
          }`}
          onClick={() => onJump(0)}
        >
          <span className="h-1.5 w-1.5 rounded-full bg-muted" />
          Исходное состояние
        </button>
        {rows.map(({ entry, position }) => {
          const active = position + 1 === index;
          const undone = position + 1 > index;
          return (
            <button
              key={`${entry.type}-${position}`}
              className={`flex w-full items-center gap-2 border-b border-line/50 px-2 py-1.5 text-left ${
                active ? "bg-accent/12 text-body" : undone ? "text-muted/60 hover:bg-panel2/40" : "text-body hover:bg-panel2/60"
              }`}
              onClick={() => onJump(position + 1)}
              title={entry.label}
            >
              <span
                className={`h-1.5 w-1.5 rounded-full ${
                  active ? "bg-accent" : undone ? "bg-line" : "bg-emerald-500/70"
                }`}
              />
              <span className="min-w-0 flex-1 truncate">{entry.label}</span>
              <span className="rounded bg-panel2 px-1 text-[9px] text-muted">
                {entry.type === "raster" ? "растр" : "вектор"}
              </span>
            </button>
          );
        })}
        {entries.length === 0 && (
          <div className="p-3 text-center text-muted">Пока нет действий</div>
        )}
      </div>
      <div className="border-t border-line px-2 py-1 text-[10px] text-muted">
        Ctrl+Z — отменить · Ctrl+Shift+Z — повторить
      </div>
    </div>
  );
}
