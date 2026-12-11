import { useEffect, useRef } from "react";
import type { TextItem } from "../../types";
import { effectiveFontSize, textPadding } from "../../lib/textMetrics";

interface Props {
  item: TextItem;
  pan: { x: number; y: number };
  zoom: number;
  onChange: (text: string) => void;
  onCommit: () => void;
  onCancel: () => void;
  onToggleFormat: (kind: "bold" | "italic" | "underline") => void;
  autoFocus?: boolean;
}

/**
 * Inline text editor rendered as a DOM textarea over the Konva canvas.
 * It owns the keyboard while open: every key event is stopped here so the
 * global shortcut handler can never switch tools or delete objects mid-typing.
 */
export default function TextOverlay({
  item,
  pan,
  zoom,
  onChange,
  onCommit,
  onCancel,
  onToggleFormat,
  autoFocus = true,
}: Props) {
  const ref = useRef<HTMLTextAreaElement>(null);

  useEffect(() => {
    if (!autoFocus) return;
    const node = ref.current;
    if (!node) return;
    // Focus after the click that created the editor has finished, otherwise the
    // canvas can steal focus and a blur handler would close the new empty block.
    const timer = window.setTimeout(() => {
      node.focus({ preventScroll: true });
      node.setSelectionRange(node.value.length, node.value.length);
    }, 0);
    return () => window.clearTimeout(timer);
  }, [autoFocus, item.id]);

  useEffect(() => {
    // The click that inserts a text block mounts this overlay while the same
    // pointerdown is still bubbling. A capture listener added at that moment
    // would close the freshly created editor immediately; arm it next tick.
    let armed = false;
    const timer = window.setTimeout(() => {
      armed = true;
    }, 0);
    const onPointerDown = (event: PointerEvent) => {
      if (!armed) return;
      const target = event.target as HTMLElement | null;
      if (target?.closest("[data-text-editor]")) return;
      if (target?.closest("[data-text-toolbar]")) return;
      onCommit();
    };
    document.addEventListener("pointerdown", onPointerDown, true);
    return () => {
      window.clearTimeout(timer);
      document.removeEventListener("pointerdown", onPointerDown, true);
    };
  }, [onCommit]);

  const padding = textPadding(item) * zoom;
  const fontSize = effectiveFontSize(item) * zoom;

  return (
    <div
      data-text-editor="true"
      className="absolute z-30"
      style={{
        left: pan.x + item.x * zoom,
        top: pan.y + item.y * zoom,
        width: Math.max(24, item.w * zoom),
        height: Math.max(24, item.h * zoom),
        transform: `rotate(${item.rotation}deg)`,
        transformOrigin: "center center",
      }}
    >
      <textarea
        ref={ref}
        value={item.text}
        onChange={(event) => onChange(event.target.value)}
        onKeyDown={(event) => {
          event.stopPropagation();
          if (event.key === "Escape") {
            event.preventDefault();
            onCancel();
            return;
          }
          if (event.key === "Enter" && (event.ctrlKey || event.metaKey)) {
            event.preventDefault();
            onCommit();
            return;
          }
          if ((event.ctrlKey || event.metaKey) && !event.shiftKey) {
            const key = event.key.toLowerCase();
            if (key === "b" || key === "i" || key === "u") {
              event.preventDefault();
              onToggleFormat(key === "b" ? "bold" : key === "i" ? "italic" : "underline");
              return;
            }
          }
        }}
        onKeyUp={(event) => event.stopPropagation()}
        onKeyPress={(event) => event.stopPropagation()}
        spellCheck={false}
        placeholder="Введите текст…"
        className="h-full w-full resize-none rounded-[3px] border-[1.5px] border-accent bg-transparent outline-none"
        style={{
          padding,
          fontFamily: item.fontFamily,
          fontSize,
          lineHeight: item.lineSpacing,
          fontWeight: item.bold ? 700 : 400,
          fontStyle: item.italic ? "italic" : "normal",
          textDecoration: item.underline ? "underline" : "none",
          letterSpacing: item.letterSpacing ?? 0,
          textAlign: item.align,
          color: item.color,
          caretColor: item.color,
          whiteSpace: "pre-wrap",
          overflow: "hidden",
          writingMode: item.direction === "vertical" ? "vertical-rl" : "horizontal-tb",
          textShadow: "0 0 1px rgba(124,156,255,0.85)",
        }}
      />
      <div className="pointer-events-none absolute -top-5 right-0 whitespace-nowrap rounded bg-panel/95 px-1.5 py-0.5 text-[10px] text-muted shadow">
        Esc — отмена · Ctrl+Enter — готово
      </div>
    </div>
  );
}
