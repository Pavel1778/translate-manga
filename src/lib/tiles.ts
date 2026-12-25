import { useEffect, useRef, useState } from "react";
import { getTile } from "./api";

export const TILE = 640;

export interface TileViewport {
  x: number;
  y: number;
  zoom: number;
}

export interface TileSource {
  width: number;
  height: number;
}

export function useTiles(options: {
  doc: TileSource;
  rev: number;
  pan: { x: number; y: number };
  zoom: number;
  size: { width: number; height: number };
  layers: string[];
  /** Stable per-document identity so same-size documents do not share tiles. */
  docKey?: string;
}) {
  const { doc, rev, pan, zoom, size } = options;
  const layersKey = options.layers.join(",");
  const cache = useRef(new Map<string, HTMLCanvasElement>());
  const loading = useRef(new Set<string>());
  const visibleTilesRef = useRef<Set<string>>(new Set());
  const [tick, setTick] = useState(0);
  const [error, setError] = useState<string | null>(null);
  const identity = options.docKey ?? `${doc.width}x${doc.height}`;
  const revRef = useRef(rev);
  const docKeyRef = useRef(identity);
  revRef.current = rev;
  docKeyRef.current = identity;

  useEffect(() => {
    cache.current.clear();
    loading.current.clear();
    setTick((value) => value + 1);
  }, [doc.width, doc.height, rev, identity]);

  useEffect(() => {
    const requestRev = rev;
    const requestDocKey = identity;
    const left = Math.max(0, Math.floor(-pan.x / zoom / TILE));
    const top = Math.max(0, Math.floor(-pan.y / zoom / TILE));
    const right = Math.min(
      Math.ceil(doc.width / TILE),
      Math.ceil((size.width - pan.x) / zoom / TILE) + 1
    );
    const bottom = Math.min(
      Math.ceil(doc.height / TILE),
      Math.ceil((size.height - pan.y) / zoom / TILE) + 1
    );
    const visible = new Set<string>();
    visibleTilesRef.current = visible;
    const tasks: Array<() => Promise<void>> = [];
    const layers = layersKey.split(",").filter(Boolean);

    for (const layer of layers) {
      for (let ty = top; ty < bottom; ty += 1) {
        for (let tx = left; tx < right; tx += 1) {
          const x = tx * TILE;
          const y = ty * TILE;
          const w = Math.min(TILE, doc.width - x);
          const h = Math.min(TILE, doc.height - y);
          if (w <= 0 || h <= 0) continue;
          const key = `${layer}:${x}:${y}`;
          visible.add(key);
          if (cache.current.has(key) || loading.current.has(key)) continue;
          loading.current.add(key);
          tasks.push(async () => {
            try {
              const data = await getTile(x, y, w, h, layer);
              if (
                revRef.current !== requestRev ||
                docKeyRef.current !== requestDocKey ||
                !visibleTilesRef.current.has(key)
              ) {
                return;
              }
              const canvas = document.createElement("canvas");
              canvas.width = data.width;
              canvas.height = data.height;
              canvas.getContext("2d")?.putImageData(data, 0, 0);
              cache.current.set(key, canvas);
            } catch (loadError) {
              setError(String(loadError));
            } finally {
              loading.current.delete(key);
            }
          });
        }
      }
    }

    const worker = async () => {
      while (tasks.length > 0) {
        const task = tasks.shift();
        if (task) await task();
      }
    };

    Promise.all(Array.from({ length: 6 }, () => worker())).then(() => {
      if (revRef.current === requestRev && docKeyRef.current === requestDocKey) {
        setTick((value) => value + 1);
      }
    });

    for (const key of Array.from(cache.current.keys())) {
      if (!visible.has(key)) cache.current.delete(key);
    }

    return () => undefined;
  }, [
    doc.width,
    doc.height,
    rev,
    pan.x,
    pan.y,
    zoom,
    size.width,
    size.height,
    layersKey,
    identity,
  ]);

  return { tiles: cache.current, tick, error };
}

export function sortedTiles(tiles: Map<string, HTMLCanvasElement>) {
  return Array.from(tiles.entries()).sort(
    ([left], [right]) =>
      (left.startsWith("original") ? 0 : 1) - (right.startsWith("original") ? 0 : 1)
  );
}
