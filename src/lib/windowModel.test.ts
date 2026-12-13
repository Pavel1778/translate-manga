import { describe, expect, it } from "vitest";
import {
  LAST_WORKSPACE_KEY,
  MAX_WINDOWS,
  MAX_WORKSPACES,
  WORKSPACES_KEY,
  captureWorkspace,
  clampPageIndex,
  defaultWorkspaceView,
  deleteWorkspace,
  isNewerSnapshot,
  loadLastWorkspaceId,
  loadWorkspaces,
  nextWindowLabel,
  normalizeWindows,
  pickRestoreOffer,
  planWorkspaceRestore,
  removeWindow,
  sanitizeWindowDescriptor,
  sanitizeWorkspace,
  saveLastWorkspaceId,
  saveWorkspaces,
  shortenTitle,
  upsertWindow,
  upsertWorkspace,
  windowTitle,
  type WindowDescriptor,
  type WindowSnapshot,
} from "./windowModel";

class MemoryStorage implements Storage {
  private data = new Map<string, string>();
  get length() {
    return this.data.size;
  }
  clear() {
    this.data.clear();
  }
  getItem(key: string) {
    return this.data.get(key) ?? null;
  }
  key(index: number) {
    return Array.from(this.data.keys())[index] ?? null;
  }
  removeItem(key: string) {
    this.data.delete(key);
  }
  setItem(key: string, value: string) {
    this.data.set(key, value);
  }
}

const descriptor = (patch: Partial<WindowDescriptor> = {}): WindowDescriptor => ({
  id: "view-1",
  kind: "original",
  pageIndex: 3,
  documentTitle: "Глава 69",
  title: "Глава 69 — Оригинал",
  width: 1100,
  height: 900,
  createdAt: 1,
  ...patch,
});

describe("window model", () => {
  it("shortens long document names without breaking words awkwardly", () => {
    expect(shortenTitle("  Глава   69  ")).toBe("Глава 69");
    expect(shortenTitle("Очень длинное название главы манги", 10)).toBe("Очень дли…");
    expect(shortenTitle("")).toBe("Без названия");
  });

  it("builds descriptive titles for every window kind", () => {
    expect(windowTitle("Глава 69", "editor")).toBe("Глава 69 — Редактор");
    expect(windowTitle("Глава 69", "original")).toBe("Глава 69 — Оригинал");
    expect(windowTitle("Глава 69", "translation")).toBe("Глава 69 — Перевод");
    expect(windowTitle("Глава 69", "compare")).toBe("Глава 69 — Сравнение");
    expect(windowTitle("Глава 69", "page", 4)).toBe("Глава 69 — Страница 5");
  });

  it("generates the next free view label", () => {
    expect(nextWindowLabel([])).toBe("view-1");
    expect(nextWindowLabel([{ id: "view-1" }, { id: "view-7" }])).toBe("view-8");
    expect(nextWindowLabel([{ id: "other" }])).toBe("view-1");
  });

  it("rejects malformed descriptors and clamps geometry", () => {
    expect(sanitizeWindowDescriptor(null)).toBeNull();
    expect(sanitizeWindowDescriptor({ id: "", kind: "editor" })).toBeNull();
    expect(sanitizeWindowDescriptor({ id: "view-1", kind: "warp" })).toBeNull();
    const fixed = sanitizeWindowDescriptor({
      id: "view-2",
      kind: "page",
      pageIndex: -5,
      width: 50,
      height: 99999,
      documentTitle: "  Глава 1 ",
    });
    expect(fixed).toMatchObject({
      id: "view-2",
      kind: "page",
      pageIndex: 0,
      width: 320,
      height: 4000,
      documentTitle: "Глава 1",
      title: "Глава 1 — Страница 1",
    });
  });

  it("normalizes duplicates, caps the list and keeps order", () => {
    const windows = normalizeWindows([
      descriptor({ id: "view-2", createdAt: 2 }),
      descriptor({ id: "view-1", createdAt: 1 }),
      descriptor({ id: "view-2", createdAt: 9 }),
      { id: "broken" },
    ]);
    expect(windows.map((window) => window.id)).toEqual(["view-1", "view-2"]);
    const many = normalizeWindows(
      Array.from({ length: MAX_WINDOWS + 5 }, (_, index) =>
        descriptor({ id: `view-${index + 1}`, createdAt: index })
      )
    );
    expect(many).toHaveLength(MAX_WINDOWS);
  });

  it("upserts and removes windows by id", () => {
    const first = descriptor();
    const updated = descriptor({ title: "Новое имя" });
    expect(upsertWindow([first], updated)).toHaveLength(1);
    expect(upsertWindow([first], updated)[0].title).toBe("Новое имя");
    expect(upsertWindow([first], descriptor({ id: "view-2" }))).toHaveLength(2);
    expect(removeWindow([first], "view-1")).toHaveLength(0);
  });

  it("captures a workspace and copies window layout", () => {
    const windows = [
      descriptor({ id: "view-1" }),
      descriptor({ id: "view-2", kind: "translation", pageIndex: 5 }),
    ];
    const workspace = captureWorkspace(
      "  Глава 69  ",
      "Глава 69",
      "/tmp/ch69",
      windows,
      { ...defaultWorkspaceView(), splitLayout: "vertical", splitRatio: 65 },
      "ws-1"
    );
    expect(workspace.name).toBe("Глава 69");
    expect(workspace.windows).toHaveLength(2);
    expect(workspace.windows[1]).toMatchObject({ kind: "translation", pageIndex: 5 });
    expect(workspace.view.splitLayout).toBe("vertical");
    expect(workspace.view.splitRatio).toBe(65);
    const open = captureWorkspace(
      "Глава 69",
      "Глава 69",
      null,
      windows,
      { ...defaultWorkspaceView(), splitOpen: true },
      "ws-open"
    );
    expect(open.view.splitOpen).toBe(true);
  });

  it("sanitizes malformed workspaces", () => {
    expect(sanitizeWorkspace(null)).toBeNull();
    expect(sanitizeWorkspace({ id: "x" })).toBeNull();
    const fixed = sanitizeWorkspace({
      id: "ws-1",
      name: "  ",
      windows: [{ kind: "compare" }, { kind: "nope" }],
      view: { splitRatio: 500, splitLayout: "diagonal" },
    });
    expect(fixed).toBeNull();
    const valid = sanitizeWorkspace({
      id: "ws-1",
      name: "Глава",
      windows: [{ kind: "compare", pageIndex: 2, width: 10, height: 99999 }],
      view: { splitRatio: 500, splitLayout: "diagonal" },
    });
    expect(valid?.windows[0]).toMatchObject({ kind: "compare", width: 320, height: 4000 });
    expect(valid?.view.splitRatio).toBe(80);
    expect(valid?.view.splitLayout).toBe("horizontal");
    const noEditor = sanitizeWorkspace({
      id: "ws-2",
      name: "Только просмотр",
      windows: [{ kind: "editor" }, { kind: "page", pageIndex: 1 }],
    });
    expect(noEditor?.windows.map((entry) => entry.kind)).toEqual(["page"]);
  });

  it("round-trips workspaces and survives corrupt storage", () => {
    const storage = new MemoryStorage();
    const workspace = captureWorkspace(
      "Глава 69",
      "Глава 69",
      null,
      [descriptor()],
      defaultWorkspaceView(),
      "ws-1"
    );
    saveWorkspaces([workspace], storage);
    expect(loadWorkspaces(storage)).toHaveLength(1);
    expect(loadWorkspaces(storage)[0].name).toBe("Глава 69");

    storage.setItem(WORKSPACES_KEY, "{broken");
    expect(loadWorkspaces(storage)).toEqual([]);
    storage.setItem(WORKSPACES_KEY, JSON.stringify([{ id: "x" }]));
    expect(loadWorkspaces(storage)).toEqual([]);
  });

  it("caps stored workspaces and supports delete/upsert", () => {
    const list = Array.from({ length: MAX_WORKSPACES + 3 }, (_, index) =>
      captureWorkspace(`W${index}`, "Глава", null, [], defaultWorkspaceView(), `ws-${index}`)
    );
    const storage = new MemoryStorage();
    saveWorkspaces(list, storage);
    expect(loadWorkspaces(storage)).toHaveLength(MAX_WORKSPACES);
    expect(deleteWorkspace(list, "ws-0")).toHaveLength(list.length - 1);
    expect(upsertWorkspace([list[0]], { ...list[0], name: "Новое" })[0].name).toBe(
      "Новое"
    );
  });

  it("plans restore only onto the matching document", () => {
    const workspace = captureWorkspace(
      "Глава 69",
      "Глава 69",
      "/tmp/ch69",
      [descriptor()],
      defaultWorkspaceView(),
      "ws-1"
    );
    const match = planWorkspaceRestore(workspace, "Глава 69", "/tmp/ch69");
    expect(match.canRestore).toBe(true);
    expect(match.windows).toHaveLength(1);
    expect(match.windows[0].id).toBe("view-1");

    const byTitle = planWorkspaceRestore(workspace, "Глава 69", null);
    expect(byTitle.canRestore).toBe(true);

    const missing = planWorkspaceRestore(workspace, "Глава 70", "/tmp/ch70");
    expect(missing.canRestore).toBe(false);
    expect(missing.reason).toContain("не открыт");
    expect(missing.windows).toHaveLength(0);
  });

  it("restores workspaces without a document onto any open document", () => {
    const workspace = captureWorkspace(
      "Шаблон",
      "",
      null,
      [descriptor({ kind: "compare" })],
      defaultWorkspaceView(),
      "ws-2"
    );
    const plan = planWorkspaceRestore(workspace, "Глава 70", "/tmp/ch70");
    expect(plan.canRestore).toBe(true);
    expect(plan.windows[0].kind).toBe("compare");
  });
});

describe("window geometry and snapshot ordering", () => {
  it("keeps finite geometry and rejects malformed coordinates", () => {
    const fixed = sanitizeWindowDescriptor({
      id: "view-3",
      kind: "page",
      x: -120.6,
      y: 40.2,
      width: 900,
      height: 700,
      maximized: true,
    });
    expect(fixed).toMatchObject({ x: -121, y: 40, maximized: true });
    const bad = sanitizeWindowDescriptor({ id: "view-4", kind: "page", x: "left", y: null });
    expect(bad?.x).toBeUndefined();
    expect(bad?.y).toBeUndefined();
  });

  it("copies geometry into a workspace and restores it", () => {
    const workspace = captureWorkspace(
      "Глава",
      "Глава",
      null,
      [descriptor({ id: "view-1", x: 100, y: 200, maximized: true })],
      defaultWorkspaceView(),
      "ws-geo"
    );
    expect(workspace.windows[0]).toMatchObject({ x: 100, y: 200, maximized: true });
    const plan = planWorkspaceRestore(workspace, "Глава", null);
    expect(plan.windows[0]).toMatchObject({ x: 100, y: 200, maximized: true });
  });

  it("orders snapshots by sequence and falls back to time", () => {
    const base = { updatedAt: 10, seq: 2 } as WindowSnapshot;
    expect(isNewerSnapshot(null, base)).toBe(true);
    expect(isNewerSnapshot(base, { ...base, seq: 1 })).toBe(false);
    expect(isNewerSnapshot(base, { ...base, seq: 3 })).toBe(true);
    expect(isNewerSnapshot(base, { ...base, seq: 2 })).toBe(false);
    const legacy = { ...base, seq: 0 };
    expect(isNewerSnapshot(legacy, { ...legacy, updatedAt: 11 })).toBe(true);
    expect(isNewerSnapshot(legacy, { ...legacy, updatedAt: 9 })).toBe(false);
  });

  it("clamps workspace pages to the current document", () => {
    expect(clampPageIndex(5, 3)).toBe(2);
    expect(clampPageIndex(-4, 3)).toBe(0);
    expect(clampPageIndex(Number.NaN, 3)).toBe(0);
    expect(clampPageIndex(1, 0)).toBe(0);
  });

  it("persists and clears the last workspace id", () => {
    const storage = new MemoryStorage();
    saveLastWorkspaceId("ws-1", storage);
    expect(loadLastWorkspaceId(storage)).toBe("ws-1");
    saveLastWorkspaceId(null, storage);
    expect(loadLastWorkspaceId(storage)).toBeNull();
    storage.setItem(LAST_WORKSPACE_KEY, "   ");
    expect(loadLastWorkspaceId(storage)).toBeNull();
  });

  it("offers only an existing last workspace", () => {
    const workspace = captureWorkspace(
      "Глава",
      "Глава",
      null,
      [],
      defaultWorkspaceView(),
      "ws-offer"
    );
    expect(pickRestoreOffer([workspace], "ws-offer")?.id).toBe("ws-offer");
    expect(pickRestoreOffer([workspace], "missing")).toBeNull();
    expect(pickRestoreOffer([workspace], null)).toBeNull();
  });
});
