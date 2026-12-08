import { useSyncExternalStore } from "react";

/**
 * Tiny external store for high-frequency readouts (cursor position, FPS).
 *
 * These values change on every mouse move or animation frame. Keeping them in
 * `App` state re-rendered the whole editor — including the Konva stage — dozens
 * of times per second just to update two numbers in the status bar. Subscribing
 * only the components that display them keeps the canvas off that path.
 */
function createStore<T>(initial: T) {
  let value = initial;
  const listeners = new Set<() => void>();

  const get = () => value;
  const set = (next: T) => {
    if (Object.is(next, value)) return;
    value = next;
    listeners.forEach((listener) => listener());
  };
  const subscribe = (listener: () => void) => {
    listeners.add(listener);
    return () => {
      listeners.delete(listener);
    };
  };
  const useValue = () => useSyncExternalStore(subscribe, get, get);
  return { get, set, subscribe, useValue };
}

export const cursorStore = createStore<{ x: number; y: number }>({ x: 0, y: 0 });
export const fpsStore = createStore<number>(0);

/**
 * Samples the webview frame rate twice a second and publishes it to `fpsStore`.
 * Returns a disposer so the caller can stop sampling when the canvas unmounts.
 */
export function startFpsSampling(): () => void {
  let frames = 0;
  let last = performance.now();
  let handle = 0;
  const loop = (time: number) => {
    frames += 1;
    if (time - last >= 500) {
      fpsStore.set(Math.round((frames * 1000) / (time - last)));
      frames = 0;
      last = time;
    }
    handle = requestAnimationFrame(loop);
  };
  handle = requestAnimationFrame(loop);
  return () => cancelAnimationFrame(handle);
}
