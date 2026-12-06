import { useEffect } from "react";
import type { MenuItem } from "./MenuBar";

interface Props {
  x: number;
  y: number;
  items: MenuItem[];
  onClose: () => void;
}

export default function ContextMenu({ x, y, items, onClose }: Props) {
  useEffect(() => {
    const close = () => onClose();
    const key = (event: KeyboardEvent) => {
      if (event.key === "Escape") onClose();
    };
    window.addEventListener("mousedown", close);
    window.addEventListener("keydown", key);
    return () => {
      window.removeEventListener("mousedown", close);
      window.removeEventListener("keydown", key);
    };
  }, [onClose]);

  return (
    <div
      className="fixed z-[80] min-w-[220px] overflow-hidden rounded-lg border border-line bg-panel py-1 shadow-2xl"
      style={{ left: x, top: y }}
      onMouseDown={(event) => event.stopPropagation()}
      role="menu"
    >
      {items.map((item, index) =>
        item.separator ? (
          <div key={`sep-${index}`} className="my-1 h-px bg-line" />
        ) : (
          <button
            key={`${item.label}-${index}`}
            className="flex w-full items-center gap-2 px-3 py-1.5 text-left text-[12px] text-body hover:bg-panel2 disabled:opacity-40"
            disabled={item.disabled}
            onClick={() => {
              onClose();
              item.action?.();
            }}
          >
            <span className="flex-1">{item.label}</span>
            {item.shortcut ? (
              <span className="font-mono text-[10px] text-muted">{item.shortcut}</span>
            ) : null}
          </button>
        )
      )}
    </div>
  );
}
