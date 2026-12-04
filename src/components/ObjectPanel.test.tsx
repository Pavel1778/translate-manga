import { fireEvent, render, screen } from "@testing-library/react";
import { describe, expect, it, vi } from "vitest";
import type { Item } from "../types";
import ObjectPanel from "./ObjectPanel";

const text = (id: string, textValue: string, extra: Partial<Item> = {}): Item =>
  ({
    id,
    kind: "text",
    x: 0,
    y: 0,
    w: 100,
    h: 40,
    rotation: 0,
    text: textValue,
    fontFamily: "sans",
    fontSize: 18,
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
    ...extra,
  }) as Item;

const setup = (overrides: Partial<Parameters<typeof ObjectPanel>[0]> = {}) => {
  const props = {
    items: [text("a", "Привет"), text("b", "Второй блок")],
    selectedIds: [] as string[],
    groups: [],
    onSelect: vi.fn(),
    onRename: vi.fn(),
    onToggleVisible: vi.fn(),
    onToggleLock: vi.fn(),
    onOpacity: vi.fn(),
    onReorder: vi.fn(),
    onDuplicate: vi.fn(),
    onDelete: vi.fn(),
    onGroup: vi.fn(),
    onUngroup: vi.fn(),
    onAlign: vi.fn(),
    onDistribute: vi.fn(),
    onCenter: vi.fn(),
    ...overrides,
  };
  render(<ObjectPanel {...props} />);
  return props;
};

describe("ObjectPanel", () => {
  it("lists objects in front-to-back order and filters by search", () => {
    setup();
    const rows = screen.getAllByTitle(/Привет|Второй блок/);
    expect(rows[0].textContent).toContain("Второй блок");
    fireEvent.change(screen.getByPlaceholderText("Поиск объектов…"), {
      target: { value: "привет" },
    });
    expect(screen.queryByTitle("Второй блок")).toBeNull();
    expect(screen.getByTitle("Привет")).toBeTruthy();
  });

  it("selects an object on click", () => {
    const props = setup();
    fireEvent.click(screen.getByTitle("Привет"));
    expect(props.onSelect).toHaveBeenCalledWith(["a"]);
  });

  it("adds to selection with ctrl and shift", () => {
    const props = setup({ selectedIds: ["a"] });
    fireEvent.click(screen.getByTitle("Второй блок"), { ctrlKey: true });
    expect(props.onSelect).toHaveBeenCalledWith(["a", "b"]);
  });

  it("toggles visibility, lock and reorder", () => {
    const props = setup({ selectedIds: ["a"] });
    fireEvent.click(screen.getAllByTitle("Скрыть")[0]);
    expect(props.onToggleVisible).toHaveBeenCalledWith("b");
    fireEvent.click(screen.getAllByTitle("Заблокировать")[0]);
    expect(props.onToggleLock).toHaveBeenCalledWith("b");
    fireEvent.click(screen.getAllByTitle("Выше")[0]);
    expect(props.onReorder).toHaveBeenCalledWith("b", "up");
  });

  it("disables grouping with fewer than two selected", () => {
    setup({ selectedIds: ["a"] });
    expect((screen.getByTitle("Группировать (Ctrl+G)") as HTMLButtonElement).disabled).toBe(true);
  });

  it("renames on double click", () => {
    const props = setup();
    fireEvent.doubleClick(screen.getByTitle("Привет"));
    const input = screen.getByDisplayValue("Привет");
    fireEvent.change(input, { target: { value: "Новое имя" } });
    fireEvent.keyDown(input, { key: "Enter" });
    expect(props.onRename).toHaveBeenCalledWith("a", "Новое имя");
  });
});
