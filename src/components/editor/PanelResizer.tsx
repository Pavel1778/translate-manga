import { useCallback, useRef } from "react";

interface Props {
  onResize: (deltaX: number) => void;
  label?: string;
}

/** Thin draggable divider between the canvas and a side panel. */
export default function PanelResizer({ onResize, label = "Изменить ширину панели" }: Props) {
  const lastRef = useRef<number | null>(null);

  const onPointerDown = useCallback((event: React.PointerEvent<HTMLDivElement>) => {
    event.preventDefault();
    lastRef.current = event.clientX;
    event.currentTarget.setPointerCapture(event.pointerId);
  }, []);

  const onPointerMove = useCallback(
    (event: React.PointerEvent<HTMLDivElement>) => {
      if (lastRef.current === null) return;
      const delta = event.clientX - lastRef.current;
      lastRef.current = event.clientX;
      if (delta !== 0) onResize(delta);
    },
    [onResize]
  );

  const stop = useCallback((event: React.PointerEvent<HTMLDivElement>) => {
    lastRef.current = null;
    if (event.currentTarget.hasPointerCapture(event.pointerId)) {
      event.currentTarget.releasePointerCapture(event.pointerId);
    }
  }, []);

  return (
    <div
      role="separator"
      aria-orientation="vertical"
      aria-label={label}
      title={label}
      className="group relative z-20 w-1 shrink-0 cursor-col-resize bg-line/60 transition hover:bg-accent/60"
      onPointerDown={onPointerDown}
      onPointerMove={onPointerMove}
      onPointerUp={stop}
      onPointerCancel={stop}
    />
  );
}
