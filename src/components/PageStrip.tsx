import { useEffect, useRef } from "react";
import { AlertTriangle, FileImage } from "lucide-react";
import { pageThumbnail } from "../lib/api";
import type { PageInfo } from "../types";

interface PageThumbProps {
  page: PageInfo;
  active: boolean;
  version?: number;
  onSelect: (page: PageInfo) => void;
}

export function PageThumb({ page, active, version, onSelect }: PageThumbProps) {
  const buttonRef = useRef<HTMLButtonElement>(null);
  const canvasRef = useRef<HTMLCanvasElement>(null);

  useEffect(() => {
    if (active) buttonRef.current?.scrollIntoView({ block: "nearest" });
  }, [active]);

  useEffect(() => {
    const node = buttonRef.current;
    if (!node) return;
    let cancelled = false;

    const load = async () => {
      try {
        const thumb = await pageThumbnail(page.index, 160);
        if (cancelled) return;
        const canvas = canvasRef.current;
        if (!canvas) return;
        canvas.width = thumb.width;
        canvas.height = thumb.height;
        const context = canvas.getContext("2d");
        if (!context) return;
        context.putImageData(
          new ImageData(thumb.data, thumb.width, thumb.height),
          0,
          0
        );
      } catch (error) {
        console.warn("Не удалось построить миниатюру", page.name, error);
      }
    };

    const observer = new IntersectionObserver(
      (entries) => {
        if (entries.some((entry) => entry.isIntersecting)) {
          observer.disconnect();
          void load();
        }
      },
      { rootMargin: "240px" }
    );
    observer.observe(node);
    return () => {
      cancelled = true;
      observer.disconnect();
    };
  }, [page.index, page.name, page.width, page.height, version]);

  return (
    <button
      ref={buttonRef}
      type="button"
      onClick={() => onSelect(page)}
      className={`w-full rounded-lg border p-1.5 text-left transition ${
        active
          ? "border-accent bg-accent/10"
          : "border-line bg-panel/50 hover:border-accent"
      }`}
      title={`${page.name} · ${page.format}${page.extension_mismatch ? " · расширение не совпадает" : ""}`}
    >
      <div className="relative flex min-h-[40px] items-center justify-center overflow-hidden rounded bg-canvas">
        <canvas ref={canvasRef} className="h-auto w-full" />
        {page.extension_mismatch && (
          <span className="absolute right-1 top-1 rounded bg-amber-500/90 p-0.5 text-black">
            <AlertTriangle size={12} />
          </span>
        )}
      </div>
      <div className="mt-1 flex items-center gap-1">
        <FileImage size={11} className="shrink-0 text-muted" />
        <span className="truncate text-[10px] text-body">{page.name}</span>
      </div>
      <div className="text-[9px] text-muted">
        {page.width}×{page.height} · {page.format}
      </div>
    </button>
  );
}

interface Props {
  pages: PageInfo[];
  activeIndex: number;
  version?: number;
  onSelect: (page: PageInfo, index: number) => void;
  recursive: boolean;
  onRecursiveChange: (value: boolean) => void;
  errors: string[];
  warnings: string[];
}

export default function PageStrip({
  pages,
  activeIndex,
  version,
  onSelect,
  recursive,
  onRecursiveChange,
  errors,
  warnings,
}: Props) {
  if (!pages.length) return null;
  return (
    <aside className="flex w-[190px] shrink-0 flex-col border-r border-line bg-surface">
      <div className="border-b border-line px-2.5 py-2">
        <div className="panel-title mb-1">Страницы · {pages.length}</div>
        <label className="flex items-center gap-1.5 text-[10px] text-muted">
          <input
            type="checkbox"
            checked={recursive}
            onChange={(event) => onRecursiveChange(event.target.checked)}
            className="accent-[#7c9cff]"
          />
          Импортировать подпапки
        </label>
      </div>
      <div className="min-h-0 flex-1 space-y-2 overflow-y-auto p-2">
        {pages.map((page, index) => (
          <PageThumb
            key={`${page.index}:${page.path}`}
            page={page}
            active={index === activeIndex}
            version={version}
            onSelect={(selected) => onSelect(selected, index)}
          />
        ))}
      </div>
      {(errors.length > 0 || warnings.length > 0) && (
        <details className="max-h-48 shrink-0 overflow-auto border-t border-line bg-panel/40 px-2.5 py-1.5 text-[10px]">
          <summary className="cursor-pointer text-amber-300">
            Проблемы импорта: {errors.length + warnings.length}
          </summary>
          <div className="mt-1 space-y-1">
            {errors.map((error, index) => (
              <div key={`error-${index}`} className="text-red-300">
                {error}
              </div>
            ))}
            {warnings.map((warning, index) => (
              <div key={`warning-${index}`} className="text-amber-200">
                {warning}
              </div>
            ))}
          </div>
        </details>
      )}
    </aside>
  );
}
