import { fireEvent, render, screen, waitFor } from "@testing-library/react";
import { beforeEach, describe, expect, it, vi } from "vitest";
import type { DocInfo, PageInfo } from "../types";
import SplitView from "./SplitView";

vi.mock("./ViewportPane", () => ({
  default: ({
    viewport,
    onViewportChange,
    testId,
    layers,
    regions,
    onSelectRegion,
    fontScale,
    onMoveItems,
  }: {
    viewport: { x: number; y: number; zoom: number };
    onViewportChange: (next: { x: number; y: number; zoom: number }) => void;
    testId?: string;
    layers: string[];
    regions?: Array<{ id: string }>;
    onSelectRegion?: (region: { id: string } | null) => void;
    fontScale?: number;
    onMoveItems?: (...args: unknown[]) => void;
  }) => (
    <div
      data-testid={testId}
      data-zoom={viewport.zoom}
      data-x={viewport.x}
      data-y={viewport.y}
      data-layers={layers.join(",")}
      data-regions={regions?.length ?? 0}
      data-font-scale={fontScale ?? 1}
      data-editable={onMoveItems ? "1" : "0"}
    >
      <button
        onClick={() =>
          onViewportChange({ ...viewport, zoom: viewport.zoom * 2, x: viewport.x + 10 })
        }
      >
        zoom-{testId}
      </button>
      {regions?.map((region) => (
        <button key={region.id} onClick={() => onSelectRegion?.(region)}>
          region-{region.id}
        </button>
      ))}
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

// The mount effect fits the page to the pane (sets x=20); interacting before it
// settles makes the pan-sync assertions flaky in CI.
const waitForFit = async () => {
  await waitFor(() =>
    expect(Number(screen.getByTestId("split-left").getAttribute("data-x"))).toBe(20)
  );
};

describe("SplitView", () => {
  beforeEach(() => {
    localStorage.clear();
  });

  it("renders original and result panes with the right layers", () => {
    renderSplit();
    expect(screen.getByTestId("split-left").getAttribute("data-layers")).toBe("original");
    expect(screen.getByTestId("split-right").getAttribute("data-layers")).toBe("clean");
  });

  it("keeps the original pane read-only and the current pane editable", () => {
    renderSplit();
    expect(screen.getByTestId("split-left").getAttribute("data-editable")).toBe("0");
    expect(screen.getByTestId("split-right").getAttribute("data-editable")).toBe("1");
  });

  it("synchronizes zoom and pan by default", async () => {
    renderSplit();
    await waitForFit();
    const before = zoomOf("split-left");
    fireEvent.click(screen.getByText("zoom-split-right"));
    expect(zoomOf("split-left")).toBeCloseTo(before * 2);
    expect(screen.getByTestId("split-left").getAttribute("data-x")).toBe("30");
  });

  it("allows independent zoom when synchronization is disabled", async () => {
    renderSplit();
    await waitForFit();
    fireEvent.click(screen.getByTitle("Синхронный зум"));
    const before = zoomOf("split-left");
    fireEvent.click(screen.getByText("zoom-split-right"));
    expect(zoomOf("split-left")).toBeCloseTo(before);
  });

  it("keeps the same world point aligned when only pan is synchronised", async () => {
    renderSplit();
    await waitForFit();
    const leftZoom = zoomOf("split-left");
    fireEvent.click(screen.getByTitle("Синхронный зум"));
    fireEvent.click(screen.getByText("zoom-split-right"));
    // The pan is mirrored as right.x * (left.zoom / right.zoom). Assert that
    // invariant from the current values so a late render cannot make the test
    // depend on when the fit effect settled.
    await waitFor(() => {
      const lz = zoomOf("split-left");
      const rz = zoomOf("split-right");
      const lx = Number(screen.getByTestId("split-left").getAttribute("data-x"));
      const rx = Number(screen.getByTestId("split-right").getAttribute("data-x"));
      expect(lz).toBeCloseTo(leftZoom);
      expect(lx).toBeCloseTo(rx * (lz / rz));
    });
  });

  it("creates a text object from the selected OCR region", () => {
    const onCreateTextFromRegion = vi.fn();
    render(
      <SplitView
        doc={doc}
        rev={0}
        items={[]}
        regions={[{ id: "r1", pageIndex: 0, x: 0, y: 0, w: 10, h: 10, text: "你好", confidence: 90, language: "chi_sim", order: 0 }]}
        versions={[]}
        selectedIds={[]}
        onSelectIds={vi.fn()}
        onMoveItems={vi.fn()}
        onTransformItem={vi.fn()}
        onEditText={vi.fn()}
        onCreateTextFromRegion={onCreateTextFromRegion}
        pageY={null}
        onClose={vi.fn()}
      />
    );
    fireEvent.click(screen.getByText("region-r1"));
    fireEvent.click(screen.getByText("В текст"));
    expect(onCreateTextFromRegion).toHaveBeenCalledWith(expect.objectContaining({ id: "r1" }));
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

  it("shows a phone-sized mobile pane with enlarged text", () => {
    renderSplit();
    expect(screen.queryByTestId("split-mobile")).toBeNull();
    fireEvent.click(screen.getByTitle("Мобильная версия рядом"));
    const mobile = screen.getByTestId("split-mobile");
    expect(mobile.getAttribute("data-layers")).toBe("clean");
    expect(Number(mobile.getAttribute("data-font-scale"))).toBeGreaterThan(1);
    expect(JSON.parse(localStorage.getItem("zps-split-layout") ?? "{}").mobile).toBe(true);
  });

  it("resizes the panes with the divider", () => {
    const { container } = renderSplit();
    const separator = screen.getByTitle("Перетащите, чтобы изменить ширину панелей");
    const root = container.firstElementChild as HTMLElement;
    vi.spyOn(root, "getBoundingClientRect").mockReturnValue({
      left: 0,
      top: 0,
      width: 1000,
      height: 600,
      right: 1000,
      bottom: 600,
      x: 0,
      y: 0,
      toJSON: () => ({}),
    } as DOMRect);
    fireEvent.pointerDown(separator, { pointerId: 1, clientX: 500 });
    fireEvent.pointerMove(separator, { pointerId: 1, clientX: 700 });
    fireEvent.pointerUp(separator, { pointerId: 1, clientX: 700 });
    const left = screen.getByTestId("split-left").closest("section") as HTMLElement;
    expect(left.style.flexBasis).toBe("70%");
    expect(JSON.parse(localStorage.getItem("zps-split-layout") ?? "{}").ratio).toBe(70);
  });

  it("switches the left pane to the cleaned layer for translated versions", () => {
    renderSplit();
    fireEvent.change(screen.getByTitle("Что показывать в левой панели"), {
      target: { value: "current" },
    });
    expect(screen.getByTestId("split-left").getAttribute("data-layers")).toBe("clean");
  });
});

const pages: PageInfo[] = [0, 1, 2].map((index) => ({
  index,
  name: `00${index + 1}.png`,
  path: `/tmp/00${index + 1}.png`,
  width: 800,
  height: 1200,
  y: index * 1200,
  format: "png",
  extension_mismatch: false,
}));

const renderWithPages = () =>
  render(
    <SplitView
      doc={doc}
      rev={0}
      items={[]}
      regions={[]}
      versions={[]}
      selectedIds={[]}
      pages={pages}
      onSelectIds={vi.fn()}
      onMoveItems={vi.fn()}
      onTransformItem={vi.fn()}
      onEditText={vi.fn()}
      pageY={null}
      onClose={vi.fn()}
    />
  );

describe("SplitView layout and page sync", () => {
  beforeEach(() => {
    localStorage.clear();
  });

  it("switches between side-by-side and stacked layouts", () => {
    const { container } = renderWithPages();
    expect(
      screen.getByTitle("Перетащите, чтобы изменить ширину панелей").getAttribute("aria-orientation")
    ).toBe("vertical");
    fireEvent.click(screen.getByTitle("Расположить сверху и снизу"));
    expect(
      screen.getByTitle("Перетащите, чтобы изменить ширину панелей").getAttribute("aria-orientation")
    ).toBe("horizontal");
    expect(JSON.parse(localStorage.getItem("zps-split-layout") ?? "{}").layout).toBe(
      "vertical"
    );
    expect(container.querySelector(".flex-col")).toBeTruthy();
  });

  it("swaps sources and hides a pane without losing the other one", () => {
    renderWithPages();
    const left = screen.getByTitle("Что показывать в левой панели") as HTMLSelectElement;
    const right = screen.getByTitle("Что показывать в правой панели") as HTMLSelectElement;
    fireEvent.change(left, { target: { value: "current" } });
    fireEvent.change(right, { target: { value: "original" } });
    fireEvent.click(screen.getByTitle("Поменять панели местами"));
    expect(
      (screen.getByTitle("Что показывать в левой панели") as HTMLSelectElement).value
    ).toBe("original");
    expect(
      (screen.getByTitle("Что показывать в правой панели") as HTMLSelectElement).value
    ).toBe("current");

    fireEvent.click(screen.getByTitle("Скрыть левую панель"));
    expect(screen.queryByTestId("split-left")).toBeNull();
    expect(screen.getByTestId("split-right")).toBeTruthy();
    fireEvent.click(screen.getByTitle("Показать левую панель"));
    expect(screen.getByTestId("split-left")).toBeTruthy();
  });

  it("syncs pages by default and allows independent pages", () => {
    renderWithPages();
    const leftPage = screen.getByTitle("Страница левой панели") as HTMLSelectElement;
    const rightPage = screen.getByTitle("Страница правой панели") as HTMLSelectElement;
    fireEvent.change(leftPage, { target: { value: "2" } });
    expect((screen.getByTitle("Страница правой панели") as HTMLSelectElement).value).toBe(
      "2"
    );

    fireEvent.click(screen.getByTitle("Синхронизация страниц"));
    expect(JSON.parse(localStorage.getItem("zps-split-sync") ?? "{}").page).toBe(false);
    fireEvent.change(screen.getByTitle("Страница левой панели"), {
      target: { value: "1" },
    });
    expect((screen.getByTitle("Страница правой панели") as HTMLSelectElement).value).toBe(
      "2"
    );
  });

  it("resets the layout to defaults", () => {
    renderWithPages();
    fireEvent.click(screen.getByTitle("Расположить сверху и снизу"));
    fireEvent.click(screen.getByTitle("Сбросить компоновку"));
    expect(JSON.parse(localStorage.getItem("zps-split-layout") ?? "{}").layout).toBe(
      "horizontal"
    );
    expect(
      screen.getByTitle("Перетащите, чтобы изменить ширину панелей").getAttribute("aria-orientation")
    ).toBe("vertical");
  });
});
