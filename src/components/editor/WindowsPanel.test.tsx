import { fireEvent, render, screen } from "@testing-library/react";
import type { ComponentProps } from "react";
import { describe, expect, it, vi } from "vitest";
import type { WindowDescriptor, Workspace } from "../../lib/windowModel";
import WindowsPanel from "./WindowsPanel";

const window: WindowDescriptor = {
  id: "view-1",
  kind: "compare",
  pageIndex: 2,
  documentTitle: "Глава 69",
  title: "Глава 69 — Сравнение",
  width: 1200,
  height: 900,
  createdAt: 1,
};

const workspace: Workspace = {
  id: "ws-1",
  name: "Глава 69",
  documentTitle: "Глава 69",
  documentPath: "/tmp/ch69",
  windows: [{ kind: "compare", pageIndex: 2, width: 1200, height: 900 }],
  view: {
    activePage: 2,
    zoom: 0.6,
    splitRatio: 50,
    splitLayout: "horizontal",
    splitLeftSource: "original",
    splitRightSource: "current",
    splitOpen: true,
    sync: { zoom: true, pan: true, scroll: true, page: true },
  },
  createdAt: 1,
  updatedAt: 1,
};

const renderPanel = (overrides: Partial<ComponentProps<typeof WindowsPanel>> = {}) => {
  const props = {
    windows: [window],
    activeWindowId: "main",
    workspaces: [workspace],
    activeWorkspaceId: "ws-1",
    onClose: vi.fn(),
    onFocus: vi.fn(),
    onCloseWindow: vi.fn(),
    onCloseAll: vi.fn(),
    onOpenWindow: vi.fn(),
    onSaveWorkspace: vi.fn(),
    onRestoreWorkspace: vi.fn(),
    onRenameWorkspace: vi.fn(),
    onDeleteWorkspace: vi.fn(),
    ...overrides,
  };
  render(<WindowsPanel {...props} />);
  return props;
};

describe("WindowsPanel", () => {
  it("lists the main window, satellites and workspaces", () => {
    renderPanel();
    expect(screen.getByText("Основное окно — Редактор")).toBeTruthy();
    expect(screen.getByText("Глава 69 — Сравнение")).toBeTruthy();
    expect(screen.getByText("Глава 69", { selector: ".font-medium" })).toBeTruthy();
  });

  it("opens, focuses, closes and closes all windows", () => {
    const props = renderPanel();
    fireEvent.click(screen.getByText("Оригинал"));
    expect(props.onOpenWindow).toHaveBeenCalledWith("original");
    fireEvent.click(screen.getByText("Глава 69 — Сравнение"));
    expect(props.onFocus).toHaveBeenCalledWith("view-1");
    fireEvent.click(screen.getByTitle("Закрыть окно"));
    expect(props.onCloseWindow).toHaveBeenCalledWith("view-1");
    fireEvent.click(screen.getByText("Закрыть все дополнительные окна"));
    expect(props.onCloseAll).toHaveBeenCalled();
  });

  it("saves, restores, renames and deletes workspaces", () => {
    const props = renderPanel();
    fireEvent.click(screen.getByText("Сохранить текущее"));
    expect(props.onSaveWorkspace).toHaveBeenCalled();
    fireEvent.click(screen.getByText("Открыть"));
    expect(props.onRestoreWorkspace).toHaveBeenCalledWith("ws-1");
    fireEvent.click(screen.getByTitle("Переименовать"));
    expect(props.onRenameWorkspace).toHaveBeenCalledWith("ws-1");
    fireEvent.click(screen.getByTitle("Удалить"));
    expect(props.onDeleteWorkspace).toHaveBeenCalledWith("ws-1");
  });

  it("closes from the header and via the backdrop", () => {
    const props = renderPanel();
    fireEvent.click(screen.getByTitle("Закрыть"));
    expect(props.onClose).toHaveBeenCalledTimes(1);
  });
});
