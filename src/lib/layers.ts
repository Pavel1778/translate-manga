import type { Item, Layer } from "../types";

export const TEXT_LAYER_ID = "layer-text";
export const SHAPE_LAYER_ID = "layer-shapes";

export const DEFAULT_LAYERS: Layer[] = [
  { id: SHAPE_LAYER_ID, name: "Фигуры", visible: true, locked: false, opacity: 1 },
  { id: TEXT_LAYER_ID, name: "Текст", visible: true, locked: false, opacity: 1 },
];

const sanitizeLayer = (value: Partial<Layer>, index: number): Layer => ({
  id: typeof value.id === "string" && value.id ? value.id : `layer-${index + 1}`,
  name: typeof value.name === "string" && value.name.trim() ? value.name : `Слой ${index + 1}`,
  visible: value.visible !== false,
  locked: value.locked === true,
  opacity: typeof value.opacity === "number" ? Math.min(1, Math.max(0, value.opacity)) : 1,
});

/** Accepts legacy or malformed `meta.layers` and always returns at least one layer. */
export function normalizeLayers(raw: unknown): Layer[] {
  const source = Array.isArray(raw) ? (raw as Partial<Layer>[]) : [];
  const layers = source.map(sanitizeLayer);
  const seen = new Set<string>();
  const unique = layers.filter((layer) => {
    if (seen.has(layer.id)) return false;
    seen.add(layer.id);
    return true;
  });
  if (unique.length === 0) return DEFAULT_LAYERS.map((layer) => ({ ...layer }));
  return unique;
}

/** Projects saved before layers existed get their objects assigned by kind. */
export function migrateItems(items: Item[], layers: Layer[]): Item[] {
  const fallbackText = layers.find((layer) => layer.id === TEXT_LAYER_ID)?.id ?? layers[layers.length - 1].id;
  const fallbackShape = layers.find((layer) => layer.id === SHAPE_LAYER_ID)?.id ?? layers[0].id;
  const known = new Set(layers.map((layer) => layer.id));
  return items.map((item) => {
    if (item.layerId && known.has(item.layerId)) return item;
    return { ...item, layerId: item.kind === "text" ? fallbackText : fallbackShape };
  });
}

export function pickActiveLayer(layers: Layer[], saved: unknown): string {
  const fallback = layers[layers.length - 1]?.id ?? "";
  return typeof saved === "string" && layers.some((layer) => layer.id === saved)
    ? saved
    : fallback;
}

export function nextLayerName(layers: Layer[]): string {
  let index = layers.length + 1;
  const names = new Set(layers.map((layer) => layer.name));
  while (names.has(`Слой ${index}`)) index += 1;
  return `Слой ${index}`;
}

export function createLayer(layers: Layer[], id: string, name = nextLayerName(layers)): Layer {
  return { id, name, visible: true, locked: false, opacity: 1 };
}

export function moveLayer(layers: Layer[], id: string, direction: "up" | "down"): Layer[] {
  const index = layers.findIndex((layer) => layer.id === id);
  if (index < 0) return layers;
  const target = direction === "up" ? index + 1 : index - 1;
  if (target < 0 || target >= layers.length) return layers;
  const next = [...layers];
  [next[index], next[target]] = [next[target], next[index]];
  return next;
}

export function layerMap(layers: Layer[]): Map<string, Layer> {
  return new Map(layers.map((layer) => [layer.id, layer]));
}

export function itemIsVisible(item: Item, layers: Map<string, Layer>): boolean {
  if (item.visible === false) return false;
  const layer = item.layerId ? layers.get(item.layerId) : undefined;
  return layer ? layer.visible : true;
}

export function itemIsLocked(item: Item, layers: Map<string, Layer>): boolean {
  if (item.locked === true) return true;
  const layer = item.layerId ? layers.get(item.layerId) : undefined;
  return layer ? layer.locked : false;
}

/**
 * Items that should be rendered/exported: hidden item layers are dropped and
 * each item opacity is multiplied by its layer opacity, matching the canvas.
 */
export function itemsForExport(
  items: Item[],
  layers: Layer[],
  globalVisibility?: { shapes: boolean; text: boolean }
): Item[] {
  const map = layerMap(layers);
  return sortItemsByLayer(
    items.filter((item) => {
      if (!itemIsVisible(item, map)) return false;
      if (!globalVisibility) return true;
      return item.kind === "text" ? globalVisibility.text : globalVisibility.shapes;
    }),
    layers
  ).map((item) => {
    const layerOpacity = item.layerId ? map.get(item.layerId)?.opacity ?? 1 : 1;
    const base = item.opacity ?? 1;
    const opacity = Math.min(1, Math.max(0, base * layerOpacity));
    return opacity === base ? item : { ...item, opacity };
  });
}

/** Bottom layer first, then the original item order inside each layer. */
export function sortItemsByLayer(items: Item[], layers: Layer[]): Item[] {
  const order = new Map(layers.map((layer, index) => [layer.id, index]));
  return [...items].sort((left, right) => {
    const leftIndex = left.layerId ? order.get(left.layerId) ?? 0 : 0;
    const rightIndex = right.layerId ? order.get(right.layerId) ?? 0 : 0;
    return leftIndex - rightIndex;
  });
}

export function moveItemsToLayer(items: Item[], ids: string[], layerId: string): Item[] {
  const selected = new Set(ids);
  return items.map((item) => (selected.has(item.id) ? { ...item, layerId } : item));
}

/**
 * Ensures every item points at a layer that exists in `layers`. Callers must
 * pass the resulting layer list (including a layer created in the same action),
 * otherwise items copied into a new layer would fall back to the default one.
 */
export function normalizeItemLayers(items: Item[], layers: Layer[]): Item[] {
  const known = new Set(layers.map((layer) => layer.id));
  return items.map((item) => {
    if (item.layerId && known.has(item.layerId)) return item;
    const preferred = item.kind === "text" ? TEXT_LAYER_ID : SHAPE_LAYER_ID;
    const fallback = known.has(preferred) ? preferred : layers[0]?.id;
    return fallback ? { ...item, layerId: fallback } : item;
  });
}

export function layerItemCount(items: Item[], layerId: string): number {
  return items.filter((item) => item.layerId === layerId).length;
}
