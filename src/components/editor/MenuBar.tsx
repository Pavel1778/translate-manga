import { useEffect, useRef, useState } from "react";
import { getVersion } from "@tauri-apps/api/app";
import { Check } from "lucide-react";

export interface MenuItem {
  label?: string;
  shortcut?: string;
  action?: () => void;
  disabled?: boolean;
  checked?: boolean;
  separator?: boolean;
}

export interface MenuDefinition {
  id: string;
  label: string;
  items: MenuItem[];
}

interface Props {
  menus: MenuDefinition[];
  title: string;
  subtitle?: string;
  dirty?: boolean;
}

export default function MenuBar({ menus, title, subtitle, dirty }: Props) {
  const [open, setOpen] = useState<string | null>(null);
  const [version, setVersion] = useState("");
  const rootRef = useRef<HTMLDivElement>(null);

  useEffect(() => {
    let alive = true;
    getVersion()
      .then((value) => {
        if (alive) setVersion(value);
      })
      .catch(() => {
        // The version badge is cosmetic; a non-Tauri preview has no API.
      });
    return () => {
      alive = false;
    };
  }, []);

  useEffect(() => {
    if (!open) return;
    const onPointerDown = (event: MouseEvent) => {
      if (!rootRef.current?.contains(event.target as Node)) setOpen(null);
    };
    const onKey = (event: KeyboardEvent) => {
      if (event.key === "Escape") setOpen(null);
    };
    document.addEventListener("mousedown", onPointerDown);
    document.addEventListener("keydown", onKey);
    return () => {
      document.removeEventListener("mousedown", onPointerDown);
      document.removeEventListener("keydown", onKey);
    };
  }, [open]);

  return (
    <div ref={rootRef} className="relative z-40 flex h-11 shrink-0 items-stretch border-b border-line bg-surface">
      <div className="flex items-center gap-2 border-r border-line px-3">
        <div className="flex h-7 w-7 items-center justify-center rounded-md bg-gradient-to-br from-[#5f86f7] via-[#7c5cff] to-[#ff6b9d] text-[11px] font-bold text-white">
          ЗП
        </div>
        <div className="leading-none">
          <div className="text-[12px] font-semibold text-body">Зато Перевели Studio</div>
          <div className="max-w-[360px] truncate text-[10px] text-muted">
            {title}
            {subtitle ? ` · ${subtitle}` : ""}
            {dirty ? " •" : ""}
          </div>
        </div>
      </div>

      <nav className="flex items-stretch" aria-label="Главное меню">
        {menus.map((menu) => (
          <div key={menu.id} className="relative">
            <button
              type="button"
              className={`h-full px-3 text-[12px] transition ${
                open === menu.id ? "bg-panel2 text-body" : "text-muted hover:bg-panel2/70 hover:text-body"
              }`}
              aria-haspopup="menu"
              aria-expanded={open === menu.id}
              onClick={() => setOpen((value) => (value === menu.id ? null : menu.id))}
              onMouseEnter={() => open && setOpen(menu.id)}
            >
              {menu.label}
            </button>
            {open === menu.id && (
              <div
                role="menu"
                className="absolute left-0 top-full z-50 min-w-[270px] overflow-hidden rounded-b-lg border border-line bg-panel shadow-2xl"
              >
                {menu.items.map((item, index) =>
                  item.separator ? (
                    <div key={`sep-${index}`} className="my-1 h-px bg-line" />
                  ) : (
                    <button
                      key={`${item.label}-${index}`}
                      type="button"
                      role="menuitem"
                      disabled={item.disabled}
                      className="flex w-full items-center gap-2 px-3 py-1.5 text-left text-[12px] text-body transition hover:bg-panel2 disabled:cursor-not-allowed disabled:opacity-40"
                      onClick={() => {
                        setOpen(null);
                        item.action?.();
                      }}
                    >
                      <span className="flex w-4 justify-center text-accent">
                        {item.checked ? <Check size={13} /> : null}
                      </span>
                      <span className="flex-1">{item.label}</span>
                      {item.shortcut ? (
                        <span className="font-mono text-[10px] text-muted">{item.shortcut}</span>
                      ) : null}
                    </button>
                  )
                )}
              </div>
            )}
          </div>
        ))}
      </nav>

      <div className="ml-auto flex items-center gap-1 pr-3 text-[10px] text-muted">
        <span className="rounded border border-line bg-panel2 px-1.5 py-0.5">
          {version ? `v${version}` : "…"}
        </span>
      </div>

    </div>
  );
}
