import { describe, expect, it } from "vitest";
import { SETTINGS_KEY, defaultSettings, loadSettings, migrateSettings, saveSettings } from "./settings";

const memoryStorage = () => {
  const data = new Map<string, string>();
  return {
    getItem: (key: string) => data.get(key) ?? null,
    setItem: (key: string, value: string) => void data.set(key, value),
    removeItem: (key: string) => void data.delete(key),
    clear: () => data.clear(),
    key: (index: number) => Array.from(data.keys())[index] ?? null,
    get length() {
      return data.size;
    },
  } as Storage;
};

describe("settings", () => {
  it("returns defaults when nothing is stored", () => {
    expect(loadSettings(memoryStorage())).toEqual(defaultSettings());
  });

  it("round-trips saved settings", () => {
    const storage = memoryStorage();
    const settings = defaultSettings();
    settings.tool = "crop";
    settings.brush.size = 44;
    settings.textStyle.letterSpacing = 3;
    settings.grid = { enabled: true, size: 48, snap: true };
    saveSettings(settings, storage);
    expect(loadSettings(storage)).toEqual(settings);
  });

  it("falls back to defaults on corrupted JSON", () => {
    const storage = memoryStorage();
    storage.setItem(SETTINGS_KEY, "{not json");
    expect(loadSettings(storage)).toEqual(defaultSettings());
  });

  it("clamps invalid numbers and keeps valid fields", () => {
    const migrated = migrateSettings({
      tool: "brush",
      brush: { size: 9999, hardness: -4 },
      textStyle: { fontSize: "huge", align: "justify" },
      grid: { enabled: true, size: 64 },
      theme: "light",
    });
    expect(migrated.tool).toBe("brush");
    expect(migrated.brush.size).toBe(300);
    expect(migrated.brush.hardness).toBe(0);
    expect(migrated.textStyle.fontSize).toBe(defaultSettings().textStyle.fontSize);
    expect(migrated.textStyle.align).toBe("center");
    expect(migrated.grid).toEqual({ enabled: true, size: 64, snap: false });
    expect(migrated.theme).toBe("light");
  });

  it("rejects unknown tools", () => {
    expect(migrateSettings({ tool: "warp" }).tool).toBe("select");
  });
});

describe("text direction persistence", () => {
  it("keeps vertical direction and rejects unknown values", () => {
    const vertical = migrateSettings({ textStyle: { direction: "vertical" } });
    expect(vertical.textStyle.direction).toBe("vertical");
    const fallback = migrateSettings({ textStyle: { direction: "diagonal" } });
    expect(fallback.textStyle.direction).toBe("horizontal");
  });
});

describe("panel tab persistence", () => {
  it("restores the right panel tab and rejects unknown tabs", () => {
    const storage = memoryStorage();
    const settings = defaultSettings();
    settings.panels.rightTab = "export";
    saveSettings(settings, storage);
    expect(loadSettings(storage).panels.rightTab).toBe("export");

    const fallback = migrateSettings({ panels: { rightTab: "warp" } });
    expect(fallback.panels.rightTab).toBe("warp");
  });
});
