import { describe, expect, it } from "vitest";

/**
 * The context menu is an HTML element positioned in screen pixels, while the
 * canvas reports pointer positions in scene coordinates. Passing scene
 * coordinates to `left`/`top` put the menu far from the cursor as soon as the
 * view was zoomed or panned — which is why "Обрезать по выделению" was hard to
 * click at non-default zoom levels.
 *
 * `sceneToScreen` mirrors the inverse of `CanvasStage.pointerScene()`.
 */
export function sceneToScreen(
  scene: { x: number; y: number },
  pan: { x: number; y: number },
  zoom: number
) {
  return { x: scene.x * zoom + pan.x, y: scene.y * zoom + pan.y };
}

describe("context menu placement", () => {
  it("maps scene coordinates through pan and zoom", () => {
    expect(sceneToScreen({ x: 100, y: 200 }, { x: 40, y: 24 }, 1)).toEqual({ x: 140, y: 224 });
    expect(sceneToScreen({ x: 100, y: 200 }, { x: 40, y: 24 }, 2)).toEqual({ x: 240, y: 424 });
  });

  it("matches pointerScene for any pan/zoom pair", () => {
    const pan = { x: 28, y: 24 };
    const zoom = 0.35;
    const pointer = { x: 300, y: 250 };
    const scene = { x: (pointer.x - pan.x) / zoom, y: (pointer.y - pan.y) / zoom };
    const back = sceneToScreen(scene, pan, zoom);
    expect(back.x).toBeCloseTo(pointer.x);
    expect(back.y).toBeCloseTo(pointer.y);
  });

  it("would misplace the menu if scene coordinates were used directly", () => {
    const scene = { x: 700, y: 400 };
    const pan = { x: 28, y: 24 };
    const zoom = 0.35;
    const screen = sceneToScreen(scene, pan, zoom);
    // The bug: using scene.x as a CSS left value.
    expect(screen.x).not.toBeCloseTo(scene.x);
  });
});
