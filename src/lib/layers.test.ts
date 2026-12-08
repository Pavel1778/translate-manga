import { describe, expect, it } from "vitest";
import {
  DEFAULT_LAYERS,
  SHAPE_LAYER_ID,
  TEXT_LAYER_ID,
  itemIsLocked,
  itemIsVisible,
  itemsForExport,
  layerItemCount,
  layerMap,
  migrateItems,
  moveItemsToLayer,
  moveLayer,
  normalizeItemLayers,
  normalizeLayers,
  pickActiveLayer,
  sortItemsByLayer,
} from "./layers";
import type { Item, Layer, TextItem } from "../types";

const textItem = (id: string, layerId?: string): TextItem => ({
  id,
  kind: "text",
  x: 0,
  y: 0,
  w: 100,
  h: 40,
  rotation: 0,
  text: "hello",
  fontFamily: "DejaVu Sans",
  fontSize: 20,
  bold: false,
  italic: false,
  color: "#000000",
  strokeColor: "#ffffff",
  strokeWidth: 0,
  shadow: false,
  align: "left",
  lineSpacing: 1.1,
  bgColor: "#ffffff",
  bgAlpha: 0,
  layer: "text",
  layerId,
});

const shapeItem = (id: string, layerId?: string): Item => ({
  id,
  kind: "rect",
  x: 0,
  y: 0,
  w: 20,
  h: 20,
  rotation: 0,
  fill: "#fff",
  stroke: "#000",
  strokeWidth: 1,
  radius: 0,
  opacity: 1,
  layer: "shapes",
  layerId,
});

describe("layers", () => {
  it("falls back to default layers for legacy projects", () => {
    expect(normalizeLayers(undefined).map((layer) => layer.id)).toEqual([
      SHAPE_LAYER_ID,
      TEXT_LAYER_ID,
    ]);
    expect(normalizeLayers(null)).toHaveLength(2);
  });

  it("drops duplicate ids and sanitizes names", () => {
    const layers = normalizeLayers([
      { id: "a", name: "  ", visible: false, locked: true, opacity: 5 },
      { id: "a", name: "dup" },
      { name: "Без id" },
    ]);
    expect(layers).toHaveLength(2);
    expect(layers[0].name).toBe("Слой 1");
    expect(layers[0].visible).toBe(false);
    expect(layers[0].locked).toBe(true);
    expect(layers[0].opacity).toBe(1);
  });

  it("assigns missing layer ids by object kind", () => {
    const layers = DEFAULT_LAYERS.map((layer) => ({ ...layer }));
    const migrated = migrateItems([textItem("t"), shapeItem("s")], layers);
    expect(migrated[0].layerId).toBe(TEXT_LAYER_ID);
    expect(migrated[1].layerId).toBe(SHAPE_LAYER_ID);
  });

  it("keeps an existing known layer id", () => {
    const layers = normalizeLayers([{ id: "custom", name: "Свой" }]);
    const migrated = migrateItems([textItem("t", "custom")], layers);
    expect(migrated[0].layerId).toBe("custom");
  });

  it("sorts items by layer order", () => {
    const layers = normalizeLayers([
      { id: "bottom", name: "Низ" },
      { id: "top", name: "Верх" },
    ]);
    const sorted = sortItemsByLayer(
      [textItem("top-item", "top"), shapeItem("bottom-item", "bottom")],
      layers
    );
    expect(sorted.map((item) => item.id)).toEqual(["bottom-item", "top-item"]);
  });

  it("honours layer visibility and lock", () => {
    const layers = normalizeLayers([
      { id: "l", name: "L", visible: false, locked: true },
    ]);
    const map = layerMap(layers);
    expect(itemIsVisible(textItem("t", "l"), map)).toBe(false);
    expect(itemIsLocked(textItem("t", "l"), map)).toBe(true);
    expect(itemIsLocked({ ...textItem("t", "l"), locked: false }, map)).toBe(true);
  });

  it("moves a layer up and down", () => {
    const layers = normalizeLayers([
      { id: "a", name: "A" },
      { id: "b", name: "B" },
      { id: "c", name: "C" },
    ]);
    expect(moveLayer(layers, "a", "up").map((layer) => layer.id)).toEqual(["b", "a", "c"]);
    expect(moveLayer(layers, "a", "down").map((layer) => layer.id)).toEqual(["a", "b", "c"]);
    expect(moveLayer(layers, "c", "down").map((layer) => layer.id)).toEqual(["a", "c", "b"]);
  });

  it("moves selected items to another layer", () => {
    const items = [textItem("a", "one"), textItem("b", "one"), textItem("c", "two")];
    const moved = moveItemsToLayer(items, ["a", "c"], "two");
    expect(moved.map((item) => item.layerId)).toEqual(["two", "one", "two"]);
    expect(layerItemCount(moved, "two")).toBe(2);
  });
});

describe("pickActiveLayer", () => {
  it("restores a saved layer that still exists and falls back otherwise", () => {
    const layers = [
      { id: "layer-shapes", name: "Фигуры", visible: true, locked: false, opacity: 1 },
      { id: "layer-text", name: "Текст", visible: true, locked: false, opacity: 1 },
    ];
    expect(pickActiveLayer(layers, "layer-shapes")).toBe("layer-shapes");
    expect(pickActiveLayer(layers, "missing")).toBe("layer-text");
    expect(pickActiveLayer(layers, undefined)).toBe("layer-text");
  });
});

describe("itemsForExport", () => {
  const layers: Layer[] = [
    { id: "shapes", name: "Фигуры", visible: true, locked: false, opacity: 0.5 },
    { id: "text", name: "Текст", visible: false, locked: false, opacity: 1 },
  ];
  const base: Item = {
    id: "a",
    kind: "text",
    x: 0,
    y: 0,
    w: 10,
    h: 10,
    rotation: 0,
    text: "x",
    fontFamily: "DejaVu Sans",
    fontSize: 12,
    bold: false,
    italic: false,
    color: "#000",
    strokeColor: "#fff",
    strokeWidth: 0,
    shadow: false,
    align: "left",
    lineSpacing: 1,
    bgColor: "#fff",
    bgAlpha: 0,
    layer: "text",
    layerId: "text",
  };
  const shape: Item = {
    ...base,
    id: "s",
    kind: "rect",
    layer: "shapes",
    layerId: "shapes",
    fill: "#f00",
    stroke: "#000",
    strokeWidth: 1,
    radius: 0,
    opacity: 0.8,
  } as Item;

  it("drops items on hidden layers", () => {
    expect(itemsForExport([base, shape], layers).map((item) => item.id)).toEqual(["s"]);
  });

  it("multiplies item opacity by layer opacity", () => {
    const exported = itemsForExport([shape], layers);
    expect(exported[0].opacity).toBeCloseTo(0.4);
  });

  it("keeps items untouched when layer opacity is 1", () => {
    const visible = [{ ...layers[0], visible: true, opacity: 1 }, layers[1]];
    const exported = itemsForExport([shape], visible);
    expect(exported[0]).toBe(shape);
  });
});

describe("normalizeItemLayers", () => {
  it("keeps items whose layer exists in the resulting list", () => {
    const duplicated: Layer = {
      id: "layer-copy",
      name: "Текст копия",
      visible: true,
      locked: false,
      opacity: 1,
    };
    const layers = [...DEFAULT_LAYERS, duplicated];
    const items = [textItem("t", duplicated.id), shapeItem("s", SHAPE_LAYER_ID)];
    const normalized = normalizeItemLayers(items, layers);
    expect(normalized[0].layerId).toBe(duplicated.id);
    expect(normalized[1].layerId).toBe(SHAPE_LAYER_ID);
  });

  it("falls back by kind when a layer was removed", () => {
    const layers = DEFAULT_LAYERS.map((layer) => ({ ...layer }));
    const normalized = normalizeItemLayers(
      [textItem("t", "deleted-layer"), shapeItem("s", "deleted-layer")],
      layers
    );
    expect(normalized[0].layerId).toBe(TEXT_LAYER_ID);
    expect(normalized[1].layerId).toBe(SHAPE_LAYER_ID);
  });
});
