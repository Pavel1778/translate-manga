import { fireEvent, render, screen } from "@testing-library/react";
import { describe, expect, it, vi } from "vitest";
import ExportPanel, { type ExportSettings } from "./ExportPanel";

const settings: ExportSettings = {
  directory: "/tmp/out",
  maxHeight: 4000,
  quality: 92,
  zip: false,
  format: "zip",
  scale: 1,
  scope: "chapter",
  pageFrom: 1,
  pageTo: 1,
};

describe("ExportPanel", () => {
  it("accepts a typed directory and exports without the native chooser", () => {
    const setSettings = vi.fn();
    const onExport = vi.fn();
    render(
      <ExportPanel
        settings={{ ...settings, directory: "" }}
        setSettings={setSettings}
        onChooseDirectory={vi.fn()}
        onExport={onExport}
        busy={false}
        pageCount={20}
        activePage={0}
      />
    );
    fireEvent.change(screen.getByPlaceholderText("Выберите папку…"), {
      target: { value: "/tmp/gui-export" },
    });
    expect(setSettings).toHaveBeenCalledWith({ ...settings, directory: "/tmp/gui-export" });
    fireEvent.click(screen.getByText("Экспортировать главу"));
    expect(onExport).toHaveBeenCalledTimes(1);
  });

  it("switches between chapter and current page scopes", () => {
    const setSettings = vi.fn();
    render(
      <ExportPanel
        settings={settings}
        setSettings={setSettings}
        onChooseDirectory={vi.fn()}
        onExport={vi.fn()}
        busy={false}
        pageCount={82}
        activePage={7}
      />
    );
    fireEvent.change(screen.getByDisplayValue("Вся глава лентой (82 стр.)"), {
      target: { value: "page" },
    });
    expect(setSettings).toHaveBeenCalledWith({ ...settings, scope: "page" });
  });

  it("labels the action for a single page", () => {
    render(
      <ExportPanel
        settings={{ ...settings, scope: "page" }}
        setSettings={vi.fn()}
        onChooseDirectory={vi.fn()}
        onExport={vi.fn()}
        busy={false}
        pageCount={82}
        activePage={7}
      />
    );
    expect(screen.getByText("Экспортировать страницу 8")).toBeTruthy();
  });

  it("shows a page range and labels the action", () => {
    render(
      <ExportPanel
        settings={{ ...settings, scope: "range", pageFrom: 5, pageTo: 12 }}
        setSettings={vi.fn()}
        onChooseDirectory={vi.fn()}
        onExport={vi.fn()}
        busy={false}
        pageCount={82}
        activePage={7}
      />
    );
    expect(screen.getByDisplayValue("5")).toBeTruthy();
    expect(screen.getByDisplayValue("12")).toBeTruthy();
    expect(screen.getByText("Экспортировать страницы 5–12")).toBeTruthy();
  });

  it("hides the scale control for PSD and explains raster layers", () => {
    render(
      <ExportPanel
        settings={{ ...settings, format: "psd" }}
        setSettings={vi.fn()}
        onChooseDirectory={vi.fn()}
        onExport={vi.fn()}
        busy={false}
        pageCount={82}
        activePage={7}
      />
    );
    expect(screen.queryByText("Масштаб, %")).toBeNull();
    expect(screen.getByText(/PSD сохраняется по страницам/)).toBeTruthy();
  });

  it("disables page scope when the document has no pages", () => {
    render(
      <ExportPanel
        settings={settings}
        setSettings={vi.fn()}
        onChooseDirectory={vi.fn()}
        onExport={vi.fn()}
        busy={false}
        pageCount={0}
        activePage={0}
      />
    );
    const option = screen.getByText("Текущая страница (1)") as HTMLOptionElement;
    expect(option.disabled).toBe(true);
  });
});
