export type Tool =
  | "select"
  | "pipette"
  | "brush"
  | "stamp"
  | "inpaint"
  | "rect"
  | "text"
  | "shape-rect"
  | "shape-round"
  | "shape-ellipse"
  | "line";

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

export interface ShapeItem {
  id: string;
  kind: "rect" | "round" | "ellipse" | "line";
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

export interface TextItem {
  id: string;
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
  bgColor: string;
  bgAlpha: number;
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
  | { type: "vector"; before: Item[]; after: Item[]; label: string }
  | { type: "raster"; label: string };

export interface HistoryState {
  entries: HistoryEntry[];
  index: number;
}

export const TOOL_LABELS: Record<Tool, string> = {
  select: "Выбор и перемещение",
  pipette: "Пипетка",
  brush: "Кисть",
  stamp: "Штамп",
  inpaint: "Inpainting-маска",
  rect: "Прямоугольное выделение",
  text: "Текст",
  "shape-rect": "Прямоугольник",
  "shape-round": "Скруглённая плашка",
  "shape-ellipse": "Овал",
  line: "Линия",
};
