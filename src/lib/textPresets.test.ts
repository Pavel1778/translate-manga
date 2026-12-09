import { describe, expect, it } from "vitest";
import {
  BASE_TEXT_STYLE,
  BUILTIN_TEXT_PRESETS,
  createTextPreset,
  mergeTextPresets,
  textStyleFromItem,
} from "./textPresets";

describe("text presets", () => {
  it("defaults new text to 40 pt", () => {
    // Regression for 1.3.1-04: a fresh install must create 40 pt text.
    expect(BASE_TEXT_STYLE.fontSize).toBe(40);
  });

  it("ships built-in presets with complete styles", () => {
    expect(BUILTIN_TEXT_PRESETS.length).toBeGreaterThanOrEqual(5);
    for (const preset of BUILTIN_TEXT_PRESETS) {
      expect(preset.builtin).toBe(true);
      expect(preset.style.fontFamily).toBe(BASE_TEXT_STYLE.fontFamily);
      expect(preset.style.fontSize).toBeGreaterThan(0);
    }
  });

  it("creates a custom preset with a trimmed name", () => {
    const preset = createTextPreset("  Мой стиль  ", BASE_TEXT_STYLE, "custom:x");
    expect(preset.id).toBe("custom:x");
    expect(preset.name).toBe("Мой стиль");
    expect(preset.builtin).toBeUndefined();
    expect(preset.style).not.toBe(BASE_TEXT_STYLE);
  });

  it("keeps valid custom presets and ignores duplicates", () => {
    const presets = mergeTextPresets([
      { id: "custom:a", name: "A", style: { fontSize: 30 } },
      { id: "custom:a", name: "Дубль", style: { fontSize: 10 } },
      { id: "builtin:dialog", name: "Перезапись", style: {} },
      { name: "без id", style: {} },
    ]);
    expect(presets.filter((preset) => preset.id === "custom:a")).toHaveLength(1);
    expect(presets.find((preset) => preset.id === "builtin:dialog")?.name).toBe(
      "Обычный диалог"
    );
  });

  it("extracts the effective style from a text item", () => {
    const style = textStyleFromItem({
      ...BASE_TEXT_STYLE,
      fontFamily: "Noto Sans",
      fontSize: 41,
      bold: true,
      color: "#ff0000",
      direction: "vertical",
    });
    expect(style.fontFamily).toBe("Noto Sans");
    expect(style.fontSize).toBe(41);
    expect(style.bold).toBe(true);
    expect(style.color).toBe("#ff0000");
    expect(style.direction).toBe("vertical");
  });
});
