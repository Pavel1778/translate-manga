import { X } from "lucide-react";
import { tabLabel, type DocTab } from "../lib/docTabs";

interface Props {
  tabs: DocTab[];
  activeId: string;
  onSelect: (id: string) => void;
  onClose: (id: string) => void;
}

export default function DocumentTabs({ tabs, activeId, onSelect, onClose }: Props) {
  if (tabs.length <= 1) return null;
  return (
    <div
      className="flex items-stretch gap-0.5 overflow-x-auto border-b border-line bg-panel/60 px-1"
      role="tablist"
      aria-label="Открытые документы"
    >
      {tabs.map((tab) => {
        const active = tab.id === activeId;
        return (
          <div
            key={tab.id}
            role="tab"
            aria-selected={active}
            title={tab.title}
            onClick={() => onSelect(tab.id)}
            className={`group flex h-7 min-w-0 max-w-[200px] flex-1 cursor-pointer items-center gap-1.5 rounded-t-md border-x border-t px-2 text-[11px] ${
              active
                ? "border-line bg-ink text-body"
                : "border-transparent text-muted hover:bg-panel2/60"
            }`}
          >
            {tab.dirty && (
              <span
                className="h-1.5 w-1.5 shrink-0 rounded-full bg-amber-400"
                aria-label="Не сохранено"
              />
            )}
            <span className="truncate">{tabLabel(tab.title, 22)}</span>
            <button
              className="ml-auto shrink-0 rounded p-0.5 text-muted opacity-60 hover:bg-panel2 hover:text-body group-hover:opacity-100"
              title="Закрыть документ"
              aria-label={`Закрыть ${tab.title}`}
              onClick={(event) => {
                event.stopPropagation();
                onClose(tab.id);
              }}
            >
              <X size={11} />
            </button>
          </div>
        );
      })}
    </div>
  );
}
