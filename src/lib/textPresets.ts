import type { TextStyle } from "../types";
import { sanitizeGradient } from "./gradient";

export interface TextPreset {
  id: string;
  name: string;
  style: TextStyle;
  builtin?: boolean;
}

export const BASE_TEXT_STYLE: TextStyle = {
  fontFamily: "DejaVu Sans",
  fontSize: 40,
  bold: false,
  italic: false,
  color: "#111111",
  strokeColor: "#ffffff",
  strokeWidth: 0,
  shadow: false,
  align: "center",
  lineSpacing: 1.15,
  letterSpacing: 0,
  direction: "horizontal",
  bgColor: "#ffffff",
  bgAlpha: 0,
  highlightColor: "#ffe066",
  highlightAlpha: 0,
  gradient: null,
  padding: 10,
  verticalAlign: "middle",
  autoFit: true,
  underline: false,
};

const withStyle = (
  id: string,
  name: string,
  style: Partial<TextStyle>
): TextPreset => ({
  id,
  name,
  style: { ...BASE_TEXT_STYLE, ...style },
  builtin: true,
});

export const BUILTIN_TEXT_PRESETS: TextPreset[] = [
  withStyle("builtin:dialog", "Обычный диалог", {}),
  withStyle("builtin:thought", "Мысли", {
    fontSize: 22,
    italic: true,
    align: "left",
    lineSpacing: 1.25,
    bgColor: "#ffffff",
    bgAlpha: 225,
  }),
  withStyle("builtin:shout", "Крик / звук", {
    fontSize: 38,
    bold: true,
    color: "#ffd400",
    strokeColor: "#111111",
    strokeWidth: 4,
    shadow: true,
    lineSpacing: 1.05,
  }),
  withStyle("builtin:narration", "Надпись автора", {
    fontSize: 20,
    align: "left",
    color: "#222222",
    lineSpacing: 1.3,
    bgColor: "#ffffff",
    bgAlpha: 210,
    padding: 12,
  }),
  withStyle("builtin:sfx", "Звуковой эффект", {
    fontSize: 42,
    bold: true,
    color: "#ffffff",
    strokeColor: "#111111",
    strokeWidth: 5,
    shadow: true,
    letterSpacing: 1,
    lineSpacing: 1,
  }),
];

export function clonePreset(preset: TextPreset): TextPreset {
  return {
    ...preset,
    style: { ...preset.style },
    builtin: preset.builtin ? true : undefined,
  };
}

function newPresetId(): string {
  const random =
    typeof crypto !== "undefined" && "randomUUID" in crypto
      ? crypto.randomUUID().slice(0, 8)
      : Math.random().toString(36).slice(2, 10);
  return `custom:${Date.now().toString(36)}-${random}`;
}

export function createTextPreset(
  name: string,
  style: TextStyle,
  id = newPresetId()
): TextPreset {
  return {
    id,
    name: name.trim().slice(0, 60) || "Без названия",
    style: { ...style },
  };
}

const isRecord = (value: unknown): value is Record<string, unknown> =>
  typeof value === "object" && value !== null && !Array.isArray(value);

function normalizeStyle(raw: unknown): TextStyle | null {
  if (!isRecord(raw)) return null;
  const base = BASE_TEXT_STYLE;
  const text = raw;
  return {
    fontFamily:
      typeof text.fontFamily === "string" && text.fontFamily
        ? text.fontFamily
        : base.fontFamily,
    fontSize:
      typeof text.fontSize === "number" && Number.isFinite(text.fontSize)
        ? Math.min(400, Math.max(4, text.fontSize))
        : base.fontSize,
    bold: typeof text.bold === "boolean" ? text.bold : base.bold,
    italic: typeof text.italic === "boolean" ? text.italic : base.italic,
    color: typeof text.color === "string" ? text.color : base.color,
    strokeColor:
      typeof text.strokeColor === "string" ? text.strokeColor : base.strokeColor,
    strokeWidth:
      typeof text.strokeWidth === "number" && Number.isFinite(text.strokeWidth)
        ? Math.min(40, Math.max(0, text.strokeWidth))
        : base.strokeWidth,
    shadow: typeof text.shadow === "boolean" ? text.shadow : base.shadow,
    align:
      text.align === "left" || text.align === "right" ? text.align : "center",
    lineSpacing:
      typeof text.lineSpacing === "number" && Number.isFinite(text.lineSpacing)
        ? Math.min(4, Math.max(0.6, text.lineSpacing))
        : base.lineSpacing,
    letterSpacing:
      typeof text.letterSpacing === "number" && Number.isFinite(text.letterSpacing)
        ? Math.min(60, Math.max(-10, text.letterSpacing))
        : base.letterSpacing,
    direction: text.direction === "vertical" ? "vertical" : "horizontal",
    bgColor: typeof text.bgColor === "string" ? text.bgColor : base.bgColor,
    bgAlpha:
      typeof text.bgAlpha === "number" && Number.isFinite(text.bgAlpha)
        ? Math.min(255, Math.max(0, text.bgAlpha))
        : base.bgAlpha,
    highlightColor:
      typeof text.highlightColor === "string"
        ? text.highlightColor
        : base.highlightColor,
    highlightAlpha:
      typeof text.highlightAlpha === "number" && Number.isFinite(text.highlightAlpha)
        ? Math.min(255, Math.max(0, text.highlightAlpha))
        : base.highlightAlpha,
    gradient: sanitizeGradient(text.gradient) ?? base.gradient ?? null,
    padding:
      typeof text.padding === "number" && Number.isFinite(text.padding)
        ? Math.min(80, Math.max(0, text.padding))
        : base.padding,
    verticalAlign:
      text.verticalAlign === "top" || text.verticalAlign === "bottom"
        ? text.verticalAlign
        : "middle",
    autoFit: typeof text.autoFit === "boolean" ? text.autoFit : true,
    underline: typeof text.underline === "boolean" ? text.underline : false,
  };
}

/** Restores built-in presets and keeps valid custom ones from storage. */
export function mergeTextPresets(raw: unknown): TextPreset[] {
  const presets = BUILTIN_TEXT_PRESETS.map(clonePreset);
  const seen = new Set(presets.map((preset) => preset.id));
  if (!Array.isArray(raw)) return presets;
  for (const entry of raw) {
    if (!isRecord(entry)) continue;
    if (typeof entry.id !== "string") continue;
    const id = entry.id.trim().slice(0, 80);
    if (!id || seen.has(id)) continue;
    const style = normalizeStyle(entry.style);
    if (!style) continue;
    const name =
      typeof entry.name === "string" && entry.name.trim()
        ? entry.name.trim().slice(0, 60)
        : "Без названия";
    presets.push({ id, name, style });
    seen.add(id);
    if (presets.length >= BUILTIN_TEXT_PRESETS.length + 50) break;
  }
  return presets;
}

/** Extracts the style fields of a concrete text item. */
export function textStyleFromItem(item: {
  fontFamily: string;
  fontSize: number;
  bold: boolean;
  italic: boolean;
  color: string;
  strokeColor: string;
  strokeWidth: number;
  shadow: boolean;
  align: "left" | "center" | "right";
  lineSpacing: number;
  bgColor: string;
  bgAlpha: number;
  highlightColor?: string;
  highlightAlpha?: number;
  gradient?: TextStyle["gradient"];
  padding?: number;
  verticalAlign?: "top" | "middle" | "bottom";
  autoFit?: boolean;
  underline?: boolean;
  letterSpacing?: number;
  direction?: "horizontal" | "vertical";
}): TextStyle {
  return {
    fontFamily: item.fontFamily,
    fontSize: item.fontSize,
    bold: item.bold,
    italic: item.italic,
    color: item.color,
    strokeColor: item.strokeColor,
    strokeWidth: item.strokeWidth,
    shadow: item.shadow,
    align: item.align,
    lineSpacing: item.lineSpacing,
    bgColor: item.bgColor,
    bgAlpha: item.bgAlpha,
    highlightColor: item.highlightColor,
    highlightAlpha: item.highlightAlpha,
    gradient: sanitizeGradient(item.gradient),
    padding: item.padding,
    verticalAlign: item.verticalAlign,
    autoFit: item.autoFit,
    underline: item.underline,
    letterSpacing: item.letterSpacing,
    direction: item.direction,
  };
}
