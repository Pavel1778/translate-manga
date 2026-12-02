import { invoke } from "@tauri-apps/api/core";
import type {
  ChapterInfo,
  ChatMessage,
  ChatResponse,
  DocInfo,
  ExportResult,
  Item,
  LayersState,
  ProjectInfo,
  ProviderSettings,
} from "../types";

export const openChapter = (path: string) =>
  invoke<ChapterInfo>("open_chapter", { path });

export const startupPath = () => invoke<string | null>("startup_path");

export const documentInfo = () => invoke<DocInfo>("document_info");

export const getPixel = (x: number, y: number, layer: string) =>
  invoke<[number, number, number]>("get_pixel", { x, y, layer });

export const applyBrush = (
  points: number[][],
  size: number,
  hardness: number,
  color: string,
  opacity: number
) => invoke<number>("apply_brush", { points, size, hardness, color, opacity });

export const applyStamp = (
  points: number[][],
  source: [number, number],
  size: number
) => invoke<number>("apply_stamp", { points, source, size });

export const inpaintRect = (
  x: number,
  y: number,
  w: number,
  h: number,
  radius: number,
  method: string,
  smart: boolean
) => invoke<number>("inpaint_rect", { x, y, w, h, radius, method, smart });

export const inpaintMask = (
  points: number[][],
  radius: number,
  method: string
) => invoke<number>("inpaint_mask", { points, radius, method });

export const fillRect = (
  x: number,
  y: number,
  w: number,
  h: number,
  color: string,
  alpha: number
) => invoke<number>("fill_rect", { x, y, w, h, color, alpha });

export const cropVertical = (top: number, bottom: number) =>
  invoke<DocInfo>("crop_vertical", { top, bottom });

export const removeBand = (y0: number, y1: number) =>
  invoke<DocInfo>("remove_band", { y0, y1 });

export const undoRaster = () => invoke<boolean>("undo");
export const redoRaster = () => invoke<boolean>("redo");
export const resetClean = () => invoke<DocInfo>("reset_clean");

export const saveProject = (
  path: string,
  items: Item[],
  layers: LayersState,
  meta: Record<string, unknown>
) => invoke<string>("save_project", { path, items, layers, meta });

export const openProject = (path: string) =>
  invoke<ProjectInfo>("open_project", { path });

export const autosaveProject = (
  items: Item[],
  layers: LayersState,
  meta: Record<string, unknown>
) => invoke<string>("autosave_project", { items, layers, meta });

export const exportChapter = (
  outDir: string,
  maxHeight: number,
  quality: number,
  zip: boolean,
  items: Item[],
  archiveName: string
) =>
  invoke<ExportResult>("export_chapter", {
    outDir,
    maxHeight,
    quality,
    zip,
    items,
    archiveName,
  });

export const listFonts = () => invoke<string[]>("list_fonts");

export const aiModels = (provider: ProviderSettings) =>
  invoke<string[]>("ai_models", { provider });

export const aiChat = (
  provider: ProviderSettings,
  messages: ChatMessage[],
  tools?: unknown[]
) => invoke<ChatResponse>("ai_chat", { provider, messages, tools });

export const aiTranslateSelection = (
  provider: ProviderSettings,
  x: number,
  y: number,
  w: number,
  h: number,
  target = "русский"
) =>
  invoke<string>("ai_translate_selection", {
    provider,
    x,
    y,
    w,
    h,
    target,
  });

export async function getTile(
  x: number,
  y: number,
  w: number,
  h: number,
  layer: string
): Promise<ImageData> {
  const raw = await invoke<ArrayBuffer | number[]>("get_tile", {
    x,
    y,
    w,
    h,
    layer,
  });
  const bytes =
    raw instanceof ArrayBuffer ? new Uint8Array(raw) : new Uint8Array(raw);
  return new ImageData(new Uint8ClampedArray(bytes), w, h);
}
