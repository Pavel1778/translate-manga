import { fireEvent, render, screen } from "@testing-library/react";
import { describe, expect, it, vi } from "vitest";
import PropertiesPanel from "./PropertiesPanel";
import { BASE_TEXT_STYLE } from "../../lib/textPresets";
import { DEFAULT_SHAPE_STYLE } from "../../lib/shapeDefaults";
import type { ShapeItem, TextItem } from "../../types";

const textItem: TextItem = {
  ...BASE_TEXT_STYLE,
  id: "t1",
  kind: "text",
  x: 0,
  y: 0,
  w: 200,
  h: 80,
  rotation: 0,
  text: "TEST",
  layer: "text",
};

const shapeItem: ShapeItem = {
  ...DEFAULT_SHAPE_STYLE,
  id: "s1",
  kind: "rect",
  x: 0,
  y: 0,
  w: 100,
  h: 80,
  rotation: 0,
  layer: "shapes",
};

const setup = (selectedItem: TextItem | ShapeItem) => {
  const onPatch = vi.fn();
  render(
    <PropertiesPanel
      selectedItem={selectedItem}
      selectedCount={1}
      fonts={["DejaVu Sans"]}
      textStyle={BASE_TEXT_STYLE}
      setTextStyle={vi.fn()}
      shapeStyle={DEFAULT_SHAPE_STYLE}
      setShapeStyle={vi.fn()}
      onPatch={onPatch}
      docSize={{ width: 800, height: 1200 }}
      pageCount={1}
      activePage={0}
      zoom={1}
      selection={null}
    />
  );
  return onPatch;
};

describe("PropertiesPanel text effects", () => {
  it("shows highlight and text-gradient controls", () => {
    setup(textItem);
    expect(screen.getByText("Подсветка")).toBeTruthy();
    expect(screen.getByText("Прозр. подсв.")).toBeTruthy();
    expect(screen.getByText("Градиент")).toBeTruthy();
  });

  it("enables the text gradient through the patch callback", () => {
    const onPatch = setup(textItem);
    fireEvent.click(screen.getByText("Включить"));
    expect(onPatch).toHaveBeenCalledWith(
      "t1",
      expect.objectContaining({ gradient: expect.objectContaining({ angle: 90 }) }),
      "Градиент текста"
    );
  });

  it("keeps shape gradient controls", () => {
    const onPatch = setup(shapeItem);
    fireEvent.click(screen.getByText("Включить"));
    expect(onPatch).toHaveBeenCalledWith(
      "s1",
      expect.objectContaining({ gradient: expect.objectContaining({ angle: 90 }) }),
      "Градиент фигуры"
    );
  });
});
