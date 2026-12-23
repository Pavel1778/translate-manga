import { invoke } from "@tauri-apps/api/core";
import { parseTilePayload, parsedTileToImageData } from "./tileCodec";
import type {
  AiSettings,
  ChapterInfo,
  ChatMessage,
  ChatResponse,
  DocInfo,
  ExportResult,
  GlossaryEntry,
  Item,
  LayersState,
  OcrChapterResult,
  OcrPageResult,
  OcrRegionResult,
  OcrStatus,
  PageAnalysis,
  ProjectInfo,
  ProviderConfig,
  CropMode,
  RecoveryInfo,
} from "../types";
import type {
  ViewerKind,
  WindowDescriptor,
  WindowSnapshot,
  Workspace,
} from "./windowModel";

export const openChapter = (path: string, recursive = false) =>
  invoke<ChapterInfo>("open_chapter", { path, recursive });

export const openArchive = (path: string) =>
  invoke<ChapterInfo>("open_archive", { path });

export const startupPath = () => invoke<string | null>("startup_path");

export const startupPaths = () => invoke<string[]>("startup_paths");

export const documentInfo = () => invoke<DocInfo>("document_info");

export const newDocument = (width = 1200, height = 1600) =>
  invoke<DocInfo>("new_document", { width, height });

// ---- Multi-document registry (see src-tauri/src/documents.rs) ----

export interface DocSummary {
  id: string;
  title: string;
  active: boolean;
  project_path: string | null;
  source_path: string | null;
}

export interface DocOpenProjectResult {
  doc_id: string;
  reused: boolean;
  info: ProjectInfo | null;
}

export interface DocOpenChapterResult {
  doc_id: string;
  reused: boolean;
  info: ChapterInfo | null;
}

export interface DocNewResult {
  doc_id: string;
  info: DocInfo;
}

export const docList = () => invoke<DocSummary[]>("doc_list");

export const docActivate = (docId: string) => invoke<void>("doc_activate", { docId });

export const docClose = (docId: string) => invoke<void>("doc_close", { docId });

export const docOpenProject = (path: string) =>
  invoke<DocOpenProjectResult>("doc_open_project", { path });

export const docOpenChapter = (path: string, recursive = false) =>
  invoke<DocOpenChapterResult>("doc_open_chapter", { path, recursive });

export const docOpenArchive = (path: string) =>
  invoke<DocOpenChapterResult>("doc_open_archive", { path });

export const docNewDocument = (width = 1200, height = 1600) =>
  invoke<DocNewResult>("doc_new_document", { width, height });

// ---- Per-document autosave and multi-document session ----

export interface SessionDoc {
  docId: string;
  title: string;
  kind: string;
  projectPath: string | null;
  sourcePath: string | null;
  active: boolean;
  order: number;
  clean: boolean;
  updatedAt: number;
  workspace?: unknown;
}

export interface DocRecovery {
  docId: string;
  title: string;
  kind: string;
  projectPath: string | null;
  sourcePath: string | null;
  active: boolean;
  order: number;
  legacy: boolean;
  valid: boolean;
  reason: string | null;
  savedAt: number | null;
  width: number | null;
  height: number | null;
  items: number;
  workspace?: unknown;
}

export const docAutosave = (
  docId: string,
  title: string,
  kind: string,
  projectPath: string | null,
  items: unknown[],
  layers: unknown,
  meta: unknown
) =>
  invoke<string>("doc_autosave", { docId, title, kind, projectPath, items, layers, meta });

export const saveDocumentSession = (docs: SessionDoc[]) =>
  invoke<void>("save_document_session", { docs });

export const loadDocumentSession = () => invoke<SessionDoc[]>("load_document_session");

export const docRecoveryList = () => invoke<DocRecovery[]>("doc_recovery_list");

export const docRecover = (docId: string) => invoke<ProjectInfo>("doc_recover", { docId });

export const docDiscardAutosave = (docId: string) =>
  invoke<void>("doc_discard_autosave", { docId });

export interface RegistryStats {
  open: number;
  live: number;
  residentInactive: number;
  evicted: number;
  maxResidentInactive: number;
}

export const docRegistryStats = () => invoke<RegistryStats>("doc_registry_stats");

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

export const cropRegion = (x: number, y: number, w: number, h: number) =>
  invoke<DocInfo>("crop_region", { x, y, w, h });

/** Crop one page to a page-local rectangle; the rest of the chapter is kept. */
export const cropPage = (
  pageIndex: number,
  x: number,
  y: number,
  w: number,
  h: number
) => invoke<DocInfo>("crop_page", { pageIndex, x, y, w, h });

export const deletePageRegion = (
  pageIndex: number,
  x: number,
  y: number,
  w: number,
  h: number
) => invoke<DocInfo>("delete_page_region", { pageIndex, x, y, w, h });

export const removeBand = (y0: number, y1: number) =>
  invoke<DocInfo>("remove_band", { y0, y1 });

export const splitPage = (
  pageIndex: number,
  orientation: "horizontal" | "vertical",
  position: number,
  gap = 0
) => invoke<DocInfo>("split_page", { pageIndex, orientation, position, gap });

export const splitPageLine = (
  pageIndex: number,
  x1: number,
  y1: number,
  x2: number,
  y2: number,
  gap = 0
) => invoke<DocInfo>("split_page_line", { pageIndex, x1, y1, x2, y2, gap });

export const mergePages = (
  indices: number[],
  gap = 0,
  orientation: "horizontal" | "vertical" = "vertical"
) => invoke<DocInfo>("merge_pages", { indices, gap, orientation });

export const transformPage = (
  pageIndex: number,
  op: "rotate90" | "rotate180" | "rotate270" | "flip-h" | "flip-v" | "trim"
) => invoke<DocInfo>("transform_page", { pageIndex, op });

export const resizePage = (pageIndex: number, width: number, height: number) =>
  invoke<DocInfo>("resize_page", { pageIndex, width, height });

export const resizeDocument = (width: number, height: number) =>
  invoke<DocInfo>("resize_document", { width, height });

export const deletePage = (pageIndex: number) =>
  invoke<DocInfo>("delete_page", { pageIndex });

export const movePage = (from: number, to: number) =>
  invoke<DocInfo>("move_page", { from, to });

export const historyInfo = () =>
  invoke<Array<[string, boolean]>>("history_info");

/** Rectangle of a local patch history entry, null for whole-image operations. */
export interface MtRequestPayload {
  provider: "libretranslate" | "deepl";
  endpoint: string;
  apiKey?: string | null;
  source: string;
  target: string;
  text: string;
}

/** One published offline model and whether it is installed locally. */
export interface OfflineModelInfo {
  fromCode: string;
  toCode: string;
  fromName: string;
  toName: string;
  packageVersion: string;
  downloadUrl: string;
  sizeBytes: number | null;
  installed: boolean;
  pivotsViaEnglish: boolean;
}

export interface OfflineMtStatus {
  modelsDir: string;
  installedPairs: string[];
  readyPairs: string[];
  engineAvailable: boolean;
}

export interface OfflineDownloadProgress {
  fromCode: string;
  toCode: string;
  received: number;
  total: number | null;
  done: boolean;
  error: string | null;
}

/** Translate plain text through a non-LLM provider (LibreTranslate, DeepL). */
export const mtTranslate = (request: MtRequestPayload) =>
  invoke<string>("mt_translate", { request });

// --- Offline machine translation (CTranslate2 / Argos models) ---

export const offlineMtStatus = () => invoke<OfflineMtStatus>("offline_mt_status");

export const offlineMtAvailable = () => invoke<OfflineModelInfo[]>("offline_mt_available");

export const offlineMtInstall = (fromCode: string, toCode: string, downloadUrl: string) =>
  invoke<void>("offline_mt_install", { fromCode, toCode, downloadUrl });

export const offlineMtRemove = (fromCode: string, toCode: string) =>
  invoke<void>("offline_mt_remove", { fromCode, toCode });

export const offlineMtTranslate = (
  fromCode: string,
  toCode: string,
  text: string,
  glossary: GlossaryEntry[] = []
) => invoke<string>("offline_mt_translate", { fromCode, toCode, text, glossary });

export const offlineMtCancel = () => invoke<void>("offline_mt_cancel");

export const exportDirectoryIsEmpty = (path: string) =>
  invoke<boolean>("export_directory_is_empty", { path });

export const exportCancel = () => invoke<void>("export_cancel");

export const historyRect = (index: number) =>
  invoke<[number, number, number, number] | null>("history_rect", { index });

export const undoRaster = () => invoke<DocInfo | null>("undo");
export const redoRaster = () => invoke<DocInfo | null>("redo");
export const resetClean = () => invoke<DocInfo>("reset_clean");

export const fillFlood = (x: number, y: number, color: string, tolerance: number) =>
  invoke<number>("fill_flood", { x, y, color, tolerance });

export const restoreBrush = (points: number[][], size: number, hardness: number) =>
  invoke<number>("restore_brush", { points, size, hardness });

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
  return parsedTileToImageData(parseTilePayload(raw));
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

export interface ExportOptions {
  format: string;
  maxHeight: number;
  quality: number;
  scale: number;
  zip: boolean;
  archiveName: string;
  pageIndex?: number | null;
  mobileWidth?: number;
  textBoost?: number;
  pageWise?: boolean;
  pageStart?: number | null;
  pageEnd?: number | null;
}

export const exportChapterV2 = (
  outDir: string,
  options: ExportOptions,
  items: Item[]
) => invoke<ExportResult>("export_chapter_v2", { outDir, options, items });

export const recoveryStatus = () => invoke<RecoveryInfo>("recovery_status");

export const recoverAutosave = () => invoke<ProjectInfo>("recover_autosave");

export const discardAutosave = () => invoke<void>("discard_autosave");

export const markSessionClean = () => invoke<void>("mark_session_clean");

export const ocrStatus = () => invoke<OcrStatus>("ocr_status");

export const ocrPage = (pageIndex: number, language: string) =>
  invoke<OcrPageResult>("ocr_page", { pageIndex, language });

/** Recognise only the selected rectangle of a page (the OCR tool). */
export const ocrRegion = (
  pageIndex: number,
  x: number,
  y: number,
  w: number,
  h: number,
  language: string
) => invoke<OcrRegionResult>("ocr_region", { pageIndex, x, y, w, h, language });

export const ocrChapter = (language: string, skipPages: number[] = []) =>
  invoke<OcrChapterResult>("ocr_chapter", { language, skipPages });

export const ocrCancel = () => invoke<void>("ocr_cancel");

export const cleanRegions = (
  rects: Array<{ x: number; y: number; w: number; h: number }>,
  radius: number,
  method: string,
  smart: boolean
) => invoke<number>("clean_regions", { rects, radius, method, smart });

export interface TranslateRequest {
  id: string;
  text: string;
}

export interface TranslateResponse {
  id: string;
  text: string;
}

export const aiTranslateBatch = (
  provider: ProviderConfig,
  requests: TranslateRequest[],
  target: string,
  glossary: GlossaryEntry[],
  context: string,
  instructions: string,
  apiKey?: string
) =>
  invoke<TranslateResponse[]>("ai_translate_batch", {
    provider,
    requests,
    target,
    glossary,
    context,
    instructions,
    apiKey,
  });

export interface CreateViewWindowInput {
  kind: ViewerKind;
  pageIndex: number;
  documentTitle: string;
  width?: number;
  height?: number;
  x?: number;
  y?: number;
  maximized?: boolean;
}

export const createViewWindow = (input: CreateViewWindowInput) =>
  invoke<WindowDescriptor>("create_view_window", { ...input });

export const listViewWindows = () =>
  invoke<WindowDescriptor[]>("list_view_windows");

export const closeViewWindow = (label: string) =>
  invoke<void>("close_view_window", { label });

export const closeAllViewWindows = () =>
  invoke<void>("close_all_view_windows");

export const focusViewWindow = (label: string) =>
  invoke<void>("focus_view_window", { label });

export const focusMainWindow = () => invoke<void>("focus_main_window");

export const publishWindowSnapshot = (snapshot: WindowSnapshot) =>
  invoke<void>("publish_window_snapshot", { snapshot });

export const getWindowSnapshot = () =>
  invoke<WindowSnapshot | null>("get_window_snapshot");

export const setMainDirty = (dirty: boolean) =>
  invoke<void>("set_main_dirty", { dirty });

export const closeMainWindow = () => invoke<void>("close_main_window");

export const setMainTitle = (title: string) =>
  invoke<void>("set_main_title", { title });

export const loadWorkspacesBackend = () =>
  invoke<unknown[]>("load_workspaces");

export const saveWorkspacesBackend = (workspaces: Workspace[]) =>
  invoke<void>("save_workspaces", { workspaces });

export interface PipelineStageReport {
  stage: string;
  durationMs: number;
  notes: string[];
}

export interface PipelineReport {
  jobId: string;
  totalMs: number;
  stages: PipelineStageReport[];
}

export const runPipeline = (path: string) =>
  invoke<PipelineReport>("pipeline_run", { path });

export const validatePipeline = (path: string) =>
  invoke<string[]>("pipeline_validate", { path });

export const pipelineStages = () => invoke<string[]>("pipeline_stages");

export interface ChapterAnalysisCrop {
  x: number;
  y: number;
  w: number;
  h: number;
  removedFraction: number;
}

export interface ChapterAnalysisPage {
  index: number;
  name: string;
  width: number;
  height: number;
  kind: string;
  kindConfidence: number;
  crop: ChapterAnalysisCrop | null;
  cropReason: string;
  cropConfidence: number;
}

export interface ChapterAnalysis {
  pages: number;
  stripWidth: number;
  stripHeight: number;
  chapterMapValid: boolean;
  chapterMapError: string | null;
  kinds: Record<string, number>;
  proposals: number;
  pagesDetail: ChapterAnalysisPage[];
  note: string;
}

/** Read-only analysis: page kinds, chapter map and crop proposals (no OCR). */
export const analyzeChapter = (path: string) =>
  invoke<ChapterAnalysis>("analyze_chapter", { path });

export const analyzePages = (
  paths: string[],
  mode: CropMode = "smart",
  margin = 4,
  deskew = false
) => invoke<PageAnalysis[]>("analyze_pages", { paths, mode, margin, deskew });

export const applySmartCrops = (
  folder: string,
  out: string,
  mode: CropMode = "smart",
  margin = 4,
  deskew = false
) =>
  invoke<string[]>("apply_smart_crops", {
    folder,
    out,
    mode,
    margin,
    deskew,
  });

export interface ParserRequest {
  slug?: string | null;
  url?: string | null;
  chapters?: string | null;
  outDir: string;
  profileDir?: string | null;
  headed: boolean;
  workers?: number;
  splitTall: boolean;
  maxHeight?: number;
  mergeFull: boolean;
  dryRun?: boolean;
}

export interface ParserChapterResult {
  chapter: number;
  saved: number;
  skipped: number;
  failed: number;
  split: number;
  merged: string | null;
  errors: string[];
}

export interface ParserReport {
  dryRun: boolean;
  chapters: number[];
  results: ParserChapterResult[];
}

export interface ParserProgress {
  phase: string;
  chapter: number;
  done: number;
  total: number;
  message: string;
}

export const parserDownload = (request: ParserRequest) =>
  invoke<ParserReport>("parser_download", { request });

export const parserCancel = () => invoke<void>("parser_cancel");
