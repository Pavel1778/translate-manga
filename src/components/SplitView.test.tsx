import { fireEvent, render, screen } from "@testing-library/react";
import { beforeEach, describe, expect, it, vi } from "vitest";
import type { DocInfo } from "../types";
import SplitView from "./SplitView";

vi.mock("./ViewportPane", () => ({
  default: ({
    viewport,
    onViewportChange,
    testId,
    layers,
    regions,
  }: {
    viewport: { x: number; y: number; zoom: number };
    onViewportChange: (next: { x: number; y: number; zoom: number }) => void;
    testId?: string;
    layers: string[];
    regions?: unknown[];
  }) => (
    <div
      data-testid={testId}
      data-zoom={viewport.zoom}
      data-x={viewport.x}
      data-y={viewport.y}
      data-layers={layers.join(",")}
      data-regions={regions?.length ?? 0}
    >
      <button
        onClick={() =>
          onViewportChange({ ...viewport, zoom: viewport.zoom * 2, x: viewport.x + 10 })
        }
      >
        zoom-{testId}
      </button>
    </div>
  ),
}));

const doc: DocInfo = {
  width: 800,
  height: 4000,
  rev: 0,
  title: "Глава 69",
  pages: 82,
  path: null,
};

const renderSplit = () =>
  render(
    <SplitView
      doc={doc}
      rev={0}
      items={[]}
      regions={[]}
      versions={[]}
      selectedIds={[]}
      onSelectIds={vi.fn()}
      onMoveItems={vi.fn()}
      onTransformItem={vi.fn()}
      onEditText={vi.fn()}
      pageY={null}
      onClose={vi.fn()}
    />
  );

const zoomOf = (id: string) =>
  Number(screen.getByTestId(id).getAttribute("data-zoom"));

describe("SplitView", () => {
  beforeEach(() => {
    localStorage.clear();
  });

  it("renders original and result panes with the right layers", () => {
    renderSplit();
    expect(screen.getByTestId("split-left").getAttribute("data-layers")).toBe("original");
    expect(screen.getByTestId("split-right").getAttribute("data-layers")).toBe("clean");
  });

  it("synchronizes zoom and pan by default", () => {
    renderSplit();
    const before = zoomOf("split-left");
    fireEvent.click(screen.getByText("zoom-split-right"));
    expect(zoomOf("split-left")).toBeCloseTo(before * 2);
    expect(screen.getByTestId("split-left").getAttribute("data-x")).toBe("30");
  });

  it("allows independent zoom when synchronization is disabled", () => {
    renderSplit();
    fireEvent.click(screen.getByTitle("Синхронный зум"));
    const before = zoomOf("split-left");
    fireEvent.click(screen.getByText("zoom-split-right"));
    expect(zoomOf("split-left")).toBeCloseTo(before);
  });

  it("persists sync preferences", () => {
    renderSplit();
    fireEvent.click(screen.getByTitle("Синхронное панорамирование"));
    expect(JSON.parse(localStorage.getItem("zps-split-sync") ?? "{}").pan).toBe(false);
  });

  it("closes from the toolbar", () => {
    const onClose = vi.fn();
    render(
      <SplitView
        doc={doc}
        rev={0}
        items={[]}
        regions={[]}
        versions={[]}
        selectedIds={[]}
        onSelectIds={vi.fn()}
        onMoveItems={vi.fn()}
        onTransformItem={vi.fn()}
        onEditText={vi.fn()}
        pageY={null}
        onClose={onClose}
      />
    );
    fireEvent.click(screen.getByTitle("Закрыть Split View"));
    expect(onClose).toHaveBeenCalled();
  });
});
