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

describe("target language", () => {
  it("defaults to Russian", () => {
    expect(defaultSettings().targetLanguage).toBe("ru");
  });

  it("keeps a valid target language", () => {
    expect(migrateSettings({ targetLanguage: "en" }).targetLanguage).toBe("en");
  });

  it("falls back to Russian for unknown codes", () => {
    expect(migrateSettings({ targetLanguage: "xx" }).targetLanguage).toBe("ru");
    expect(migrateSettings({ targetLanguage: 42 }).targetLanguage).toBe("ru");
  });

  it("round-trips through storage", () => {
    const storage = memoryStorage();
    const settings = defaultSettings();
    settings.targetLanguage = "de";
    saveSettings(settings, storage);
    expect(loadSettings(storage).targetLanguage).toBe("de");
  });
});

describe("translation context and profiles", () => {
  it("defaults to medium context and no profile", () => {
    const settings = defaultSettings();
    expect(settings.contextLevel).toBe("medium");
    expect(settings.aiInstructions).toBe("");
    expect(settings.activeProfileId).toBeNull();
  });

  it("keeps valid context levels and rejects unknown ones", () => {
    expect(migrateSettings({ contextLevel: "high" }).contextLevel).toBe("high");
    expect(migrateSettings({ contextLevel: "off" }).contextLevel).toBe("off");
    expect(migrateSettings({ contextLevel: "huge" }).contextLevel).toBe("medium");
    expect(migrateSettings({ contextLevel: 3 }).contextLevel).toBe("medium");
  });

  it("clamps AI instructions to 2000 characters", () => {
    const long = "я".repeat(2500);
    expect(migrateSettings({ aiInstructions: long }).aiInstructions).toHaveLength(2000);
    expect(migrateSettings({ aiInstructions: 42 }).aiInstructions).toBe("");
  });

  it("keeps a string profile id and drops empty or invalid values", () => {
    expect(migrateSettings({ activeProfileId: "p1" }).activeProfileId).toBe("p1");
    expect(migrateSettings({ activeProfileId: "" }).activeProfileId).toBeNull();
    expect(migrateSettings({ activeProfileId: 7 }).activeProfileId).toBeNull();
  });

  it("round-trips context and profile settings", () => {
    const storage = memoryStorage();
    const settings = defaultSettings();
    settings.contextLevel = "low";
    settings.aiInstructions = "Держи тон мрачным";
    settings.activeProfileId = "profile-1";
    saveSettings(settings, storage);
    const loaded = loadSettings(storage);
    expect(loaded.contextLevel).toBe("low");
    expect(loaded.aiInstructions).toBe("Держи тон мрачным");
    expect(loaded.activeProfileId).toBe("profile-1");
  });
});

describe("text presets", () => {
  it("restores built-in presets and keeps valid custom ones", () => {
    const migrated = migrateSettings({
      textPresets: [
        {
          id: "custom:my-style",
          name: "Мой стиль",
          style: { fontSize: 33, bold: true, color: "#ff0000" },
        },
        { id: "broken" },
        { id: "custom:my-style", name: "Дубль", style: { fontSize: 12 } },
      ],
    });
    const ids = migrated.textPresets.map((preset) => preset.id);
    expect(ids).toContain("builtin:dialog");
    expect(ids).toContain("custom:my-style");
    expect(ids.filter((id) => id === "custom:my-style")).toHaveLength(1);
    const custom = migrated.textPresets.find((preset) => preset.id === "custom:my-style");
    expect(custom?.name).toBe("Мой стиль");
    expect(custom?.style.fontSize).toBe(33);
    expect(custom?.style.align).toBe("center");
  });

  it("adds built-ins to legacy settings without presets", () => {
    const migrated = migrateSettings({ version: 2, tool: "text" });
    expect(migrated.textPresets.length).toBeGreaterThanOrEqual(5);
    expect(migrated.textPresets.every((preset) => preset.builtin)).toBe(true);
  });

  it("round-trips custom presets through storage", () => {
    const storage = memoryStorage();
    const settings = defaultSettings();
    settings.textPresets.push({
      id: "custom:round",
      name: "Круг",
      style: { ...settings.textStyle, bold: true },
    });
    saveSettings(settings, storage);
    const loaded = loadSettings(storage);
    expect(loaded.textPresets.find((preset) => preset.id === "custom:round")?.style.bold).toBe(true);
  });
});
