import { useCallback, useEffect, useRef, useState } from "react";

interface Props {
  /** Screen pixels scrolled from the strip top. */
  offset: number;
  /** Whole strip height in screen pixels at the current zoom. */
  total: number;
  /** Visible height in screen pixels. */
  viewport: number;
  onScroll: (offset: number) => void;
}

/**
 * Vertical scrollbar for the manga strip.
 *
 * The canvas scrolls by panning, not by a native scroll container, so the
 * browser's own scrollbar never appears. This mirrors the pan offset and lets
 * the user drag or click to jump through a 40 000 px strip.
 */
export default function PageScrollbar({ offset, total, viewport, onScroll }: Props) {
  const trackRef = useRef<HTMLDivElement>(null);
  const [dragging, setDragging] = useState(false);

  const ratio = total > 0 ? Math.min(1, viewport / total) : 1;
  const maxOffset = Math.max(0, total - viewport);
  const progress = maxOffset > 0 ? Math.min(1, offset / maxOffset) : 0;
  // Keep the thumb grabbable: at least 24px tall, expressed as a percentage so
  // the CSS stays layout-independent.
  const thumbPercent = Math.min(100, Math.max(6, ratio * 100));

  const jumpTo = useCallback(
    (clientY: number) => {
      const track = trackRef.current;
      if (!track) return;
      const rect = track.getBoundingClientRect();
      const thumbHeight = Math.max(24, rect.height * ratio);
      const usable = Math.max(1, rect.height - thumbHeight);
      const relative = Math.min(usable, Math.max(0, clientY - rect.top - thumbHeight / 2));
      onScroll((relative / usable) * maxOffset);
    },
    [maxOffset, onScroll, ratio]
  );

  useEffect(() => {
    if (!dragging) return;
    const move = (event: PointerEvent) => jumpTo(event.clientY);
    const up = () => setDragging(false);
    window.addEventListener("pointermove", move);
    window.addEventListener("pointerup", up);
    return () => {
      window.removeEventListener("pointermove", move);
      window.removeEventListener("pointerup", up);
    };
  }, [dragging, jumpTo]);

  if (total <= viewport) return null;

  return (
    <div
      className="absolute right-1 top-0 z-20 h-full w-3 select-none"
      aria-hidden={false}
      role="scrollbar"
      aria-orientation="vertical"
      aria-valuemin={0}
      aria-valuemax={Math.round(maxOffset)}
      aria-valuenow={Math.round(offset)}
      title="Прокрутка страницы"
    >
      <div
        ref={trackRef}
        className="group h-full w-full cursor-pointer rounded-full bg-transparent"
        onPointerDown={(event) => {
          event.preventDefault();
          jumpTo(event.clientY);
          setDragging(true);
        }}
      >
        <div
          className={`rounded-full transition-colors group-hover:bg-accent/70 ${
            dragging ? "bg-accent" : "bg-muted/40"
          }`}
          style={{
            height: `${thumbPercent}%`,
            top: `${progress * (100 - thumbPercent)}%`,
            position: "relative",
          }}
        />
      </div>
    </div>
  );
}
