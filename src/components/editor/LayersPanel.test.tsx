import { fireEvent, render, screen } from "@testing-library/react";
import { describe, expect, it, vi } from "vitest";
import LayersPanel from "./LayersPanel";
import type { Item, Layer } from "../../types";

const layers: Layer[] = [
  { id: "shapes", name: "Фигуры", visible: true, locked: false, opacity: 1 },
  { id: "text", name: "Текст", visible: true, locked: false, opacity: 0.8 },
];

const items: Item[] = [
  {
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
  },
];

const setup = (overrides: Partial<Parameters<typeof LayersPanel>[0]> = {}) => {
  const props = {
    layers,
    activeLayerId: "text",
    items,
    selectedIds: [],
    onSelectLayer: vi.fn(),
    onToggleVisible: vi.fn(),
    onToggleLock: vi.fn(),
    onOpacity: vi.fn(),
    onRename: vi.fn(),
    onAdd: vi.fn(),
    onDuplicate: vi.fn(),
    onDelete: vi.fn(),
    onMove: vi.fn(),
    onMoveSelection: vi.fn(),
    onSelectLayerItems: vi.fn(),
    ...overrides,
  };
  render(<LayersPanel {...props} />);
  return props;
};

describe("LayersPanel", () => {
  it("renders layers top-first with item counts", () => {
    setup();
    expect(screen.getByText("Текст")).toBeTruthy();
    expect(screen.getByText("Фигуры")).toBeTruthy();
    expect(screen.getByText("(1)")).toBeTruthy();
  });

  it("toggles visibility and lock", () => {
    const props = setup();
    fireEvent.click(screen.getAllByTitle("Скрыть слой")[0]);
    expect(props.onToggleVisible).toHaveBeenCalledWith("text");
    fireEvent.click(screen.getAllByTitle("Заблокировать слой")[0]);
    expect(props.onToggleLock).toHaveBeenCalledWith("text");
  });

  it("adds, duplicates and deletes layers", () => {
    const props = setup();
    fireEvent.click(screen.getByTitle("Новый слой"));
    fireEvent.click(screen.getByTitle("Дублировать слой"));
    fireEvent.click(screen.getByTitle("Удалить слой (объекты переходят ниже)"));
    expect(props.onAdd).toHaveBeenCalled();
    expect(props.onDuplicate).toHaveBeenCalledWith("text");
    expect(props.onDelete).toHaveBeenCalledWith("text");
  });

  it("renames a layer on double click", () => {
    const props = setup();
    fireEvent.doubleClick(screen.getByText("Текст"));
    const input = screen.getByDisplayValue("Текст");
    fireEvent.change(input, { target: { value: "Реплики" } });
    fireEvent.keyDown(input, { key: "Enter" });
    expect(props.onRename).toHaveBeenCalledWith("text", "Реплики");
  });

  it("moves selected objects into the active layer", () => {
    const props = setup({ selectedIds: ["a"] });
    fireEvent.click(screen.getByText("Объекты → сюда"));
    expect(props.onMoveSelection).toHaveBeenCalledWith("text");
  });

  it("selects all objects of a layer", () => {
    const props = setup();
    fireEvent.click(screen.getByText("Выбрать"));
    expect(props.onSelectLayerItems).toHaveBeenCalledWith("text");
  });

  it("changes layer opacity", () => {
    const props = setup();
    const slider = screen.getByRole("slider");
    fireEvent.change(slider, { target: { value: "40" } });
    fireEvent.pointerUp(slider);
    expect(props.onOpacity).toHaveBeenCalledWith("text", 0.4);
  });
});
