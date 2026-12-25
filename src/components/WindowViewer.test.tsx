import { act, fireEvent, render, screen, waitFor } from "@testing-library/react";
import { beforeEach, describe, expect, it, vi } from "vitest";
import type { Mock } from "vitest";
import * as api from "../lib/api";
import type { WindowSnapshot } from "../lib/windowModel";
import type { Item } from "../types";
import WindowViewer, { readViewParams } from "./WindowViewer";

const listeners = vi.hoisted(
  () => ({}) as Record<string, (event: { payload: unknown }) => void>
);

vi.mock("../lib/api", () => ({
  getWindowSnapshot: vi.fn(),
  closeViewWindow: vi.fn(),
}));

vi.mock("@tauri-apps/api/event", () => ({
  listen: vi.fn(
    async (event: string, callback: (event: { payload: unknown }) => void) => {
      listeners[event] = callback;
      return () => {
        delete listeners[event];
      };
    }
  ),
  emit: vi.fn(async () => undefined),
}));

vi.mock("./ViewportPane", () => ({
  default: ({
    testId,
    layers,
    viewport,
    items,
    regions,
    onViewportChange,
  }: {
    testId?: string;
    layers: string[];
    viewport: { x: number; y: number; zoom: number };
    items: unknown[];
    regions?: unknown[];
    onViewportChange: (next: { x: number; y: number; zoom: number }) => void;
  }) => (
    <div
      data-testid={testId}
      data-layers={layers.join(",")}
      data-zoom={viewport.zoom}
      data-x={viewport.x}
      data-items={items.length}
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

const pages = [0, 1, 2].map((index) => ({
  index,
  name: `00${index + 1}.png`,
  path: `/tmp/00${index + 1}.png`,
  width: 800,
  height: 1200,
  y: index * 1200,
  format: "png",
  extension_mismatch: false,
}));

const snapshot: WindowSnapshot = {
  seq: 1,
  documentTitle: "Глава 69",
  documentPath: null,
  width: 800,
  height: 3600,
  pages,
  rev: 3,
  items: [],
  ocrRegions: [],
  translations: [],
  versions: [{ id: "v1", name: "Версия 1", items: [], createdAt: 1 }],
  layers: [{ id: "text", name: "Текст", visible: true, locked: false, opacity: 1 }],
  meta: {},
  updatedAt: 1,
};

const params = {
  id: "view-1",
  kind: "compare" as const,
  pageIndex: 1,
  title: "Глава 69 — Сравнение",
  documentTitle: "Глава 69",
  viewer: true as const,
};

const textItem: Item = {
  id: "t1",
  kind: "text",
  x: 0,
  y: 0,
  w: 100,
  h: 50,
  rotation: 0,
  text: "Привет",
  fontFamily: "DejaVu Sans",
  fontSize: 20,
  bold: false,
  italic: false,
  color: "#111111",
  strokeColor: "#ffffff",
  strokeWidth: 0,
  shadow: false,
  align: "center",
  lineSpacing: 1.2,
  bgColor: "#ffffff",
  bgAlpha: 0,
  layer: "text",
};

describe("readViewParams", () => {
  it("rejects missing, editor and malformed payloads", () => {
    expect(readViewParams(null)).toBeNull();
    expect(readViewParams({ viewer: false, kind: "compare" })).toBeNull();
    expect(readViewParams({ viewer: true, kind: "editor", id: "view-1" })).toBeNull();
    expect(readViewParams({ viewer: true, kind: "warp", id: "view-1" })).toBeNull();
    expect(readViewParams({ viewer: true, kind: "compare", id: "" })).toBeNull();
  });

  it("normalizes a valid payload", () => {
    expect(
      readViewParams({
        viewer: true,
        kind: "original",
        id: "view-2",
        pageIndex: -3,
      })
    ).toEqual({
      viewer: true,
      kind: "original",
      id: "view-2",
      pageIndex: 0,
      title: "Просмотр",
      documentTitle: "Документ",
    });
  });
});

describe("WindowViewer", () => {
  beforeEach(() => {
    localStorage.clear();
    vi.clearAllMocks();
    for (const key of Object.keys(listeners)) delete listeners[key];
    (api.getWindowSnapshot as Mock).mockResolvedValue(snapshot);
    (api.closeViewWindow as Mock).mockResolvedValue(undefined);
  });

  it("renders both comparison panes from the shared snapshot", async () => {
    render(<WindowViewer params={params} />);
    expect(await screen.findByTestId("viewer-left")).toBeTruthy();
    expect(screen.getByTestId("viewer-left").getAttribute("data-layers")).toBe("original");
    expect(screen.getByTestId("viewer-right").getAttribute("data-layers")).toBe("clean");
  });

  it("shows a waiting state until the editor publishes a snapshot", async () => {
    (api.getWindowSnapshot as Mock).mockResolvedValue(null);
    render(<WindowViewer params={params} />);
    expect(await screen.findByText(/Ожидание документа/)).toBeTruthy();
  });

  it("closes through the backend registry", async () => {
    render(<WindowViewer params={params} />);
    await screen.findByTestId("viewer-left");
    fireEvent.click(screen.getByTitle("Закрыть окно"));
    expect(api.closeViewWindow).toHaveBeenCalledWith("view-1");
  });

  it("switches layout and persists it", async () => {
    render(<WindowViewer params={params} />);
    await screen.findByTestId("viewer-left");
    fireEvent.click(screen.getByTitle("Расположить сверху и снизу"));
    expect(
      screen
        .getByTitle("Перетащите, чтобы изменить размер панелей")
        .getAttribute("aria-orientation")
    ).toBe("horizontal");
    expect(JSON.parse(localStorage.getItem("zps-viewer-layout") ?? "{}").layout).toBe(
      "vertical"
    );
  });

  it("toggles zoom synchronization independently", async () => {
    render(<WindowViewer params={params} />);
    await screen.findByTestId("viewer-left");
    fireEvent.click(screen.getByTitle("Синхронизация масштаба"));
    expect(JSON.parse(localStorage.getItem("zps-viewer-layout") ?? "{}").sync.zoom).toBe(
      false
    );
    fireEvent.click(screen.getByTitle("Синхронизация прокрутки"));
    expect(JSON.parse(localStorage.getItem("zps-viewer-layout") ?? "{}").sync.scroll).toBe(
      false
    );
  });

  it("mirrors zoom between panes while sync is on", async () => {
    render(<WindowViewer params={params} />);
    await screen.findByTestId("viewer-left");
    // Read both panes from the same render the click handler closes over. The
    // invariant is "the target mirrors the source", not "left doubles its old
    // value": a fit effect may re-render both panes between a pre-read and the
    // click, which made the old assertion timing-dependent.
    const leftBefore = Number(
      screen.getByTestId("viewer-left").getAttribute("data-zoom")
    );
    const rightBefore = Number(
      screen.getByTestId("viewer-right").getAttribute("data-zoom")
    );
    fireEvent.click(screen.getByText("zoom-viewer-right"));
    await waitFor(() => {
      const left = Number(
        screen.getByTestId("viewer-left").getAttribute("data-zoom")
      );
      const right = Number(
        screen.getByTestId("viewer-right").getAttribute("data-zoom")
      );
      expect(right).toBeCloseTo(rightBefore * 2);
      expect(left).toBeCloseTo(right);
      expect(left).toBeGreaterThan(0);
      expect(left).not.toBeCloseTo(leftBefore);
    });
  });
});

describe("WindowViewer snapshot ordering", () => {
  beforeEach(() => {
    localStorage.clear();
    vi.clearAllMocks();
    for (const key of Object.keys(listeners)) delete listeners[key];
    (api.closeViewWindow as Mock).mockResolvedValue(undefined);
  });

  it("ignores stale events and applies newer ones", async () => {
    (api.getWindowSnapshot as Mock).mockResolvedValue({
      ...snapshot,
      seq: 5,
      items: [textItem],
    });
    render(<WindowViewer params={params} />);
    await waitFor(() => {
      expect(screen.getByTestId("viewer-right").getAttribute("data-items")).toBe("1");
    });
    const listener = listeners["zps://window-snapshot"];
    expect(listener).toBeTruthy();
    await act(async () => {
      listener({ payload: { ...snapshot, seq: 4, items: [] } });
    });
    expect(screen.getByTestId("viewer-right").getAttribute("data-items")).toBe("1");
    await act(async () => {
      listener({ payload: { ...snapshot, seq: 6, items: [] } });
    });
    expect(screen.getByTestId("viewer-right").getAttribute("data-items")).toBe("0");
  });

  it("re-requests the snapshot on focus when the first one was missed", async () => {
    (api.getWindowSnapshot as Mock).mockResolvedValueOnce(null);
    render(<WindowViewer params={params} />);
    expect(await screen.findByText(/Ожидание документа/)).toBeTruthy();
    (api.getWindowSnapshot as Mock).mockResolvedValueOnce({
      ...snapshot,
      seq: 2,
      items: [textItem],
    });
    await act(async () => {
      window.dispatchEvent(new Event("focus"));
    });
    await waitFor(() => {
      expect(screen.getByTestId("viewer-right").getAttribute("data-items")).toBe("1");
    });
  });
});

describe("WindowViewer OCR snapshot", () => {
  beforeEach(() => {
    localStorage.clear();
    vi.clearAllMocks();
    for (const key of Object.keys(listeners)) delete listeners[key];
    (api.closeViewWindow as Mock).mockResolvedValue(undefined);
  });

  it("shows OCR regions from the shared snapshot", async () => {
    (api.getWindowSnapshot as Mock).mockResolvedValue({
      ...snapshot,
      seq: 3,
      ocrRegions: [
        {
          id: "r1",
          pageIndex: 0,
          x: 10,
          y: 10,
          w: 100,
          h: 40,
          text: "Привет",
          confidence: 90,
          language: "eng",
          order: 0,
        },
      ],
    });
    render(<WindowViewer params={params} />);
    await waitFor(() => {
      expect(screen.getByTestId("viewer-left").getAttribute("data-regions")).toBe("1");
    });
  });
});
