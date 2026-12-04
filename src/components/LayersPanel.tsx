import { useEffect, useRef, useState } from "react";
import {
  ChevronDown,
  ChevronUp,
  Copy,
  Eye,
  EyeOff,
  Layers,
  Lock,
  Plus,
  Trash2,
  Unlock,
} from "lucide-react";
import type { Layer } from "../types";
import { canDeleteLayer, isBaseLayer } from "../lib/layers";

interface Props {
  layers: Layer[];
  activeLayerId: string;
  counts: Record<string, number>;
  onSelect: (id: string) => void;
  onToggleVisible: (id: string) => void;
  onToggleLock: (id: string) => void;
  onRename: (id: string, name: string) => void;
  onReorder: (id: string, targetIndex: number) => void;
  onMove: (id: string, direction: -1 | 1) => void;
  onCreate: () => void;
  onDuplicate: (id: string) => void;
  onDelete: (id: string) => void;
}

export default function LayersPanel({
  layers,
  activeLayerId,
  counts,
  onSelect,
  onToggleVisible,
  onToggleLock,
  onRename,
  onReorder,
  onMove,
  onCreate,
  onDuplicate,
  onDelete,
}: Props) {
  const [editingId, setEditingId] = useState<string | null>(null);
  const [draft, setDraft] = useState("");
  const [menu, setMenu] = useState<{ id: string; x: number; y: number } | null>(null);
  const [dragId, setDragId] = useState<string | null>(null);
  const menuRef = useRef<HTMLDivElement>(null);

  useEffect(() => {
    if (!menu) return;
    const close = (event: MouseEvent) => {
      if (menuRef.current && !menuRef.current.contains(event.target as Node)) setMenu(null);
    };
    window.addEventListener("mousedown", close);
    return () => window.removeEventListener("mousedown", close);
  }, [menu]);

  const commitRename = () => {
    if (editingId) onRename(editingId, draft);
    setEditingId(null);
  };

  const ordered = [...layers].reverse();

  return (
    <div className="relative">
      <div className="flex items-center gap-1 px-2 py-1.5">
        <Layers size={13} className="text-accent" />
        <span className="text-[11px] font-semibold text-body">Слои</span>
        <span className="ml-auto text-[10px] text-muted">{layers.length}</span>
        <button
          className="icon-btn h-6 w-6"
          title="Новый слой"
          onClick={onCreate}
        >
          <Plus size={13} />
        </button>
      </div>

      <div className="max-h-[220px] overflow-y-auto px-1 pb-1">
        {ordered.map((layer) => {
          const index = layers.findIndex((entry) => entry.id === layer.id);
          const active = layer.id === activeLayerId;
          return (
            <div
              key={layer.id}
              draggable={!isBaseLayer(layer)}
              onDragStart={() => setDragId(layer.id)}
              onDragOver={(event) => {
                if (dragId && dragId !== layer.id) event.preventDefault();
              }}
              onDrop={() => {
                if (!dragId || dragId === layer.id) return;
                onReorder(dragId, index);
                setDragId(null);
              }}
              onDragEnd={() => setDragId(null)}
              onClick={() => onSelect(layer.id)}
              onDoubleClick={() => {
                if (isBaseLayer(layer)) return;
                setEditingId(layer.id);
                setDraft(layer.name);
              }}
              onContextMenu={(event) => {
                event.preventDefault();
                setMenu({ id: layer.id, x: event.clientX, y: event.clientY });
              }}
              className={`group mb-0.5 flex items-center gap-1 rounded px-1.5 py-1 text-[11px] ${
                active ? "bg-accent/20 ring-1 ring-accent/50" : "hover:bg-panel"
              }`}
              title={`${layer.name} · объектов: ${counts[layer.id] ?? 0}`}
            >
              <button
                className="icon-btn h-5 w-5"
                title={layer.visible ? "Скрыть слой" : "Показать слой"}
                onClick={(event) => {
                  event.stopPropagation();
                  onToggleVisible(layer.id);
                }}
              >
                {layer.visible ? <Eye size={12} /> : <EyeOff size={12} className="text-muted" />}
              </button>
              <button
                className="icon-btn h-5 w-5"
                title={layer.locked ? "Разблокировать слой" : "Заблокировать слой"}
                onClick={(event) => {
                  event.stopPropagation();
                  onToggleLock(layer.id);
                }}
              >
                {layer.locked ? <Lock size={12} /> : <Unlock size={12} className="text-muted" />}
              </button>

              {editingId === layer.id ? (
                <input
                  autoFocus
                  value={draft}
                  onChange={(event) => setDraft(event.target.value)}
                  onBlur={commitRename}
                  onKeyDown={(event) => {
                    if (event.key === "Enter") commitRename();
                    if (event.key === "Escape") setEditingId(null);
                  }}
                  className="min-w-0 flex-1 rounded border border-line bg-field px-1 py-0.5 text-[11px] text-body"
                />
              ) : (
                <span
                  className={`min-w-0 flex-1 truncate ${layer.visible ? "text-body" : "text-muted"}`}
                >
                  {layer.name}
                </span>
              )}

              <span className="w-5 text-right text-[10px] text-muted">
                {counts[layer.id] ?? 0}
              </span>

              <span className="flex opacity-0 transition group-hover:opacity-100">
                <button
                  className="icon-btn h-5 w-5"
                  title="Выше"
                  onClick={(event) => {
                    event.stopPropagation();
                    onMove(layer.id, 1);
                  }}
                >
                  <ChevronUp size={12} />
                </button>
                <button
                  className="icon-btn h-5 w-5"
                  title="Ниже"
                  onClick={(event) => {
                    event.stopPropagation();
                    onMove(layer.id, -1);
                  }}
                >
                  <ChevronDown size={12} />
                </button>
              </span>
            </div>
          );
        })}
      </div>

      {menu && (
        <div
          ref={menuRef}
          className="fixed z-50 min-w-[170px] rounded-lg border border-line bg-panel p-1 text-[11px] shadow-xl"
          style={{ left: menu.x, top: menu.y }}
        >
          {(() => {
            const layer = layers.find((entry) => entry.id === menu.id);
            if (!layer) return null;
            const base = isBaseLayer(layer);
            return (
              <>
                {!base && (
                  <button
                    className="block w-full rounded px-2 py-1 text-left text-body hover:bg-field"
                    onClick={() => {
                      setEditingId(layer.id);
                      setDraft(layer.name);
                      setMenu(null);
                    }}
                  >
                    Переименовать
                  </button>
                )}
                <button
                  className="block w-full rounded px-2 py-1 text-left text-body hover:bg-field"
                  onClick={() => {
                    onDuplicate(layer.id);
                    setMenu(null);
                  }}
                >
                  Дублировать слой
                </button>
                <button
                  className="block w-full rounded px-2 py-1 text-left text-body hover:bg-field"
                  onClick={() => {
                    onToggleVisible(layer.id);
                    setMenu(null);
                  }}
                >
                  {layer.visible ? "Скрыть" : "Показать"}
                </button>
                <button
                  className="block w-full rounded px-2 py-1 text-left text-body hover:bg-field"
                  onClick={() => {
                    onToggleLock(layer.id);
                    setMenu(null);
                  }}
                >
                  {layer.locked ? "Разблокировать" : "Заблокировать"}
                </button>
                {canDeleteLayer(layer) && (
                  <button
                    className="block w-full rounded px-2 py-1 text-left text-red-300 hover:bg-field"
                    onClick={() => {
                      onDelete(layer.id);
                      setMenu(null);
                    }}
                  >
                    <Trash2 size={11} className="mr-1 inline" /> Удалить слой
                  </button>
                )}
                {base && (
                  <div className="px-2 py-1 text-[10px] text-muted">
                    Базовый слой нельзя удалить
                  </div>
                )}
              </>
            );
          })()}
        </div>
      )}
    </div>
  );
}
