import { describe, expect, it } from "vitest";
import type { Item, Layer } from "../types";
import {
  DEFAULT_LAYERS,
  CLEAN_LAYER_ID,
  TEXT_LAYER_ID,
  SHAPES_LAYER_ID,
  ORIGINAL_LAYER_ID,
  assignMissingLayers,
  createLayer,
  deleteLayer,
  duplicateLayer,
  itemEditable,
  migrateLayers,
  moveItemsToLayer,
  moveLayer,
  objectCounts,
  orderedItems,
  reorderLayer,
  resolveLayerId,
  visibleItems,
} from "./layers";

const text = (id: string, layerId?: string): Item =>
  ({
    id,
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
    align: "center",
    lineSpacing: 1,
    letterSpacing: 0,
    bgColor: "#fff",
    bgAlpha: 0,
    layer: "text",
    layerId,
  }) as Item;

describe("layer model", () => {
  it("creates unique named layers", () => {
    const first = createLayer(DEFAULT_LAYERS, "Баллоны");
    const second = createLayer(first.layers, "Баллоны");
    expect(second.layer.name).toBe("Баллоны 2");
    expect(second.layers).toHaveLength(DEFAULT_LAYERS.length + 2);
  });

  it("moves layers and keeps render order", () => {
    const moved = moveLayer(DEFAULT_LAYERS, TEXT_LAYER_ID, -1);
    expect(moved.map((l) => l.id)).toEqual([
      ORIGINAL_LAYER_ID,
      CLEAN_LAYER_ID,
      TEXT_LAYER_ID,
      SHAPES_LAYER_ID,
    ]);
    const reordered = reorderLayer(DEFAULT_LAYERS, TEXT_LAYER_ID, 0);
    expect(reordered[0].id).toBe(TEXT_LAYER_ID);
  });

  it("orders items by layer and keeps stable order inside a layer", () => {
    const layers = [...DEFAULT_LAYERS];
    const items = [text("t1", TEXT_LAYER_ID), text("s1", SHAPES_LAYER_ID), text("t2", TEXT_LAYER_ID)];
    expect(orderedItems(items, layers).map((item) => item.id)).toEqual(["s1", "t1", "t2"]);
  });

  it("hides items of invisible layers and blocks locked ones", () => {
    const layers: Layer[] = DEFAULT_LAYERS.map((layer) =>
      layer.id === TEXT_LAYER_ID ? { ...layer, visible: false } : layer
    );
    const items = [text("t1", TEXT_LAYER_ID), text("s1", SHAPES_LAYER_ID)];
    expect(visibleItems(items, layers).map((item) => item.id)).toEqual(["s1"]);
    const locked = DEFAULT_LAYERS.map((layer) =>
      layer.id === SHAPES_LAYER_ID ? { ...layer, locked: true } : layer
    );
    expect(itemEditable(items[1], locked)).toBe(false);
  });

  it("moves items between layers without losing them", () => {
    const items = [text("t1", TEXT_LAYER_ID)];
    const moved = moveItemsToLayer(items, ["t1"], SHAPES_LAYER_ID);
    expect(moved[0].layerId).toBe(SHAPES_LAYER_ID);
    expect(moved).toHaveLength(1);
  });

  it("deletes a layer and reassigns its objects", () => {
    const created = createLayer(DEFAULT_LAYERS, "Временный");
    const items = [text("t1", created.layer.id)];
    const result = deleteLayer(created.layers, items, created.layer.id);
    expect(result).not.toBeNull();
    expect(result!.layers).toHaveLength(DEFAULT_LAYERS.length);
    expect(result!.items[0].layerId).toBe(TEXT_LAYER_ID);
  });

  it("refuses to delete the base image layers", () => {
    expect(deleteLayer(DEFAULT_LAYERS, [], CLEAN_LAYER_ID)).toBeNull();
  });

  it("duplicates a layer together with its objects", () => {
    const items = [text("t1", TEXT_LAYER_ID)];
    const result = duplicateLayer(DEFAULT_LAYERS, items, TEXT_LAYER_ID);
    expect(result).not.toBeNull();
    expect(result!.items).toHaveLength(2);
    expect(result!.items[1].layerId).toBe(result!.layer.id);
  });

  it("counts objects per layer", () => {
    const counts = objectCounts(
      [text("t1", TEXT_LAYER_ID), text("t2", TEXT_LAYER_ID), text("s1", SHAPES_LAYER_ID)],
      DEFAULT_LAYERS
    );
    expect(counts[TEXT_LAYER_ID]).toBe(2);
    expect(counts[SHAPES_LAYER_ID]).toBe(1);
  });

  it("migrates legacy boolean layer state", () => {
    const migrated = migrateLayers({
      layersState: { original: true, clean: false, shapes: true, text: false },
    });
    expect(migrated.find((l) => l.id === CLEAN_LAYER_ID)!.visible).toBe(false);
    expect(migrated.find((l) => l.id === TEXT_LAYER_ID)!.visible).toBe(false);
  });

  it("keeps a stored layer list and restores missing base layers", () => {
    const stored = [{ ...DEFAULT_LAYERS[2] }];
    const migrated = migrateLayers({ layers: stored as Layer[] });
    expect(migrated.map((l) => l.id)).toContain(ORIGINAL_LAYER_ID);
    expect(migrated.map((l) => l.id)).toContain(SHAPES_LAYER_ID);
  });

  it("assigns a layer to legacy items", () => {
    const legacy = [text("t1")];
    expect(assignMissingLayers(legacy, DEFAULT_LAYERS)[0].layerId).toBe(TEXT_LAYER_ID);
    expect(resolveLayerId(legacy[0], DEFAULT_LAYERS)).toBe(TEXT_LAYER_ID);
  });
});
