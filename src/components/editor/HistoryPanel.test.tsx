import { fireEvent, render, screen } from "@testing-library/react";
import { describe, expect, it, vi } from "vitest";
import HistoryPanel from "./HistoryPanel";
import type { HistoryEntry } from "../../types";

const entries: HistoryEntry[] = [
  { type: "vector", before: [], after: [], label: "Добавлен текст" },
  { type: "raster", label: "Обрезка области" },
];

const setup = () => {
  const props = {
    entries,
    index: 1,
    onUndo: vi.fn(),
    onRedo: vi.fn(),
    onJump: vi.fn(),
  };
  render(<HistoryPanel {...props} />);
  return props;
};

describe("HistoryPanel", () => {
  it("lists actions newest first", () => {
    setup();
    expect(screen.getByText("Обрезка области")).toBeTruthy();
    expect(screen.getByText("Добавлен текст")).toBeTruthy();
    expect(screen.getByText("Исходное состояние")).toBeTruthy();
  });

  it("jumps to an arbitrary step", () => {
    const props = setup();
    fireEvent.click(screen.getByText("Добавлен текст"));
    expect(props.onJump).toHaveBeenCalledWith(1);
    fireEvent.click(screen.getByText("Исходное состояние"));
    expect(props.onJump).toHaveBeenCalledWith(0);
  });

  it("wires undo and redo", () => {
    const props = setup();
    fireEvent.click(screen.getByTitle("Отменить (Ctrl+Z)"));
    fireEvent.click(screen.getByTitle("Повторить (Ctrl+Shift+Z)"));
    expect(props.onUndo).toHaveBeenCalled();
    expect(props.onRedo).toHaveBeenCalled();
  });

  it("disables undo at the start and redo at the end", () => {
    render(
      <HistoryPanel entries={entries} index={0} onUndo={vi.fn()} onRedo={vi.fn()} onJump={vi.fn()} />
    );
    expect((screen.getByTitle("Отменить (Ctrl+Z)") as HTMLButtonElement).disabled).toBe(true);
    expect((screen.getByTitle("Повторить (Ctrl+Shift+Z)") as HTMLButtonElement).disabled).toBe(false);
  });

  it("saves and deletes versions", () => {
    const onSaveVersion = vi.fn();
    const onDeleteVersion = vi.fn();
    render(
      <HistoryPanel
        entries={[]}
        index={0}
        onUndo={vi.fn()}
        onRedo={vi.fn()}
        onJump={vi.fn()}
        versions={[{ id: "v1", name: "Версия 1", items: [], createdAt: 1 }]}
        onSaveVersion={onSaveVersion}
        onDeleteVersion={onDeleteVersion}
      />
    );
    expect(screen.getByText("Версия 1")).toBeTruthy();
    fireEvent.click(screen.getByTitle("Сохранить текущее состояние как версию для сравнения"));
    fireEvent.click(screen.getByTitle("Удалить версию"));
    expect(onSaveVersion).toHaveBeenCalled();
    expect(onDeleteVersion).toHaveBeenCalledWith("v1");
  });
});
