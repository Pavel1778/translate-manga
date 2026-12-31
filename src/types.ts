export type Tool =
  | "select"
  | "hand"
  | "pipette"
  | "brush"
  | "eraser"
  | "stamp"
  | "restore"
  | "inpaint"
  | "fill"
  | "rect"
  | "ellipse-select"
  | "lasso"
  | "crop"
  | "split"
  | "ocr"
  | "text"
  | "shape-rect"
  | "shape-round"
  | "shape-ellipse"
  | "line";

/** Editor interaction modes are explicit so one mode can never leak into another. */
export type InteractionMode =
  | "idle"
  | "text-edit"
  | "crop"
  | "split"
  | "marquee"
  | "drawing"
  | "panning";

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
  pages_info?: PageInfo[];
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
  /**
   * Optional gradient fill. When present it overrides `fill`, so old projects
   * (which never had this field) keep rendering exactly as before.
   */
  gradient?: ShapeGradient | null;
}

export interface ShapeGradient {
  /** Two or more stops, colours as `#rrggbb`. */
  stops: Array<{ offset: number; color: string }>;
  /** Degrees clockwise: 0 points right, 90 points down. */
  angle: number;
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
  bgColor: string;
  bgAlpha: number;
  /** Marker-style highlight behind the text area; alpha 0 disables it. */
  highlightColor?: string;
  highlightAlpha?: number;
  /** Optional gradient fill for the glyphs; overrides `color`. */
  gradient?: ShapeGradient | null;
  opacity?: number;
  padding?: number;
  verticalAlign?: "top" | "middle" | "bottom";
  autoFit?: boolean;
  underline?: boolean;
  letterSpacing?: number;
  direction?: "horizontal" | "vertical";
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
  pages_info?: PageInfo[];
}

export interface Layer {
  id: string;
  name: string;
  visible: boolean;
  locked: boolean;
  opacity: number;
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
  fillTolerance: number;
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
  highlightColor?: string;
  highlightAlpha?: number;
  gradient?: ShapeGradient | null;
  padding?: number;
  verticalAlign?: "top" | "middle" | "bottom";
  autoFit?: boolean;
  underline?: boolean;
  letterSpacing?: number;
  direction?: "horizontal" | "vertical";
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
      beforeTranslations?: TranslationItem[];
      afterTranslations?: TranslationItem[];
      beforeOcr?: OcrRegion[];
      afterOcr?: OcrRegion[];
      label: string;
    }
  | { type: "raster"; label: string }
  | {
      type: "raster-vector";
      label: string;
      before: Item[];
      after: Item[];
      beforeGroups?: ItemGroup[];
      afterGroups?: ItemGroup[];
      beforeOcr?: OcrRegion[];
      afterOcr?: OcrRegion[];
      beforeTranslations?: TranslationItem[];
      afterTranslations?: TranslationItem[];
      /** One backend raster step per value; multi-page crop uses several. */
      rasterSteps?: number;
    };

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

/** A recognised line inside the OCR tool's selection, as 0..1 fractions. */
export interface OcrLine {
  x: number;
  y: number;
  w: number;
  h: number;
  text: string;
  confidence: number;
}

/** Result of recognising only the OCR tool's selected rectangle. */
export interface OcrRegionResult {
  text: string;
  lines: OcrLine[];
  confidence: number;
  width: number;
  height: number;
  language: string;
  empty: boolean;
  elapsedMs: number;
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
  hand: "Рука (панорамирование)",
  pipette: "Пипетка",
  brush: "Кисть",
  eraser: "Ластик (возврат оригинала)",
  stamp: "Штамп",
  restore: "Восстанавливающая кисть",
  inpaint: "Inpainting-маска",
  fill: "Заливка",
  rect: "Прямоугольное выделение",
  "ellipse-select": "Эллиптическое выделение",
  lasso: "Лассо",
  crop: "Обрезка",
  split: "Разрезание страницы",
  ocr: "Распознавание текста (OCR)",
  text: "Текст",
  "shape-rect": "Прямоугольник",
  "shape-round": "Скруглённая плашка",
  "shape-ellipse": "Овал",
  line: "Линия",
};

export const TOOL_SHORTCUTS: Partial<Record<Tool, string>> = {
  select: "V",
  hand: "H",
  pipette: "I",
  brush: "B",
  eraser: "E",
  stamp: "S",
  restore: "J",
  inpaint: "Shift+E",
  fill: "G",
  rect: "R",
  "ellipse-select": "Shift+R",
  lasso: "L",
  crop: "C",
  split: "K",
  text: "T",
  "shape-rect": "U",
  "shape-round": "2",
  "shape-ellipse": "3",
  line: "4",
};

export interface CropRect {
  x: number;
  y: number;
  w: number;
  h: number;
}

export type CropMode = "original" | "auto" | "smart" | "manual";

export type PageKind =
  | "cover"
  | "title"
  | "credits"
  | "content"
  | "blank"
  | "unknown";

export interface PageAnalysis {
  index: number;
  width: number;
  height: number;
  kind: PageKind;
  blank: boolean;
  mode: CropMode;
  crop: CropRect | null;
  content: CropRect;
  confidence: number;
  skew_degrees: number;
  duplicate_of: number | null;
  split_candidate: boolean;
  notes: string[];
}
