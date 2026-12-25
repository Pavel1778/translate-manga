import { Circle, Loader2, PanelsTopLeft } from "lucide-react";
import type { DocInfo, InteractionMode, PageInfo, Selection, Tool } from "../../types";
import { cursorStore, fpsStore } from "../../lib/readouts";
import { TOOL_LABELS } from "../../types";

interface Props {
  doc: DocInfo | null;
  pages: PageInfo[];
  activePage: number;
  zoom: number;
  tool: Tool;
  mode: InteractionMode;
  busy: string | null;
  dirty: boolean;
  selection: Selection | null;
  windowCount?: number;
  onOpenWindows?: () => void;
  onZoom: (value: number) => void;
  onFit: () => void;
}

export default function StatusBar({
  doc,
  pages,
  activePage,
  zoom,
  tool,
  mode,
  busy,
  dirty,
  selection,
  windowCount = 0,
  onOpenWindows,
  onZoom,
  onFit,
}: Props) {
  const page = pages[activePage];
  const cursor = cursorStore.useValue();
  const fps = fpsStore.useValue();
  return (
    <footer className="flex h-7 shrink-0 items-center gap-3 border-t border-line bg-surface px-3 text-[10px] text-muted">
      <span className="font-mono">
        {doc ? `${doc.width} × ${doc.height} px` : "Нет документа"}
      </span>
      <span className="h-3 w-px bg-line" />
      <span>
        Страница: {page ? `${activePage + 1} / ${pages.length}` : "—"}
        {page ? ` · ${page.width}×${page.height}` : ""}
      </span>
      <span className="h-3 w-px bg-line" />
      <span>Инструмент: {TOOL_LABELS[tool]}</span>
      <span className="rounded bg-panel2 px-1 text-[9px] uppercase tracking-wide">
        {mode}
      </span>
      {selection && (
        <>
          <span className="h-3 w-px bg-line" />
          <span className="font-mono">
            Выделение: {Math.round(selection.w)} × {Math.round(selection.h)}
          </span>
        </>
      )}
      <span className="h-3 w-px bg-line" />
      <span className="font-mono">
        x: {cursor.x}, y: {cursor.y}
      </span>

      <span className="ml-auto flex items-center gap-2">
        {onOpenWindows && (
          <button
            className="flex items-center gap-1 rounded border border-line bg-panel2 px-1.5 py-0.5 text-[10px] text-muted hover:text-body"
            title="Окна и рабочие пространства"
            onClick={onOpenWindows}
          >
            <PanelsTopLeft size={11} /> Окна: {windowCount + 1}
          </button>
        )}
        {busy ? (
          <span className="flex items-center gap-1 text-accent">
            <Loader2 size={11} className="animate-spin" /> {busy}
          </span>
        ) : (
          <span className="flex items-center gap-1">
            <Circle
              size={7}
              className={dirty ? "fill-amber-400 text-amber-400" : "fill-emerald-500 text-emerald-500"}
            />
            {dirty ? "Не сохранено" : "Сохранено"}
          </span>
        )}
        <span className="h-3 w-px bg-line" />
        <span title="Кадры в секунду интерфейса">FPS {fps}</span>
        <span className="h-3 w-px bg-line" />
        <button className="hover:text-body" onClick={onFit} title="Вписать по ширине (Ctrl+0)">
          Вписать
        </button>
        <input
          type="range"
          min={3}
          max={400}
          value={Math.round(zoom * 100)}
          onChange={(event) => onZoom(Number(event.target.value) / 100)}
          className="w-24 accent-[#7c9cff]"
          title="Масштаб"
        />
        <span className="w-9 text-right font-mono text-body">{Math.round(zoom * 100)}%</span>
      </span>
    </footer>
  );
}
