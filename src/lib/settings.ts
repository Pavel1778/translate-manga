import type { BrushSettings, TextStyle, ThemeMode, Tool } from "../types";
import { isAiTargetCode } from "./mt";
import { DEFAULT_GRID, type GridSettings } from "./positioning";
import {
  BASE_TEXT_STYLE,
  BUILTIN_TEXT_PRESETS,
  clonePreset,
  mergeTextPresets,
  type TextPreset,
} from "./textPresets";
import { isContextLevel, type ContextLevel } from "./mangaProfiles";
import { sanitizeGradient } from "./gradient";

export const SETTINGS_KEY = "zps-app-settings";
export const SETTINGS_VERSION = 5;

export interface PanelSettings {
  rightTab: string;
  showPageStrip: boolean;
}

export interface AppSettings {
  version: number;
  tool: Tool;
  brush: BrushSettings;
  fillTolerance: number;
  textStyle: TextStyle;
  grid: GridSettings;
  panels: PanelSettings;
  theme: ThemeMode;
  textPresets: TextPreset[];
  /** Language the AI chapter translator produces (ISO code). */
  targetLanguage: string;
  /** Neighbouring dialogue passed to the AI translator. */
  contextLevel: ContextLevel;
  /** Extra translation instructions from the active manga profile. */
  aiInstructions: string;
  /** Last applied manga profile (profile data itself lives in localStorage). */
  activeProfileId: string | null;
}

export const DEFAULT_BRUSH: BrushSettings = {
  size: 28,
  hardness: 0.75,
  opacity: 1,
  color: "#ffffff",
  stampSize: 60,
  inpaintRadius: 5,
  inpaintMethod: "telea",
  smartMask: true,
  fillTolerance: 24,
};

export const DEFAULT_TEXT_STYLE: TextStyle = { ...BASE_TEXT_STYLE };

export const defaultSettings = (): AppSettings => ({
  version: SETTINGS_VERSION,
  tool: "select",
  brush: { ...DEFAULT_BRUSH },
  fillTolerance: 24,
  textStyle: { ...DEFAULT_TEXT_STYLE },
  grid: { ...DEFAULT_GRID },
  panels: { rightTab: "tools", showPageStrip: true },
  theme: "dark",
  textPresets: BUILTIN_TEXT_PRESETS.map(clonePreset),
  targetLanguage: "ru",
  contextLevel: "medium",
  aiInstructions: "",
  activeProfileId: null,
});

const isRecord = (value: unknown): value is Record<string, unknown> =>
  typeof value === "object" && value !== null && !Array.isArray(value);

const numberOr = (value: unknown, fallback: number, min: number, max: number) =>
  typeof value === "number" && Number.isFinite(value)
    ? Math.min(max, Math.max(min, value))
    : fallback;

const stringOr = (value: unknown, fallback: string) =>
  typeof value === "string" && value.length > 0 ? value : fallback;

const boolOr = (value: unknown, fallback: boolean) =>
  typeof value === "boolean" ? value : fallback;

const TOOLS: Tool[] = [
  "select", "pipette", "brush", "eraser", "stamp", "inpaint", "fill", "rect",
  "text", "shape-rect", "shape-round", "shape-ellipse", "line", "crop",
];

/** Merges unknown persisted data into a valid settings object. Never throws. */
export function migrateSettings(raw: unknown): AppSettings {
  const base = defaultSettings();
  if (!isRecord(raw)) return base;

  const brush = isRecord(raw.brush) ? raw.brush : {};
  const text = isRecord(raw.textStyle) ? raw.textStyle : {};
  const grid = isRecord(raw.grid) ? raw.grid : {};
  const panels = isRecord(raw.panels) ? raw.panels : {};
  const tool = TOOLS.includes(raw.tool as Tool) ? (raw.tool as Tool) : base.tool;
  const theme: ThemeMode =
    raw.theme === "light" || raw.theme === "system" || raw.theme === "dark"
      ? raw.theme
      : base.theme;

  return {
    version: SETTINGS_VERSION,
    tool,
    brush: {
      size: numberOr(brush.size, base.brush.size, 1, 300),
      hardness: numberOr(brush.hardness, base.brush.hardness, 0, 1),
      opacity: numberOr(brush.opacity, base.brush.opacity, 0, 1),
      color: stringOr(brush.color, base.brush.color),
      stampSize: numberOr(brush.stampSize, base.brush.stampSize, 4, 400),
      inpaintRadius: numberOr(brush.inpaintRadius, base.brush.inpaintRadius, 0, 50),
      inpaintMethod: brush.inpaintMethod === "ns" ? "ns" : "telea",
      smartMask: boolOr(brush.smartMask, base.brush.smartMask),
      fillTolerance: numberOr(brush.fillTolerance, base.brush.fillTolerance, 0, 255),
    },
    fillTolerance: numberOr(raw.fillTolerance, base.fillTolerance, 0, 255),
    textStyle: {
      fontFamily: stringOr(text.fontFamily, base.textStyle.fontFamily),
      fontSize: numberOr(text.fontSize, base.textStyle.fontSize, 4, 400),
      bold: boolOr(text.bold, base.textStyle.bold),
      italic: boolOr(text.italic, base.textStyle.italic),
      color: stringOr(text.color, base.textStyle.color),
      strokeColor: stringOr(text.strokeColor, base.textStyle.strokeColor),
      strokeWidth: numberOr(text.strokeWidth, base.textStyle.strokeWidth, 0, 40),
      shadow: boolOr(text.shadow, base.textStyle.shadow),
      align:
        text.align === "left" || text.align === "right" ? text.align : "center",
      lineSpacing: numberOr(text.lineSpacing, base.textStyle.lineSpacing, 0.6, 4),
      letterSpacing: numberOr(text.letterSpacing, 0, -10, 60),
      direction: text.direction === "vertical" ? "vertical" : "horizontal",
      bgColor: stringOr(text.bgColor, base.textStyle.bgColor),
      bgAlpha: numberOr(text.bgAlpha, base.textStyle.bgAlpha, 0, 255),
      highlightColor: stringOr(
        text.highlightColor,
        base.textStyle.highlightColor ?? "#ffe066"
      ),
      highlightAlpha: numberOr(
        text.highlightAlpha,
        base.textStyle.highlightAlpha ?? 0,
        0,
        255
      ),
      gradient: sanitizeGradient(text.gradient) ?? base.textStyle.gradient ?? null,
      padding: numberOr(text.padding, base.textStyle.padding ?? 10, 0, 80),
      verticalAlign:
        text.verticalAlign === "top" || text.verticalAlign === "bottom"
          ? text.verticalAlign
          : "middle",
      autoFit: boolOr(text.autoFit, true),
      underline: boolOr(text.underline, false),
    },
    grid: {
      enabled: boolOr(grid.enabled, base.grid.enabled),
      size: numberOr(grid.size, base.grid.size, 4, 512),
      snap: boolOr(grid.snap, base.grid.snap),
    },
    panels: {
      rightTab: stringOr(panels.rightTab, base.panels.rightTab),
      showPageStrip: boolOr(panels.showPageStrip, base.panels.showPageStrip),
    },
    theme,
    textPresets: mergeTextPresets(raw.textPresets),
    targetLanguage: isAiTargetCode(String(raw.targetLanguage ?? ""))
      ? String(raw.targetLanguage)
      : base.targetLanguage,
    contextLevel: isContextLevel(raw.contextLevel)
      ? raw.contextLevel
      : base.contextLevel,
    aiInstructions:
      typeof raw.aiInstructions === "string"
        ? raw.aiInstructions.slice(0, 2000)
        : base.aiInstructions,
    activeProfileId:
      typeof raw.activeProfileId === "string" && raw.activeProfileId
        ? raw.activeProfileId
        : null,
  };
}

export function loadSettings(storage?: Storage): AppSettings {
  try {
    const store = storage ?? (typeof localStorage !== "undefined" ? localStorage : null);
    if (!store) return defaultSettings();
    const raw = store.getItem(SETTINGS_KEY);
    if (!raw) return defaultSettings();
    return migrateSettings(JSON.parse(raw));
  } catch {
    return defaultSettings();
  }
}

export function saveSettings(settings: AppSettings, storage?: Storage): void {
  try {
    const store = storage ?? (typeof localStorage !== "undefined" ? localStorage : null);
    if (!store) return;
    store.setItem(SETTINGS_KEY, JSON.stringify({ ...settings, version: SETTINGS_VERSION }));
  } catch {
    // storage may be unavailable or full; settings are not critical
  }
}
