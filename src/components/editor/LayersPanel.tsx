import { useEffect, useMemo, useState } from "react";
import {
  ArrowDown,
  ArrowUp,
  Copy,
  Eye,
  EyeOff,
  Layers,
  Lock,
  Plus,
  Trash2,
  Unlock,
} from "lucide-react";
import type { Item, Layer } from "../../types";
import { layerItemCount } from "../../lib/layers";

interface Props {
  layers: Layer[];
  activeLayerId: string;
  items: Item[];
  selectedIds: string[];
  onSelectLayer: (id: string) => void;
  onToggleVisible: (id: string) => void;
  onToggleLock: (id: string) => void;
  onOpacity: (id: string, value: number) => void;
  onRename: (id: string, name: string) => void;
  onAdd: () => void;
  onDuplicate: (id: string) => void;
  onDelete: (id: string) => void;
  onMove: (id: string, direction: "up" | "down") => void;
  onMoveSelection: (layerId: string) => void;
  onSelectLayerItems: (layerId: string) => void;
}

export default function LayersPanel({
  layers,
  activeLayerId,
  items,
  selectedIds,
  onSelectLayer,
  onToggleVisible,
  onToggleLock,
  onOpacity,
  onRename,
  onAdd,
  onDuplicate,
  onDelete,
  onMove,
  onMoveSelection,
  onSelectLayerItems,
}: Props) {
  const [renaming, setRenaming] = useState<string | null>(null);
  const [draft, setDraft] = useState("");
  const ordered = useMemo(() => [...layers].reverse(), [layers]);
  const active = layers.find((layer) => layer.id === activeLayerId) ?? layers[0];
  const [opacityDraft, setOpacityDraft] = useState(active?.opacity ?? 1);

  useEffect(() => {
    setOpacityDraft(active?.opacity ?? 1);
  }, [active?.id, active?.opacity]);

  return (
    <div className="flex h-full flex-col text-[11px]">
      <div className="flex items-center gap-1 border-b border-line px-2 py-1.5">
        <Layers size={13} className="text-accent" />
        <span className="panel-title">Слои</span>
        <span className="ml-auto text-[10px] text-muted">{layers.length}</span>
        <button className="icon-btn h-6 w-6" onClick={onAdd} title="Новый слой">
          <Plus size={13} />
        </button>
        <button
          className="icon-btn h-6 w-6"
          onClick={() => onDuplicate(activeLayerId)}
          title="Дублировать слой"
        >
          <Copy size={12} />
        </button>
        <button
          className="icon-btn h-6 w-6"
          onClick={() => onDelete(activeLayerId)}
          disabled={layers.length < 2}
          title="Удалить слой (объекты переходят ниже)"
        >
          <Trash2 size={12} />
        </button>
      </div>

      <div className="min-h-0 flex-1 overflow-y-auto">
        {ordered.map((layer) => {
          const isActive = layer.id === activeLayerId;
          const count = layerItemCount(items, layer.id);
          return (
            <div
              key={layer.id}
              className={`group flex items-center gap-1 border-b border-line/50 px-1.5 py-1.5 ${
                isActive ? "bg-accent/12" : "hover:bg-panel2/60"
              }`}
              onClick={() => onSelectLayer(layer.id)}
            >
              <button
                className="icon-btn h-6 w-6"
                title={layer.visible ? "Скрыть слой" : "Показать слой"}
                onClick={(event) => {
                  event.stopPropagation();
                  onToggleVisible(layer.id);
                }}
              >
                {layer.visible ? <Eye size={12} /> : <EyeOff size={12} />}
              </button>
              <button
                className="icon-btn h-6 w-6"
                title={layer.locked ? "Разблокировать слой" : "Заблокировать слой"}
                onClick={(event) => {
                  event.stopPropagation();
                  onToggleLock(layer.id);
                }}
              >
                {layer.locked ? <Lock size={12} /> : <Unlock size={12} />}
              </button>

              {renaming === layer.id ? (
                <input
                  autoFocus
                  className="field h-6 flex-1 py-0"
                  value={draft}
                  onChange={(event) => setDraft(event.target.value)}
                  onBlur={() => {
                    onRename(layer.id, draft.trim());
                    setRenaming(null);
                  }}
                  onKeyDown={(event) => {
                    event.stopPropagation();
                    if (event.key === "Enter") {
                      onRename(layer.id, draft.trim());
                      setRenaming(null);
                    }
                    if (event.key === "Escape") setRenaming(null);
                  }}
                  onClick={(event) => event.stopPropagation()}
                />
              ) : (
                <button
                  className="min-w-0 flex-1 truncate text-left text-body"
                  onDoubleClick={(event) => {
                    event.stopPropagation();
                    setRenaming(layer.id);
                    setDraft(layer.name);
                  }}
                  title="Двойной клик — переименовать"
                >
                  {layer.name}
                  <span className="ml-1 text-[9px] text-muted">({count})</span>
                </button>
              )}

              <div className="flex flex-col opacity-0 transition group-hover:opacity-100">
                <button
                  className="icon-btn h-4 w-5"
                  title="Выше"
                  onClick={(event) => {
                    event.stopPropagation();
                    onMove(layer.id, "up");
                  }}
                >
                  <ArrowUp size={10} />
                </button>
                <button
                  className="icon-btn h-4 w-5"
                  title="Ниже"
                  onClick={(event) => {
                    event.stopPropagation();
                    onMove(layer.id, "down");
                  }}
                >
                  <ArrowDown size={10} />
                </button>
              </div>
            </div>
          );
        })}
      </div>

      <div className="space-y-1.5 border-t border-line p-2">
        <div className="flex items-center gap-2">
          <span className="text-muted">Прозрачность</span>
          <input
            type="range"
            min={0}
            max={100}
            value={Math.round(opacityDraft * 100)}
            onChange={(event) => setOpacityDraft(Number(event.target.value) / 100)}
            onPointerUp={() => active && onOpacity(active.id, opacityDraft)}
            onKeyUp={() => active && onOpacity(active.id, opacityDraft)}
            className="flex-1 accent-[#7c9cff]"
          />
          <span className="w-8 text-right text-muted">
            {Math.round(opacityDraft * 100)}%
          </span>
        </div>
        <div className="flex gap-1">
          <button
            className="btn h-7 flex-1 px-2 text-[10px]"
            disabled={selectedIds.length === 0}
            onClick={() => onMoveSelection(active.id)}
            title="Перенести выбранные объекты в этот слой"
          >
            Объекты → сюда
          </button>
          <button
            className="btn h-7 px-2 text-[10px]"
            onClick={() => onSelectLayerItems(active.id)}
            title="Выбрать все объекты слоя"
          >
            Выбрать
          </button>
        </div>
      </div>
    </div>
  );
}
