export type Tool =
  | "select"
  | "pipette"
  | "brush"
  | "eraser"
  | "stamp"
  | "inpaint"
  | "fill"
  | "rect"
  | "text"
  | "shape-rect"
  | "shape-round"
  | "shape-ellipse"
  | "line"
  | "arrow"
  | "polygon"
  | "crop";

export interface PageInfo {
  index: number;
  name: string;
  path: string;
  width: number;
  height: number;
  y: number;
  format: string;
  extension_mismatch: boolean;
}

export interface ChapterInfo {
  width: number;
  height: number;
  pages: number;
  title: string;
  path: string;
  target_width: number;
  pages_info: PageInfo[];
  errors: string[];
  warnings: string[];
}

export interface DocInfo {
  width: number;
  height: number;
  rev: number;
  title: string;
  pages: number;
  path: string | null;
}

export type LayerKind = "image" | "raster" | "text" | "shapes" | "custom";

export interface Layer {
  id: string;
  name: string;
  kind: LayerKind;
  visible: boolean;
  locked: boolean;
}

export interface BaseItem {
  id: string;
  name?: string;
  visible?: boolean;
  locked?: boolean;
  groupId?: string | null;
  layerId?: string;
}

export interface ShapeItem extends BaseItem {
  kind: "rect" | "round" | "ellipse" | "line" | "arrow" | "polygon";
  points?: number[][];
  x: number;
  y: number;
  w: number;
  h: number;
  rotation: number;
  fill: string;
  stroke: string;
  strokeWidth: number;
  radius: number;
  opacity: number;
  layer: "shapes";
}

export interface TextItem extends BaseItem {
  kind: "text";
  x: number;
  y: number;
  w: number;
  h: number;
  rotation: number;
  text: string;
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
  letterSpacing: number;
  direction?: "horizontal" | "vertical";
  bgColor: string;
  bgAlpha: number;
  opacity?: number;
  layer: "text";
}

export type Item = ShapeItem | TextItem;

export interface Selection {
  x: number;
  y: number;
  w: number;
  h: number;
}

export interface LayersState {
  original: boolean;
  clean: boolean;
  shapes: boolean;
  text: boolean;
}

export type ProviderKind =
  | "ollama"
  | "openai"
  | "openrouter"
  | "anthropic"
  | "gemini"
  | "custom";

export interface ProviderConfig {
  id: string;
  name: string;
  kind: ProviderKind;
  baseUrl: string;
  model: string;
}

export interface RoleBinding {
  provider: string;
  model: string;
}

export interface AiSettings {
  version: number;
  activeProvider: string;
  providers: ProviderConfig[];
  roles: Record<string, RoleBinding>;
}

export interface ToolCall {
  id: string;
  name: string;
  arguments: Record<string, unknown>;
}

export interface ChatMessage {
  role: "user" | "assistant" | "tool" | "system";
  content: string;
  tool_calls?: ToolCall[];
  tool_call_id?: string;
  tool_name?: string;
}

export interface ChatResponse {
  content: string;
  tool_calls: ToolCall[];
}

export interface ExportResult {
  files: string[];
  zip_path: string | null;
  pages: number;
  cuts: number[];
}

export interface ProjectInfo {
  width: number;
  height: number;
  rev: number;
  title: string;
  pages: number;
  path: string;
  items: Item[];
  layers: LayersState;
  meta: Record<string, unknown>;
}

export interface BrushSettings {
  size: number;
  hardness: number;
  opacity: number;
  color: string;
  stampSize: number;
  inpaintRadius: number;
  inpaintMethod: "telea" | "ns";
  smartMask: boolean;
}

export interface TextStyle {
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
  letterSpacing: number;
  direction?: "horizontal" | "vertical";
  bgColor: string;
  bgAlpha: number;
}

export interface ShapeStyle {
  fill: string;
  stroke: string;
  strokeWidth: number;
  radius: number;
  opacity: number;
}

export type HistoryEntry =
  | {
      type: "vector";
      before: Item[];
      after: Item[];
      beforeGroups?: ItemGroup[];
      afterGroups?: ItemGroup[];
      beforeLayers?: Layer[];
      afterLayers?: Layer[];
      beforeGuides?: Array<{ id: string; orientation: "vertical" | "horizontal"; position: number }>;
      afterGuides?: Array<{ id: string; orientation: "vertical" | "horizontal"; position: number }>;
      label: string;
    }
  | { type: "raster"; label: string };

export interface HistoryState {
  entries: HistoryEntry[];
  index: number;
}

export interface OcrRegion {
  id: string;
  pageIndex: number;
  x: number;
  y: number;
  w: number;
  h: number;
  text: string;
  confidence: number;
  language: string;
  order: number;
  excluded?: boolean;
}

export type TranslationStatus = "pending" | "translated" | "edited" | "error";

export interface TranslationItem {
  id: string;
  regionId: string | null;
  itemId: string | null;
  source: string;
  target: string;
  status: TranslationStatus;
  provider?: string;
  model?: string;
  error?: string;
  updatedAt: number;
}

export interface ItemGroup {
  id: string;
  name: string;
  itemIds: string[];
  createdAt: number;
}

export interface ProjectVersion {
  id: string;
  name: string;
  items: Item[];
  createdAt: number;
}

export interface GlossaryEntry {
  source: string;
  target: string;
}

export interface Viewport {
  x: number;
  y: number;
  zoom: number;
}

export type ThemeMode = "dark" | "light" | "system";

export interface RecoveryInfo {
  pending: boolean;
  autosavePath: string | null;
  projectPath: string | null;
  savedAt: number | null;
  valid: boolean;
  reason: string | null;
  width: number | null;
  height: number | null;
  items?: number;
}

export interface OcrStatus {
  available: boolean;
  version: string | null;
  languages: string[];
  error: string | null;
}

export interface OcrProgress {
  done: number;
  total: number;
  page: number;
  regions: number;
  error: string | null;
  cancelled: boolean;
}

export interface OcrPageResult {
  pageIndex: number;
  regions: OcrRegion[];
  width: number;
  height: number;
  empty: boolean;
  elapsedMs: number;
}

export interface OcrChapterResult {
  pages: OcrPageResult[];
  totalRegions: number;
  processedPages: number;
  emptyPages: number;
  skippedPages: number;
  lowConfidence: number;
  cancelled: boolean;
  elapsedMs: number;
  errors: string[];
}

export const TOOL_LABELS: Record<Tool, string> = {
  select: "Выбор и перемещение",
  pipette: "Пипетка",
  brush: "Кисть",
  stamp: "Штамп",
  inpaint: "Inpainting-маска",
  eraser: "Ластик (возврат оригинала)",
  fill: "Заливка",
  rect: "Прямоугольное выделение",
  text: "Текст",
  "shape-rect": "Прямоугольник",
  "shape-round": "Скруглённая плашка",
  "shape-ellipse": "Овал",
  line: "Линия",
  arrow: "Стрелка",
  polygon: "Многоугольник",
  crop: "Обрезка страницы",
};
