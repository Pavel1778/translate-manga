import type { Item, Layer, LayerKind, LayersState } from "../types";

export const ORIGINAL_LAYER_ID = "layer-original";
export const CLEAN_LAYER_ID = "layer-clean";
export const SHAPES_LAYER_ID = "layer-shapes";
export const TEXT_LAYER_ID = "layer-text";

export const DEFAULT_LAYERS: Layer[] = [
  { id: ORIGINAL_LAYER_ID, name: "Оригинал", kind: "image", visible: true, locked: true },
  { id: CLEAN_LAYER_ID, name: "Cleaning", kind: "raster", visible: true, locked: false },
  { id: SHAPES_LAYER_ID, name: "Фигуры", kind: "shapes", visible: true, locked: false },
  { id: TEXT_LAYER_ID, name: "Текст", kind: "text", visible: true, locked: false },
];

const BASE_IDS = new Set([ORIGINAL_LAYER_ID, CLEAN_LAYER_ID]);

export const isBaseLayer = (layer: Layer) =>
  layer.kind === "image" || layer.kind === "raster";

export const defaultLayerForKind = (kind: LayerKind) =>
  kind === "text" ? TEXT_LAYER_ID : SHAPES_LAYER_ID;

export const layerById = (layers: Layer[], id: string | null | undefined) =>
  layers.find((layer) => layer.id === id) ?? null;

/** Resolves the layer an item belongs to, including legacy items without layerId. */
export const resolveLayerId = (item: Item, layers: Layer[]): string => {
  if (item.layerId && layers.some((layer) => layer.id === item.layerId)) {
    return item.layerId;
  }
  const fallback = item.layer === "text" ? TEXT_LAYER_ID : SHAPES_LAYER_ID;
  if (layers.some((layer) => layer.id === fallback)) return fallback;
  return layers.find((layer) => !isBaseLayer(layer))?.id ?? TEXT_LAYER_ID;
};

export const layerIndex = (layers: Layer[], id: string) =>
  layers.findIndex((layer) => layer.id === id);

/** Bottom-to-top order, which is also the render and export order. */
export const orderedItems = (items: Item[], layers: Layer[]): Item[] =>
  items
    .map((item, index) => ({ item, index, rank: layerIndex(layers, resolveLayerId(item, layers)) }))
    .sort((left, right) => left.rank - right.rank || left.index - right.index)
    .map((entry) => entry.item);

export const isLayerVisible = (layers: Layer[], id: string) =>
  layerById(layers, id)?.visible !== false;

export const isLayerLocked = (layers: Layer[], id: string) =>
  layerById(layers, id)?.locked === true;

export const visibleItems = (items: Item[], layers: Layer[]): Item[] =>
  orderedItems(items, layers).filter(
    (item) => item.visible !== false && isLayerVisible(layers, resolveLayerId(item, layers))
  );

export const itemEditable = (item: Item, layers: Layer[]) => {
  const id = resolveLayerId(item, layers);
  return item.locked !== true && !isLayerLocked(layers, id) && isLayerVisible(layers, id);
};

export const objectCounts = (items: Item[], layers: Layer[]): Record<string, number> => {
  const counts: Record<string, number> = {};
  for (const layer of layers) counts[layer.id] = 0;
  for (const item of items) {
    const id = resolveLayerId(item, layers);
    counts[id] = (counts[id] ?? 0) + 1;
  }
  return counts;
};

export const createLayer = (
  layers: Layer[],
  name?: string,
  kind: LayerKind = "custom"
): { layers: Layer[]; layer: Layer } => {
  const base = name?.trim() || `Слой ${layers.filter((l) => !isBaseLayer(l)).length + 1}`;
  let candidate = base;
  let suffix = 2;
  while (layers.some((layer) => layer.name === candidate)) {
    candidate = `${base} ${suffix++}`;
  }
  const layer: Layer = {
    id: `layer-${Date.now().toString(36)}-${Math.random().toString(36).slice(2, 7)}`,
    name: candidate,
    kind,
    visible: true,
    locked: false,
  };
  return { layers: [...layers, layer], layer };
};

export const renameLayer = (layers: Layer[], id: string, name: string): Layer[] => {
  const clean = name.trim();
  if (!clean) return layers;
  return layers.map((layer) => (layer.id === id ? { ...layer, name: clean } : layer));
};

export const setLayerVisible = (layers: Layer[], id: string, visible: boolean): Layer[] =>
  layers.map((layer) => (layer.id === id ? { ...layer, visible } : layer));

export const setLayerLocked = (layers: Layer[], id: string, locked: boolean): Layer[] =>
  layers.map((layer) => (layer.id === id ? { ...layer, locked } : layer));

export const canDeleteLayer = (layer: Layer) => !BASE_IDS.has(layer.id) && !isBaseLayer(layer);

/** Deletes a layer and moves its items to the fallback layer so nothing vanishes. */
export const deleteLayer = (
  layers: Layer[],
  items: Item[],
  id: string
): { layers: Layer[]; items: Item[] } | null => {
  const target = layerById(layers, id);
  if (!target || !canDeleteLayer(target)) return null;
  const fallback =
    layers
      .filter((layer) => layer.id !== id && !isBaseLayer(layer))
      .slice(-1)[0] ?? layers.find((layer) => layer.id === TEXT_LAYER_ID);
  if (!fallback) return null;
  return {
    layers: layers.filter((layer) => layer.id !== id),
    items: items.map((item) =>
      resolveLayerId(item, layers) === id ? { ...item, layerId: fallback.id } : item
    ),
  };
};

export const duplicateLayer = (
  layers: Layer[],
  items: Item[],
  id: string
): { layers: Layer[]; items: Item[]; layer: Layer } | null => {
  const index = layerIndex(layers, id);
  if (index < 0) return null;
  const source = layers[index];
  const copy: Layer = {
    ...source,
    id: `layer-${Date.now().toString(36)}-${Math.random().toString(36).slice(2, 7)}`,
    name: `${source.name} копия`,
  };
  const copies = items
    .filter((item) => resolveLayerId(item, layers) === id)
    .map((item) => ({
      ...item,
      id: `${item.id}-copy-${Math.random().toString(36).slice(2, 7)}`,
      layerId: copy.id,
      x: item.x + 12,
      y: item.y + 12,
    }));
  const next = [...layers];
  next.splice(index + 1, 0, copy);
  return { layers: next, items: [...items, ...copies], layer: copy };
};

export const moveLayer = (layers: Layer[], id: string, direction: -1 | 1): Layer[] => {
  const index = layerIndex(layers, id);
  if (index < 0) return layers;
  const target = index + direction;
  if (target < 0 || target >= layers.length) return layers;
  const next = [...layers];
  const [layer] = next.splice(index, 1);
  next.splice(target, 0, layer);
  return next;
};

export const reorderLayer = (layers: Layer[], id: string, targetIndex: number): Layer[] => {
  const index = layerIndex(layers, id);
  if (index < 0) return layers;
  const clamped = Math.max(0, Math.min(layers.length - 1, targetIndex));
  if (clamped === index) return layers;
  const next = [...layers];
  const [layer] = next.splice(index, 1);
  next.splice(clamped, 0, layer);
  return next;
};

export const moveItemsToLayer = (items: Item[], ids: string[], layerId: string): Item[] =>
  items.map((item) => (ids.includes(item.id) ? { ...item, layerId } : item));

export const assignMissingLayers = (items: Item[], layers: Layer[]): Item[] =>
  items.map((item) =>
    item.layerId && layers.some((layer) => layer.id === item.layerId)
      ? item
      : { ...item, layerId: resolveLayerId(item, layers) }
  );

export interface LegacyProjectMeta {
  layers?: Layer[];
  layersState?: LayersState;
  activeLayerId?: string;
}

/** Migrates the old four-boolean layer state (or a new layer list) into Layer[]. */
export const migrateLayers = (meta: LegacyProjectMeta | null | undefined): Layer[] => {
  if (meta && Array.isArray(meta.layers) && meta.layers.length > 0) {
    const valid = meta.layers.filter(
      (layer): layer is Layer =>
        !!layer && typeof layer.id === "string" && typeof layer.name === "string"
    );
    if (valid.length > 0) {
      const ids = new Set(valid.map((layer) => layer.id));
      const missing = DEFAULT_LAYERS.filter((layer) => !ids.has(layer.id));
      return [...missing.filter((layer) => isBaseLayer(layer)), ...valid, ...missing.filter((layer) => !isBaseLayer(layer))]
        .filter((layer, index, all) => all.findIndex((entry) => entry.id === layer.id) === index);
    }
  }
  const legacy = meta?.layersState;
  return DEFAULT_LAYERS.map((layer) => {
    if (layer.id === ORIGINAL_LAYER_ID) return { ...layer, visible: legacy?.original !== false };
    if (layer.id === CLEAN_LAYER_ID) return { ...layer, visible: legacy?.clean !== false };
    if (layer.id === SHAPES_LAYER_ID) return { ...layer, visible: legacy?.shapes !== false };
    if (layer.id === TEXT_LAYER_ID) return { ...layer, visible: legacy?.text !== false };
    return layer;
  });
};
