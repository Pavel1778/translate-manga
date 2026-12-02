import { invoke } from "@tauri-apps/api/core";
import type {
  AiSettings,
  ChapterInfo,
  ChatMessage,
  ChatResponse,
  DocInfo,
  ExportResult,
  Item,
  LayersState,
  ProjectInfo,
  ProviderConfig,
} from "../types";

export const openChapter = (path: string, recursive = false) =>
  invoke<ChapterInfo>("open_chapter", { path, recursive });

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

export const aiSettingsLoad = () => invoke<AiSettings>("ai_settings_load");

export const aiSettingsSave = (settings: AiSettings) =>
  invoke<AiSettings>("ai_settings_save", { settings });

export const aiKeySet = (providerId: string, apiKey: string) =>
  invoke<void>("ai_key_set", { providerId, apiKey });

export const aiKeyDelete = (providerId: string) =>
  invoke<void>("ai_key_delete", { providerId });

export const aiKeyStatus = (providerId: string) =>
  invoke<boolean>("ai_key_status", { providerId });

export const aiModels = (provider: ProviderConfig, apiKey?: string) =>
  invoke<string[]>("ai_models", { provider, apiKey });

export const aiTestConnection = (provider: ProviderConfig, apiKey?: string) =>
  invoke<string>("ai_test_connection", { provider, apiKey });

export const aiChat = (
  provider: ProviderConfig,
  messages: ChatMessage[],
  tools?: unknown[],
  apiKey?: string
) => invoke<ChatResponse>("ai_chat", { provider, messages, tools, apiKey });

export const aiTranslateSelection = (
  provider: ProviderConfig,
  x: number,
  y: number,
  w: number,
  h: number,
  target = "русский",
  apiKey?: string
) =>
  invoke<string>("ai_translate_selection", {
    provider,
    x,
    y,
    w,
    h,
    target,
    apiKey,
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

export interface ThumbnailData {
  width: number;
  height: number;
  data: Uint8ClampedArray;
}

export async function pageThumbnail(
  index: number,
  maxWidth = 180
): Promise<ThumbnailData> {
  const raw = await invoke<ArrayBuffer | number[]>("page_thumbnail", {
    index,
    maxWidth,
  });
  const bytes =
    raw instanceof ArrayBuffer ? new Uint8Array(raw) : new Uint8Array(raw);
  const view = new DataView(bytes.buffer, bytes.byteOffset, bytes.byteLength);
  const width = view.getUint32(0, true);
  const height = view.getUint32(4, true);
  const data = new Uint8ClampedArray(
    bytes.buffer,
    bytes.byteOffset + 8,
    width * height * 4
  );
  return { width, height, data };
}
