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
};

describe("ExportPanel", () => {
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
