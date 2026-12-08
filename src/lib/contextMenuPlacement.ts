export interface Placement {
  left: number;
  top: number;
}

export interface PlacementInput {
  /** Cursor position in client (viewport) pixels. */
  x: number;
  y: number;
  /** Measured menu size in CSS pixels. */
  width: number;
  height: number;
  /** Viewport size in CSS pixels. */
  viewportWidth: number;
  viewportHeight: number;
  /** Space kept between the menu and the viewport edge. */
  margin?: number;
}

/**
 * Places the context menu at the cursor, flipping it to the other side of the
 * cursor when it would overflow the viewport, and clamping as a last resort.
 *
 * The menu is an HTML element in screen space, so this must use client
 * coordinates and the viewport size — not canvas/scene coordinates.
 */
export function flipPlacement({
  x,
  y,
  width,
  height,
  viewportWidth,
  viewportHeight,
  margin = 4,
}: PlacementInput): Placement {
  let left = x;
  if (left + width > viewportWidth - margin) {
    const flipped = x - width;
    left = flipped >= margin ? flipped : Math.max(margin, viewportWidth - width - margin);
  }
  let top = y;
  if (top + height > viewportHeight - margin) {
    const flipped = y - height;
    top = flipped >= margin ? flipped : Math.max(margin, viewportHeight - height - margin);
  }
  return { left: Math.max(margin, left), top: Math.max(margin, top) };
}
