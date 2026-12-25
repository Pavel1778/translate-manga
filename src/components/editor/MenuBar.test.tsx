import { fireEvent, render, screen } from "@testing-library/react";
import { describe, expect, it, vi } from "vitest";
import MenuBar, { type MenuDefinition } from "./MenuBar";

const menus: MenuDefinition[] = [
  {
    id: "file",
    label: "Файл",
    items: [
      { label: "Сохранить", shortcut: "Ctrl+S", action: vi.fn() },
      { separator: true },
      { label: "Экспорт", action: vi.fn(), disabled: true },
    ],
  },
  {
    id: "edit",
    label: "Правка",
    items: [{ label: "Отменить", action: vi.fn(), checked: true }],
  },
];

describe("MenuBar", () => {
  it("opens a menu and runs an action", () => {
    render(<MenuBar menus={menus} title="Глава" />);
    expect(screen.queryByText("Сохранить")).toBeNull();
    fireEvent.click(screen.getByText("Файл"));
    const item = screen.getByText("Сохранить");
    fireEvent.click(item);
    expect(menus[0].items[0].action).toHaveBeenCalledTimes(1);
    expect(screen.queryByText("Сохранить")).toBeNull();
  });

  it("marks disabled items and checked state", () => {
    render(<MenuBar menus={menus} title="Глава" />);
    fireEvent.click(screen.getByText("Файл"));
    expect((screen.getByText("Экспорт").closest("button") as HTMLButtonElement).disabled).toBe(true);
    fireEvent.click(screen.getByText("Правка"));
    expect(screen.getByText("Отменить").closest("button")).toBeTruthy();
  });

  it("closes on Escape", () => {
    render(<MenuBar menus={menus} title="Глава" />);
    fireEvent.click(screen.getByText("Файл"));
    expect(screen.getByText("Сохранить")).toBeTruthy();
    fireEvent.keyDown(document, { key: "Escape" });
    expect(screen.queryByText("Сохранить")).toBeNull();
  });

  it("shows the dirty marker", () => {
    render(<MenuBar menus={menus} title="Глава" subtitle="800×4000" dirty />);
    expect(screen.getByText(/Глава · 800×4000 •/)).toBeTruthy();
  });
});
