import { useMemo, useState } from "react";
import {
  ArrowDown,
  ArrowUp,
  ChevronsDown,
  ChevronsUp,
  Copy,
  Crosshair,
  Eye,
  EyeOff,
  Group as GroupIcon,
  Lock,
  Search,
  Trash2,
  Ungroup,
  Unlock,
} from "lucide-react";
import type { Item, ItemGroup } from "../types";
import type { AlignMode, DistributeAxis } from "../lib/ordering";

interface Props {
  items: Item[];
  selectedIds: string[];
  groups: ItemGroup[];
  onSelect: (ids: string[]) => void;
  onRename: (id: string, name: string) => void;
  onToggleVisible: (id: string) => void;
  onToggleLock: (id: string) => void;
  onOpacity: (id: string, value: number) => void;
  onReorder: (id: string, action: "up" | "down" | "front" | "back") => void;
  onDuplicate: () => void;
  onDelete: () => void;
  onGroup: () => void;
  onUngroup: () => void;
  onAlign: (mode: AlignMode) => void;
  onDistribute: (axis: DistributeAxis) => void;
  onCenter: (id: string) => void;
}

const kindLabel = (item: Item) => {
  if (item.kind === "text") return "Текст";
  if (item.kind === "ellipse") return "Овал";
  if (item.kind === "line") return "Линия";
  if (item.kind === "round") return "Плашка";
  return "Фигура";
};

const itemLabel = (item: Item) =>
  item.name?.trim() ||
  (item.kind === "text" ? item.text.replace(/\s+/g, " ").slice(0, 40) : kindLabel(item));

const itemOpacity = (item: Item) => (item.kind === "text" ? 1 : item.opacity);

export default function ObjectPanel({
  items,
  selectedIds,
  groups,
  onSelect,
  onRename,
  onToggleVisible,
  onToggleLock,
  onOpacity,
  onReorder,
  onDuplicate,
  onDelete,
  onGroup,
  onUngroup,
  onAlign,
  onDistribute,
  onCenter,
}: Props) {
  const [query, setQuery] = useState("");
  const [renaming, setRenaming] = useState<string | null>(null);
  const [draft, setDraft] = useState("");

  const ordered = useMemo(() => [...items].reverse(), [items]);
  const filtered = useMemo(() => {
    const needle = query.trim().toLowerCase();
    if (!needle) return ordered;
    return ordered.filter((item) => {
      const haystack = `${itemLabel(item)} ${item.kind} ${item.id}`.toLowerCase();
      return haystack.includes(needle);
    });
  }, [ordered, query]);

  const primary = selectedIds.length ? items.find((item) => item.id === selectedIds[selectedIds.length - 1]) : null;
  const groupNames = useMemo(
    () => new Map(groups.map((group) => [group.id, group.name])),
    [groups]
  );

  const commitRename = () => {
    if (renaming) onRename(renaming, draft.trim());
    setRenaming(null);
  };

  return (
    <div className="flex h-full flex-col text-[11px]">
      <div className="space-y-1.5 border-b border-line p-2">
        <div className="relative">
          <Search size={13} className="absolute left-2 top-1/2 -translate-y-1/2 text-muted" />
          <input
            className="field h-8 pl-7"
            placeholder="Поиск объектов…"
            value={query}
            onChange={(event) => setQuery(event.target.value)}
          />
        </div>
        <div className="flex flex-wrap gap-1">
          <button className="btn h-7 px-2" onClick={onGroup} disabled={selectedIds.length < 2} title="Группировать (Ctrl+G)">
            <GroupIcon size={13} /> Группа
          </button>
          <button className="btn h-7 px-2" onClick={onUngroup} disabled={selectedIds.length === 0} title="Разгруппировать (Ctrl+Shift+G)">
            <Ungroup size={13} /> Разбить
          </button>
          <button className="btn h-7 px-2" onClick={onDuplicate} disabled={selectedIds.length === 0} title="Дублировать (Ctrl+D)">
            <Copy size={13} />
          </button>
          <button className="btn h-7 px-2" onClick={onDelete} disabled={selectedIds.length === 0} title="Удалить (Delete)">
            <Trash2 size={13} />
          </button>
        </div>
        <div className="flex flex-wrap gap-1">
          {(
            [
              ["left", "⟸"],
              ["center-x", "⇔"],
              ["right", "⟹"],
              ["top", "⇑"],
              ["middle-y", "⇕"],
              ["bottom", "⇓"],
            ] as Array<[AlignMode, string]>
          ).map(([mode, label]) => (
            <button
              key={mode}
              className="btn h-7 w-7 px-0"
              disabled={selectedIds.length < 2}
              onClick={() => onAlign(mode)}
              title={`Выровнять: ${mode}`}
            >
              {label}
            </button>
          ))}
          <button
            className="btn h-7 px-2"
            disabled={selectedIds.length < 3}
            onClick={() => onDistribute("x")}
            title="Распределить по горизонтали"
          >
            ↔
          </button>
          <button
            className="btn h-7 px-2"
            disabled={selectedIds.length < 3}
            onClick={() => onDistribute("y")}
            title="Распределить по вертикали"
          >
            ↕
          </button>
        </div>
        {primary && (
          <div className="flex items-center gap-2">
            <span className="text-muted">Прозрачность</span>
            <input
              type="range"
              min={0}
              max={100}
              value={Math.round(itemOpacity(primary) * 100)}
              onChange={(event) => onOpacity(primary.id, Number(event.target.value) / 100)}
              className="flex-1 accent-[#7c9cff]"
            />
            <span className="w-8 text-right text-muted">{Math.round(itemOpacity(primary) * 100)}%</span>
          </div>
        )}
      </div>

      <div className="min-h-0 flex-1 overflow-y-auto">
        {filtered.length === 0 && (
          <div className="p-3 text-center text-muted">Нет объектов</div>
        )}
        {filtered.map((item) => {
          const selected = selectedIds.includes(item.id);
          const groupName = item.groupId ? groupNames.get(item.groupId) : null;
          return (
            <div
              key={item.id}
              className={`group flex items-center gap-1.5 border-b border-line/60 px-2 py-1.5 ${
                selected ? "bg-accent/15" : "hover:bg-panel2/60"
              }`}
              onClick={(event) => {
                if (event.shiftKey || event.ctrlKey || event.metaKey) {
                  onSelect(
                    selected
                      ? selectedIds.filter((id) => id !== item.id)
                      : [...selectedIds, item.id]
                  );
                } else {
                  onSelect([item.id]);
                }
              }}
            >
              <span className="w-12 shrink-0 rounded bg-panel2 px-1 py-0.5 text-center text-[10px] text-muted">
                {kindLabel(item)}
              </span>
              {renaming === item.id ? (
                <input
                  autoFocus
                  className="field h-6 flex-1 py-0"
                  value={draft}
                  onChange={(event) => setDraft(event.target.value)}
                  onBlur={commitRename}
                  onKeyDown={(event) => {
                    if (event.key === "Enter") commitRename();
                    if (event.key === "Escape") setRenaming(null);
                  }}
                />
              ) : (
                <button
                  className="min-w-0 flex-1 truncate text-left text-body"
                  title={itemLabel(item)}
                  onDoubleClick={() => {
                    setRenaming(item.id);
                    setDraft(itemLabel(item));
                  }}
                >
                  {itemLabel(item)}
                  {groupName ? (
                    <span className="ml-1 rounded bg-accent2/20 px-1 text-[9px] text-accent2">
                      {groupName}
                    </span>
                  ) : null}
                </button>
              )}
              <button
                className="icon-btn h-6 w-6"
                title={item.visible === false ? "Показать" : "Скрыть"}
                onClick={(event) => {
                  event.stopPropagation();
                  onToggleVisible(item.id);
                }}
              >
                {item.visible === false ? <EyeOff size={12} /> : <Eye size={12} />}
              </button>
              <button
                className="icon-btn h-6 w-6"
                title={item.locked ? "Разблокировать" : "Заблокировать"}
                onClick={(event) => {
                  event.stopPropagation();
                  onToggleLock(item.id);
                }}
              >
                {item.locked ? <Lock size={12} /> : <Unlock size={12} />}
              </button>
              <button
                className="icon-btn h-6 w-6"
                title="Показать на холсте"
                onClick={(event) => {
                  event.stopPropagation();
                  onCenter(item.id);
                }}
              >
                <Crosshair size={12} />
              </button>
              <div className="flex flex-col">
                <button className="icon-btn h-4 w-5" title="Выше" onClick={(event) => { event.stopPropagation(); onReorder(item.id, "up"); }}>
                  <ArrowUp size={10} />
                </button>
                <button className="icon-btn h-4 w-5" title="Ниже" onClick={(event) => { event.stopPropagation(); onReorder(item.id, "down"); }}>
                  <ArrowDown size={10} />
                </button>
              </div>
              <button className="icon-btn h-6 w-5" title="На передний план" onClick={(event) => { event.stopPropagation(); onReorder(item.id, "front"); }}>
                <ChevronsUp size={11} />
              </button>
              <button className="icon-btn h-6 w-5" title="На задний план" onClick={(event) => { event.stopPropagation(); onReorder(item.id, "back"); }}>
                <ChevronsDown size={11} />
              </button>
            </div>
          );
        })}
      </div>
      <div className="border-t border-line px-2 py-1 text-[10px] text-muted">
        Объектов: {items.length} · Выбрано: {selectedIds.length} · Групп: {groups.length}
      </div>
    </div>
  );
}
