import { useCallback, useEffect, useMemo, useRef, useState } from "react";
import { open as openDialog, save as saveDialog } from "@tauri-apps/plugin-dialog";
import { listen } from "@tauri-apps/api/event";
import {
  BookOpenCheck,
  Download,
  FileArchive,
  FileImage,
  FolderOpen,
  History,
  Layers,
  Loader2,
  MousePointer2,
  PanelRightClose,
  PanelRightOpen,
  Scan,
  SlidersHorizontal,
  Sparkles,
  Languages,
  Wrench,
} from "lucide-react";
import CanvasStage, {
  type CanvasHandle,
  type SplitPreview,
} from "./components/CanvasStage";
import ChatPanel from "./components/ChatPanel";
import ExportPanel, { type ExportSettings } from "./components/ExportPanel";
import {
  ClosePromptModal,
  ExportResultModal,
  HotkeysModal,
  RestoreWorkspaceModal,
  SettingsModal,
  UnsavedChangesModal,
} from "./components/Modals";
import ToolRail from "./components/ToolRail";
import ToolsPanel from "./components/ToolsPanel";
import ObjectPanel from "./components/ObjectPanel";
import OcrPanel from "./components/OcrPanel";
import OcrToolPanel from "./components/editor/OcrToolPanel";
import TranslationPanel from "./components/TranslationPanel";
import { resolveStartupAction } from "./lib/startupPath";
import DocumentTabs from "./components/DocumentTabs";
import { removeTab, nextActiveTab, upsertTab, type DocTab } from "./lib/docTabs";
import { makeRequestContext, planRequestApply } from "./lib/aiIsolation";
import { sanitizeDocWorkspace } from "./lib/docWorkspace";
import SplitView from "./components/SplitView";
import WindowViewer, { readViewParams, VIEWER_READY_EVENT } from "./components/WindowViewer";
import WindowsPanel from "./components/editor/WindowsPanel";
import RecoveryModal from "./components/RecoveryModal";
import ParserDialog from "./components/ParserDialog";
import ChapterAnalysisDialog from "./components/ChapterAnalysisDialog";
import MenuBar, { type MenuDefinition, type MenuItem } from "./components/editor/MenuBar";
import LayersPanel from "./components/editor/LayersPanel";
import HistoryPanel from "./components/editor/HistoryPanel";
import PropertiesPanel from "./components/editor/PropertiesPanel";
import PagesPanel from "./components/editor/PagesPanel";
import PageOpsPanel from "./components/editor/PageOpsPanel";
import StatusBar from "./components/editor/StatusBar";
import TextFormatBar from "./components/editor/TextFormatBar";
import ContextMenu from "./components/editor/ContextMenu";
import PanelResizer from "./components/editor/PanelResizer";
import PageScrollbar from "./components/editor/PageScrollbar";
import ToolOptionsBar from "./components/editor/ToolOptionsBar";
import TranslatorPanel from "./components/editor/TranslatorPanel";
import ChapterPanel from "./components/editor/ChapterPanel";
import * as api from "./lib/api";
import {
  DEFAULT_LAYERS,
  TEXT_LAYER_ID,
  createLayer,
  itemIsLocked,
  itemIsVisible,
  itemsForExport,
  layerMap,
  migrateItems,
  moveItemsToLayer,
  moveLayer,
  normalizeItemLayers,
  normalizeLayers,
  pickActiveLayer,
  sortItemsByLayer,
} from "./lib/layers";
import { isTypingTarget, shortcutFor } from "./lib/shortcuts";
import { applyTheme, loadTheme, saveTheme } from "./lib/theme";
import {
  SETTINGS_VERSION,
  loadSettings,
  saveSettings,
  type AppSettings,
} from "./lib/settings";
import { aiTargetPrompt } from "./lib/mt";
import { supportsAgentMode } from "./lib/agentMode";
import {
  captureProfile,
  contextRadius,
  deleteProfile,
  loadProfiles,
  saveProfiles,
  upsertProfile,
  type ContextLevel,
  type MangaProfile,
} from "./lib/mangaProfiles";
import {
  captureWorkspace,
  clampPageIndex,
  deleteWorkspace,
  loadLastWorkspaceId,
  loadWorkspaces,
  normalizeWindows,
  pickRestoreOffer,
  planWorkspaceRestore,
  sanitizeWorkspace,
  saveLastWorkspaceId,
  saveWorkspaces,
  upsertWorkspace,
  windowTitle,
  type ViewerKind,
  type WindowDescriptor,
  type WindowSnapshot,
  type Workspace,
  type WorkspaceView,
} from "./lib/windowModel";
import {
  loadSplitLayout,
  loadSplitSync,
  saveSplitLayout,
  saveSplitSync,
} from "./lib/splitPrefs";
import { dirtyAfterEdit, isDirtyAfterHistory } from "./lib/dirty";
import { regionPageRect, upsertOcrRegion } from "./lib/ocrRegions";
import { DEFAULT_SHAPE_STYLE } from "./lib/shapeDefaults";
import {
  applyGlossary,
  applyTextStyleToItems,
  detachTranslationsForDeletedItems,
  itemPageIndex,
  planTranslationInsert,
  replaceInTextItems,
  replaceInTranslations,
  textItemIdsForScope,
  translationContext,
  type StyleScope,
  type TextSearchOptions,
  type TextSearchScope,
} from "./lib/chapterText";
import {
  clonePreset,
  createTextPreset,
  textStyleFromItem,
  type TextPreset,
} from "./lib/textPresets";
import { buildProjectMeta } from "./lib/projectMeta";
import {
  remapContentAfterBandDelete,
  remapContentAfterMerge,
  remapContentAfterPageBandDelete,
  remapContentAfterPageCrop,
  remapContentAfterPageDelete,
  remapContentAfterPageMove,
  remapContentAfterRegionCrop,
  remapContentAfterResize,
  remapContentAfterSplit,
  remapContentAfterSplitLine,
  remapContentAfterTransform,
  remapContentAfterVerticalCrop,
  type RemappedContent,
  type VerticalCropSpec,
} from "./lib/contentShift";
import {
  contentBoundsFromThumbnail,
  splitLineBoundsFromThumbnail,
  type ContentBounds,
} from "./lib/contentBounds";
import {
  pushHistoryState,
  redoHistoryState,
  undoHistoryState,
} from "./lib/history";
import {
  coversWholePage,
  cropPlanForRect,
  cropTargetForRect,
  shouldResetSelectionOnPageChange,
  type CropTarget,
} from "./lib/pageCrop";
import { pageIndexAtViewportCenter } from "./lib/pageViewport";
import { tilesToInvalidate } from "./lib/tileInvalidation";
import { shouldCoalesce } from "./lib/historyCoalesce";
import { cursorStore, fpsStore } from "./lib/readouts";
import { runQueue } from "./lib/queue";
import {
  expandSelectionWithGroups,
  groupSelection,
  groupsForSelection,
  pruneGroups,
  ungroupSelection,
} from "./lib/grouping";
import {
  alignItems,
  distributeItems,
  reorderItems,
  type AlignMode,
  type DistributeAxis,
} from "./lib/ordering";
import { checkForUpdates } from "./lib/updater";
import {
  TOOL_LABELS,
  TOOL_SHORTCUTS,
  type BrushSettings,
  type ChatMessage,
  type DocInfo,
  type ExportResult,
  type HistoryEntry,
  type HistoryState,
  type Item,
  type LayersState,
  type PageInfo,
  type ProviderConfig,
  type ProjectInfo,
  type AiSettings,
  type Selection,
  type ShapeItem,
  type ShapeStyle,
  type TextItem,
  type TextStyle,
  type Tool,
  type ToolCall,
  type GlossaryEntry,
  type InteractionMode,
  type ItemGroup,
  type Layer,
  type OcrProgress,
  type OcrRegion,
  type OcrRegionResult,
  type OcrStatus,
  type ProjectVersion,
  type RecoveryInfo,
  type ThemeMode,
  type TranslationItem,
} from "./types";

const AGENT_KEY = "zps-agent-mode";

/** Vector/OCR/translation slice of the editor that belongs to one document. */
interface EditorSnapshot {
  items: Item[];
  groups: ItemGroup[];
  layerList: Layer[];
  activeLayerId: string;
  ocr: OcrRegion[];
  translations: TranslationItem[];
  glossary: GlossaryEntry[];
  versions: ProjectVersion[];
  meta: Record<string, unknown>;
  layers: LayersState;
  history: HistoryState;
  projectPath: string | null;
  activePage: number;
  pageY: number | null;
  selection: Selection | null;
  selectedIds: string[];
  zoom: number;
  splitView: boolean;
  compareMode: boolean;
  dirty: boolean;
  saved: { index: number; signature: string } | null;
}

const DEFAULT_PROVIDER: ProviderConfig = {
  id: "ollama",
  name: "Ollama",
  kind: "ollama",
  baseUrl: "http://127.0.0.1:11434",
  model: "qwen2.5",
};

const DEFAULT_SETTINGS: AiSettings = {
  version: 1,
  activeProvider: "ollama",
  providers: [DEFAULT_PROVIDER],
  roles: {
    chat: { provider: "ollama", model: "qwen2.5" },
    translate: { provider: "ollama", model: "qwen2.5" },
    vision: { provider: "ollama", model: "qwen2.5" },
  },
};

const DEFAULT_TEXT_STYLE: TextStyle = {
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
  bgColor: "#ffffff",
  bgAlpha: 0,
  padding: 10,
  verticalAlign: "middle",
  autoFit: true,
  underline: false,
  letterSpacing: 0,
};

const TOOL_DEFS = [
  {
    type: "function",
    function: {
      name: "crop_banner",
      description:
        "Обрезать рекламную шапку или подвал ленты на указанное число пикселей.",
      parameters: {
        type: "object",
        properties: {
          top_px: { type: "number", description: "Сколько пикселей срезать сверху" },
          bottom_px: { type: "number", description: "Сколько пикселей срезать снизу" },
        },
        required: ["top_px", "bottom_px"],
      },
    },
  },
  {
    type: "function",
    function: {
      name: "translate_selection",
      description:
        "Распознать и перевести выделенный на холсте бабл. Требуется выделение рамкой.",
      parameters: { type: "object", properties: {} },
    },
  },
  {
    type: "function",
    function: {
      name: "insert_text_bubble",
      description: "Вставить переведённый текст в выделенный бабл на холсте.",
      parameters: {
        type: "object",
        properties: {
          text: { type: "string", description: "Текст перевода" },
          style: {
            type: "string",
            description: "Стиль: dialog, thought или shout",
          },
        },
        required: ["text"],
      },
    },
  },
  {
    type: "function",
    function: {
      name: "export_chapter",
      description: "Запустить умную нарезку главы и собрать ZIP-архив.",
      parameters: {
        type: "object",
        properties: {
          max_height: { type: "number", description: "Максимальная высота куска" },
          zip: { type: "boolean", description: "Упаковать в ZIP" },
        },
      },
    },
  },
];

const newId = () =>
  typeof crypto !== "undefined" && "randomUUID" in crypto
    ? crypto.randomUUID()
    : Math.random().toString(36).slice(2);

const sanitizeName = (value: string) =>
  (value || "chapter").replace(/[^\p{L}\p{N}_-]+/gu, "_").slice(0, 60) || "chapter";

function EditorApp() {
  const [initialSettings] = useState<AppSettings>(() => loadSettings());
  const [doc, setDoc] = useState<DocInfo | null>(null);
  const [pages, setPages] = useState<PageInfo[]>([]);
  const [activePage, setActivePage] = useState(0);
  const [recursiveImport, setRecursiveImport] = useState(false);
  const [importErrors, setImportErrors] = useState<string[]>([]);
  const [importWarnings, setImportWarnings] = useState<string[]>([]);
  const [items, setItems] = useState<Item[]>([]);
  const [tool, setTool] = useState<Tool>(initialSettings.tool);
  const [brush, setBrush] = useState<BrushSettings>(initialSettings.brush);
  const [textPresets, setTextPresets] = useState<TextPreset[]>(() =>
    initialSettings.textPresets.map(clonePreset)
  );
  const [compareMode, setCompareMode] = useState(false);
  const [textStyle, setTextStyle] = useState<TextStyle>({
    ...DEFAULT_TEXT_STYLE,
    ...initialSettings.textStyle,
  });
  const [shapeStyle, setShapeStyle] = useState<ShapeStyle>(DEFAULT_SHAPE_STYLE);
  const [selection, setSelection] = useState<Selection | null>(null);
  const [maskPoints, setMaskPoints] = useState<number[][]>([]);
  const [layers, setLayers] = useState<LayersState>({
    original: true,
    clean: true,
    shapes: true,
    text: true,
  });
  const [rev, setRev] = useState(0);
  const [zoom, setZoom] = useState(1);
  const [history, setHistory] = useState<HistoryState>({ entries: [], index: 0 });
  const [selectedIds, setSelectedIds] = useState<string[]>([]);
  const [groups, setGroups] = useState<ItemGroup[]>([]);
  const [versions, setVersions] = useState<ProjectVersion[]>([]);
  const [ocrRegions, setOcrRegions] = useState<OcrRegion[]>([]);
  const [translations, setTranslations] = useState<TranslationItem[]>([]);
  const [glossary, setGlossary] = useState<GlossaryEntry[]>([]);
  const [ocrStatus, setOcrStatus] = useState<OcrStatus | null>(null);
  const [ocrProgress, setOcrProgress] = useState<OcrProgress | null>(null);
  const [ocrBusy, setOcrBusy] = useState(false);
  // OCR tool: the selected rectangle (page-local, pixels), its recognition
  // result, the chosen language and the editable text. This state survives
  // switching tools or pages so a recognition is never lost by accident.
  const [ocrToolLang, setOcrToolLang] = useState<string>("chi_auto+eng");
  const [ocrRegionBusy, setOcrRegionBusy] = useState(false);
  const [ocrRegionProgress, setOcrRegionProgress] = useState<{
    done: number;
    total: number;
  } | null>(null);
  const ocrRegionCancelRef = useRef(false);
  const [ocrToolResult, setOcrToolResult] = useState<OcrRegionResult | null>(null);
  const [ocrToolError, setOcrToolError] = useState<string | null>(null);
  const [ocrToolBusy, setOcrToolBusy] = useState(false);
  const [ocrToolText, setOcrToolText] = useState<string>("");
  const [selectedRegionId, setSelectedRegionId] = useState<string | null>(null);
  const [translateBusy, setTranslateBusy] = useState(false);
  const [translateProgress, setTranslateProgress] = useState<{ done: number; total: number } | null>(null);
  const [cleanProgress, setCleanProgress] = useState<{ done: number; total: number } | null>(null);
  const [splitView, setSplitView] = useState(false);
  const [splitKey, setSplitKey] = useState(0);
  const [viewWindows, setViewWindows] = useState<WindowDescriptor[]>([]);
  const [activeWindowId, setActiveWindowId] = useState("main");
  const [windowsPanelOpen, setWindowsPanelOpen] = useState(false);
  const [workspaces, setWorkspaces] = useState<Workspace[]>(() => loadWorkspaces());
  const [workspacesLoaded, setWorkspacesLoaded] = useState(false);
  const [activeWorkspaceId, setActiveWorkspaceId] = useState<string | null>(null);
  const [workspaceOfferId, setWorkspaceOfferId] = useState<string | null>(null);
  const workspaceOfferCheckedRef = useRef(false);
  const [closePromptOpen, setClosePromptOpen] = useState(false);
  const [closingApp, setClosingApp] = useState(false);
  const windowActionsRef = useRef<{
    open: (kind: ViewerKind) => void;
    closeActive: () => void;
    cycle: () => void;
    toggleSync: (key: "zoom" | "pan" | "scroll" | "page") => void;
  }>({
    open: () => undefined,
    closeActive: () => undefined,
    cycle: () => undefined,
    toggleSync: () => undefined,
  });
  const [pageY, setPageY] = useState<number | null>(null);
  const [theme, setTheme] = useState<ThemeMode>(() => loadTheme());
  const [targetLanguage, setTargetLanguage] = useState(
    initialSettings.targetLanguage
  );
  const targetLanguageRef = useRef(targetLanguage);
  useEffect(() => {
    targetLanguageRef.current = targetLanguage;
  }, [targetLanguage]);
  const [contextLevel, setContextLevel] = useState<ContextLevel>(
    initialSettings.contextLevel
  );
  const contextLevelRef = useRef(contextLevel);
  const [aiInstructions, setAiInstructions] = useState(
    initialSettings.aiInstructions
  );
  const aiInstructionsRef = useRef(aiInstructions);
  const [activeProfileId, setActiveProfileId] = useState<string | null>(
    initialSettings.activeProfileId
  );
  const [profiles, setProfiles] = useState<MangaProfile[]>(() => loadProfiles());
  useEffect(() => {
    contextLevelRef.current = contextLevel;
    aiInstructionsRef.current = aiInstructions;
  }, [contextLevel, aiInstructions]);
  const [recovery, setRecovery] = useState<RecoveryInfo | null>(null);
  const [pendingRecovery, setPendingRecovery] = useState<api.DocRecovery[] | null>(null);
  const [projectPath, setProjectPath] = useState<string | null>(null);
  const [meta, setMeta] = useState<Record<string, unknown>>({});
  const [dirty, setDirty] = useState(false);
  const dirtyRef = useRef(dirty);
  dirtyRef.current = dirty;
  // Workspace state mirrors used to persist per-document view state.
  const zoomRef = useRef(1);
  const splitViewRef = useRef(false);
  const compareModeRef = useRef(false);
  const [documentEpoch, setDocumentEpoch] = useState(0);
  const savedOnLoadRef = useRef(true);
  const [pendingUnsaved, setPendingUnsaved] = useState<{
    action: string;
    run: () => void | Promise<void>;
  } | null>(null);
  const [unsavedBusy, setUnsavedBusy] = useState(false);
  const [busy, setBusy] = useState<string | null>(null);
  const [toast, setToast] = useState<string | null>(null);
  const [rightTab, setRightTab] = useState<
    | "layers"
    | "properties"
    | "history"
    | "pages"
    | "tools"
    | "objects"
    | "ocr"
    | "translate"
    | "ai"
    | "chapter"
    | "export"
    | "mt"
  >(() => {
    const saved = initialSettings.panels.rightTab;
    const valid = [
      "layers", "properties", "history", "pages", "tools",
      "objects", "ocr", "translate", "ai", "chapter", "export",
    ];
    return (valid.includes(saved) ? saved : "layers") as
      | "layers" | "properties" | "history" | "pages" | "tools"
      | "objects" | "ocr" | "translate" | "ai" | "chapter" | "export";
  });
  const [settingsOpen, setSettingsOpen] = useState(false);
  const [parserOpen, setParserOpen] = useState(false);
  const [analysisOpen, setAnalysisOpen] = useState(false);
  const [hotkeysOpen, setHotkeysOpen] = useState(false);
  const [mode, setMode] = useState<InteractionMode>("idle");
  const [editingTextId, setEditingTextId] = useState<string | null>(null);
  const [layerList, setLayerList] = useState<Layer[]>(() => DEFAULT_LAYERS.map((layer) => ({ ...layer })));
  const [activeLayerId, setActiveLayerId] = useState<string>(TEXT_LAYER_ID);
  const [scrollMetrics, setScrollMetrics] = useState({
    offset: 0,
    total: 0,
    viewport: 0,
  });
  const [cropRect, setCropRect] = useState<Selection | null>(null);
  const [cropAspect, setCropAspect] = useState(0);
  const [splitPreview, setSplitPreview] = useState<SplitPreview | null>(null);
  const [contextMenu, setContextMenu] = useState<{
    x: number;
    y: number;
    screenX: number;
    screenY: number;
    itemId?: string;
  } | null>(null);
  // Right-click on a tool rail button opens that tool's parameters at the
  // pointer. Kept separate from the canvas context menu so the two never
  // fight over the same state.
  const [toolMenu, setToolMenu] = useState<{ x: number; y: number; tool: Tool } | null>(null);
  // Text handed from the OCR panel to the text translator; the nonce forces a
  // reload even when the same text is sent twice.
  const [translatorSeed, setTranslatorSeed] = useState<{ text: string; nonce: number } | null>(null);
  const [selectedPageIndices, setSelectedPageIndices] = useState<number[]>([]);
  const [rightWidth, setRightWidth] = useState<number>(() => {
    const saved = Number(localStorage.getItem("zps-right-width"));
    return Number.isFinite(saved) && saved >= 260 ? saved : 380;
  });
  const [rightCollapsed, setRightCollapsed] = useState<boolean>(
    () => localStorage.getItem("zps-right-collapsed") === "1"
  );
  const [uiScale, setUiScale] = useState<number>(() => {
    const saved = Number(localStorage.getItem("zps-ui-scale"));
    return Number.isFinite(saved) && saved >= 0.75 && saved <= 1.5 ? saved : 1;
  });
  const [showGrid, setShowGrid] = useState(initialSettings.grid.enabled);
  const [gridSize, setGridSize] = useState(initialSettings.grid.size);
  const [showPageBounds, setShowPageBounds] = useState(true);
  const [showOcr, setShowOcr] = useState(true);
  const [guides, setGuides] = useState<{ horizontal: number[]; vertical: number[] }>({
    horizontal: [],
    vertical: [],
  });

  useEffect(() => {
    saveSettings({
      version: SETTINGS_VERSION,
      tool,
      brush,
      fillTolerance: brush.fillTolerance,
      textStyle,
      grid: { enabled: showGrid, size: gridSize, snap: false },
      panels: { rightTab, showPageStrip: true },
      theme,
      textPresets,
      targetLanguage,
      contextLevel,
      aiInstructions,
      activeProfileId,
    });
  }, [
    tool,
    brush,
    textStyle,
    showGrid,
    gridSize,
    rightTab,
    theme,
    textPresets,
    targetLanguage,
    contextLevel,
    aiInstructions,
    activeProfileId,
  ]);
  const [provider, setProvider] = useState<ProviderConfig>(DEFAULT_PROVIDER);
  const [aiSettings, setAiSettings] = useState<AiSettings>(DEFAULT_SETTINGS);
  const [keyStatus, setKeyStatus] = useState<Record<string, boolean>>({});
  const [agentMode, setAgentMode] = useState(
    () => localStorage.getItem(AGENT_KEY) !== "0"
  );
  useEffect(() => {
    if (agentMode && !supportsAgentMode(provider.kind)) setAgentMode(false);
  }, [agentMode, provider.kind]);
  const [fonts, setFonts] = useState<string[]>(["DejaVu Sans"]);
  const [messages, setMessages] = useState<ChatMessage[]>([]);
  const [chatBusy, setChatBusy] = useState(false);
  const [chatStatus, setChatStatus] = useState("");
  const [exportResult, setExportResult] = useState<ExportResult | null>(null);
  const [exportSettings, setExportSettings] = useState<ExportSettings>({
    directory: "",
    maxHeight: 4000,
    quality: 92,
    zip: false,
    format: "zip",
    scale: 1,
    scope: "chapter",
    pageFrom: 1,
    pageTo: 1,
  });
  const [lastTranslation, setLastTranslation] = useState("");
  const [lastTranslationRect, setLastTranslationRect] = useState<Selection | null>(null);

  const canvasRef = useRef<CanvasHandle>(null);
  const itemsRef = useRef(items);
  const selectionRef = useRef(selection);
  const maskRef = useRef(maskPoints);
  const historyRef = useRef(history);
  const providerRef = useRef(provider);
  const agentRef = useRef(agentMode);
  const docRef = useRef(doc);
  const exportRef = useRef(exportSettings);
  const textStyleRef = useRef(textStyle);
  const brushRef = useRef(brush);
  const selectedIdsRef = useRef(selectedIds);
  const groupsRef = useRef(groups);
  const versionsRef = useRef(versions);
  const ocrRegionsRef = useRef(ocrRegions);
  const translationsRef = useRef(translations);
  const glossaryRef = useRef(glossary);
  const projectPathRef = useRef(projectPath);
  const lastTranslationRef = useRef(lastTranslation);
  const lastTranslationRectRef = useRef(lastTranslationRect);
  const messagesRef = useRef(messages);
  const layersRef = useRef(layers);
  const metaRef = useRef(meta);
  const activePageRef = useRef(activePage);
  const pagesRef = useRef(pages);
  const layerListRef = useRef(layerList);
  const activeLayerIdRef = useRef(activeLayerId);
  const editingTextIdRef = useRef(editingTextId);
  const textEditBeforeRef = useRef<Item[] | null>(null);
  const textEditBeforeTranslationsRef = useRef<TranslationItem[] | null>(null);
  const textEditBeforeOcrRef = useRef<OcrRegion[] | null>(null);
  const textEditBeforeGroupsRef = useRef<ItemGroup[] | null>(null);
  const textEditOriginalRef = useRef<string>("");
  const textEditIsNewRef = useRef(false);
  const savedStateRef = useRef<{ index: number; signature: string } | null>(null);
  /** Set while a document switch is restoring per-document state, so the
   *  document effect must not overwrite the restored saved signature. */
  const restoringDocRef = useRef(false);

  itemsRef.current = items;
  selectionRef.current = selection;
  maskRef.current = maskPoints;
  historyRef.current = history;
  providerRef.current = provider;
  agentRef.current = agentMode;
  docRef.current = doc;
  exportRef.current = exportSettings;
  textStyleRef.current = textStyle;
  brushRef.current = brush;
  selectedIdsRef.current = selectedIds;
  groupsRef.current = groups;
  versionsRef.current = versions;
  ocrRegionsRef.current = ocrRegions;
  translationsRef.current = translations;
  glossaryRef.current = glossary;
  projectPathRef.current = projectPath;
  lastTranslationRef.current = lastTranslation;
  lastTranslationRectRef.current = lastTranslationRect;
  messagesRef.current = messages;
  layersRef.current = layers;
  metaRef.current = meta;
  activePageRef.current = activePage;
  pagesRef.current = pages;
  layerListRef.current = layerList;
  activeLayerIdRef.current = activeLayerId;
  editingTextIdRef.current = editingTextId;
  zoomRef.current = zoom;
  splitViewRef.current = splitView;
  compareModeRef.current = compareMode;

  const documentSignature = useCallback(
    () =>
      JSON.stringify({
        items: itemsRef.current,
        groups: groupsRef.current,
        ocr: ocrRegionsRef.current,
        translations: translationsRef.current,
        layers: layerListRef.current,
        glossary: glossaryRef.current,
        versions: versionsRef.current,
        meta: metaRef.current,
      }),
    []
  );

  const markSaved = useCallback(() => {
    savedStateRef.current = {
      index: historyRef.current.index,
      signature: documentSignature(),
    };
    // Saving ends the current coalescing transaction: a later edit must not
    // merge into the entry that is now the saved state.
    coalesceRef.current = null;
    setDirty(false);
  }, [documentSignature]);

  useEffect(() => {
    if (!doc) return;
    if (restoringDocRef.current) {
      // A document switch restored the saved signature for this document.
      restoringDocRef.current = false;
      coalesceRef.current = null;
      return;
    }
    // A new/open document starts from a clean saved signature. Recovered
    // autosave is intentionally dirty until the user saves it, so its saved
    // reference stays null: undoing an edit must not make recovery look saved.
    savedStateRef.current = savedOnLoadRef.current
      ? {
          index: historyRef.current.index,
          signature: documentSignature(),
        }
      : null;
    savedOnLoadRef.current = true;
    coalesceRef.current = null;
  }, [documentEpoch, documentSignature]);

  const selectedItem = useMemo(() => {
    const id = selectedIds[selectedIds.length - 1];
    return items.find((item) => item.id === id) ?? null;
  }, [items, selectedIds]);

  const layerLookup = useMemo(() => layerMap(layerList), [layerList]);
  const selectableItems = useMemo(
    () => items.filter((item) => itemIsVisible(item, layerLookup) && !itemIsLocked(item, layerLookup)),
    [items, layerLookup]
  );
  const renderItems = useMemo(
    () => sortItemsByLayer(items.filter((item) => itemIsVisible(item, layerLookup)), layerList),
    [items, layerList, layerLookup]
  );
  const renderItemsRef = useRef(renderItems);
  renderItemsRef.current = renderItems;
  const viewWindowsRef = useRef(viewWindows);
  viewWindowsRef.current = viewWindows;
  const layerOpacity = useMemo(
    () => new Map(layerList.map((layer) => [layer.id, layer.opacity])),
    [layerList]
  );
  const selectedPage = pages[activePage];
  const selectedPageIndicesForOps = useMemo(
    () => selectedPageIndices.filter((index) => index < pages.length),
    [selectedPageIndices, pages.length]
  );

  const notify = useCallback((text: string) => setToast(text), []);

  useEffect(() => {
    if (!toast) return;
    const timer = setTimeout(() => setToast(null), 5000);
    return () => clearTimeout(timer);
  }, [toast]);

  useEffect(() => {
    localStorage.setItem(AGENT_KEY, agentMode ? "1" : "0");
  }, [agentMode]);

  // OCR is page-local, so a rectangle drawn on one page must not be applied to
  // another after the active page changes. Crop/rect rectangles are
  // document-space and may span pages on purpose, so they are kept.
  const prevPageForSelectionRef = useRef(activePage);
  useEffect(() => {
    if (!shouldResetSelectionOnPageChange(prevPageForSelectionRef.current, activePage)) return;
    prevPageForSelectionRef.current = activePage;
    if (tool === "ocr") {
      setCropRect(null);
    }
    setSplitPreview(null);
    setMode("idle");
  }, [activePage, tool]);

  // Keyboard scrolling (Home/End/PageUp/PageDown) moves the canvas without
  // touching `activePage`; page-local tools would then act on the old page.
  useEffect(() => {
    if (splitView) return;
    const next = pageIndexAtViewportCenter(
      pages,
      scrollMetrics.offset,
      scrollMetrics.viewport,
      zoom
    );
    if (next === null || next === activePage) return;
    setActivePage(next);
    setPageY(pages[next].y);
  }, [activePage, pages, scrollMetrics.offset, scrollMetrics.viewport, splitView, zoom]);

  useEffect(() => {
    api
      .aiSettingsLoad()
      .then(async (settings) => {
        setAiSettings(settings);
        const active =
          settings.providers.find((item) => item.id === settings.activeProvider) ??
          settings.providers[0];
        if (active) {
          providerRef.current = active;
          setProvider(active);
        }
        const statuses: Record<string, boolean> = {};
        await Promise.all(
          settings.providers.map(async (item) => {
            statuses[item.id] = await api.aiKeyStatus(item.id).catch(() => false);
          })
        );
        setKeyStatus(statuses);
      })
      .catch((error) =>
        notify(`Не удалось загрузить настройки ИИ: ${String(error)}`)
      );
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, []);

  useEffect(() => {
    const boot = async () => {
      try {
        const pending = await api.docRecoveryList();
        const recoverable = pending.filter((entry) => entry.valid);
        if (recoverable.length) {
          setPendingRecovery(pending);
          return;
        }
      } catch {
        // multi-document recovery check must not block startup
      }
      try {
        const info = await api.recoveryStatus();
        if (info.pending) {
          setRecovery(info);
          return;
        }
      } catch {
        // recovery check must not block startup
      }
      try {
        const paths = await api.startupPaths();
        for (const path of paths) {
          try {
            const action = resolveStartupAction(path);
            if (action === "project") await openProjectAt(path);
            else await openChapterAt(path, false, action === "archive");
            // Let React flush state/refs before the next open so per-document
            // snapshots are captured under the correct docId.
            await new Promise((resolve) => setTimeout(resolve, 30));
          } catch (error) {
            notify(`Не удалось открыть ${path}: ${String(error)}`);
          }
        }
      } catch {
        // no startup paths
      }
    };
    void boot();
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, []);

  useEffect(() => {
    const timer = setTimeout(() => {
      void checkForUpdates(notify);
    }, 8000);
    return () => clearTimeout(timer);
  }, [notify]);

  useEffect(() => {
    api
      .listFonts()
      .then((list) => {
        if (!list.length) return;
        setFonts(list);
        const preferred = list.includes("DejaVu Sans") ? "DejaVu Sans" : list[0];
        setTextStyle((previous) => ({ ...previous, fontFamily: preferred }));
      })
      .catch(() => undefined);
  }, []);

  /**
   * Rapid edits of the same property (dragging a font-size slider) must produce
   * one undo step, not fifty. A new history entry is coalesced into the previous
   * one when it touches the same item with the same label within a short window.
   */
  const coalesceRef = useRef<{ key: string; at: number; index: number } | null>(null);

  // ---- Multi-document tabs (see src-tauri/src/documents.rs) ----
  const [docId, setDocId] = useState<string>("main");
  const [docTabs, setDocTabs] = useState<DocTab[]>([]);
  const [tabCloseConfirm, setTabCloseConfirm] = useState<{ id: string; title: string } | null>(
    null
  );
  const docIdRef = useRef(docId);
  docIdRef.current = docId;
  /** Current document generation; bumped on open/new/switch so stale AI results
   *  from a previous generation are rejected. */
  const documentEpochRef = useRef(0);
  documentEpochRef.current = documentEpoch;
  /** Request ids already applied, to reject duplicate application. */
  const appliedRequestsRef = useRef<Set<string>>(new Set());
  const docTabsRef = useRef(docTabs);
  docTabsRef.current = docTabs;
  const kindByIdRef = useRef<Map<string, DocTab["kind"]>>(new Map());
  const snapshotsRef = useRef<Map<string, EditorSnapshot>>(new Map());
  // Forward reference to guardDirty (declared later); keeps requestCloseDoc
  // above it in the component without a use-before-init dependency array.
  const guardDirtyRef = useRef<(action: string, run: () => void | Promise<void>) => void>(
    () => {}
  );
  // Forward reference to autosaveDirtyDocs (defined later) so switchToDoc can
  // flush the outgoing document before switching.
  const autosaveDirtyRef = useRef<() => Promise<void>>(async () => {});
  const persistSessionRef = useRef<() => void>(() => {});

  const captureSnapshot = useCallback(
    (): EditorSnapshot => ({
      items: itemsRef.current,
      groups: groupsRef.current,
      layerList: layerListRef.current,
      activeLayerId: activeLayerIdRef.current,
      ocr: ocrRegionsRef.current,
      translations: translationsRef.current,
      glossary: glossaryRef.current,
      versions: versionsRef.current,
      meta: metaRef.current,
      layers: layersRef.current,
      history: historyRef.current,
      projectPath: projectPathRef.current,
      activePage: activePageRef.current,
      pageY: pageY,
      selection: selectionRef.current,
      selectedIds: selectedIdsRef.current,
      zoom: zoomRef.current,
      splitView: splitViewRef.current,
      compareMode: compareModeRef.current,
      dirty: dirtyRef.current,
      saved: savedStateRef.current,
    }),
    [pageY]
  );

  const applySnapshot = useCallback((snap: EditorSnapshot) => {
    restoringDocRef.current = true;
    setItems(snap.items);
    itemsRef.current = snap.items;
    setGroups(snap.groups);
    groupsRef.current = snap.groups;
    setLayerList(snap.layerList);
    layerListRef.current = snap.layerList;
    setActiveLayerId(snap.activeLayerId);
    activeLayerIdRef.current = snap.activeLayerId;
    setOcrRegions(snap.ocr);
    ocrRegionsRef.current = snap.ocr;
    setTranslations(snap.translations);
    translationsRef.current = snap.translations;
    setGlossary(snap.glossary);
    glossaryRef.current = snap.glossary;
    setVersions(snap.versions);
    versionsRef.current = snap.versions;
    setMeta(snap.meta);
    metaRef.current = snap.meta;
    setLayers(snap.layers);
    layersRef.current = snap.layers;
    setHistory(snap.history);
    historyRef.current = snap.history;
    setProjectPath(snap.projectPath);
    projectPathRef.current = snap.projectPath;
    setActivePage(snap.activePage);
    activePageRef.current = snap.activePage;
    setPageY(snap.pageY);
    setSelection(snap.selection);
    selectionRef.current = snap.selection;
    setSelectedIds(snap.selectedIds);
    selectedIdsRef.current = snap.selectedIds;
    setZoom(snap.zoom);
    zoomRef.current = snap.zoom;
    canvasRef.current?.setZoom(snap.zoom);
    setSplitView(snap.splitView);
    splitViewRef.current = snap.splitView;
    setCompareMode(snap.compareMode);
    compareModeRef.current = snap.compareMode;
    savedStateRef.current = snap.saved;
    setDirty(snap.dirty);
    dirtyRef.current = snap.dirty;
    setDocumentEpoch((value) => value + 1);
  }, []);

  const syncActiveDocInfo = useCallback(async () => {
    const info = await api.documentInfo();
    docRef.current = info;
    setDoc(info);
    const pageInfos = info.pages_info ?? [];
    setPages(pageInfos);
    pagesRef.current = pageInfos;
    setRev(info.rev);
    return info;
  }, []);

  const registerDocumentTab = useCallback(
    (id: string, title: string, kind: DocTab["kind"]) => {
      kindByIdRef.current.set(id, kind);
      setDocTabs((previous) => upsertTab(previous, { id, title, kind, dirty: false }));
      // Update the ref synchronously so a following open/switch in the same
      // tick (multi-path startup) captures the snapshot under the right id.
      docIdRef.current = id;
      setDocId(id);
    },
    []
  );

  /** Capture the live editor's vector state into its tab before it is replaced. */
  const stashCurrentDocSnapshot = useCallback(() => {
    if (!docRef.current) return;
    const id = docIdRef.current;
    // Never create a phantom tab before any document id is assigned.
    if (id === "main") return;
    const title = docRef.current.title;
    const kind = kindByIdRef.current.get(id) ?? "chapter";
    const snap = captureSnapshot();
    snapshotsRef.current.set(id, snap);
    setDocTabs((previous) => upsertTab(previous, { id, title, kind, dirty: snap.dirty }));
  }, [captureSnapshot]);

  /** Sync the frontend to the document the backend just activated. */
  const adoptActiveDoc = useCallback(
    async (id: string) => {
      await syncActiveDocInfo();
      const snap = snapshotsRef.current.get(id);
      if (snap) applySnapshot(snap);
      docIdRef.current = id;
      setDocId(id);
    },
    [syncActiveDocInfo, applySnapshot]
  );

  const switchToDoc = useCallback(
    async (id: string) => {
      if (id === docIdRef.current) return;
      stashCurrentDocSnapshot();
      try {
        // Flush the outgoing document's autosave before switching so an
        // unsaved document survives a later crash even if it is not active.
        await autosaveDirtyRef.current();
        await api.docActivate(id);
        await adoptActiveDoc(id);
        api
          .docRegistryStats()
          .then((stats) =>
            notify(
              `Память: открыто ${stats.open}, резидентно ${stats.residentInactive}, выгружено ${stats.evicted}`
            )
          )
          .catch(() => undefined);
      } catch (error) {
        notify(`Не удалось переключить документ: ${String(error)}`);
      }
    },
    [stashCurrentDocSnapshot, adoptActiveDoc, notify]
  );

  const finishCloseDoc = useCallback(
    async (id: string) => {
      try {
        await api.docClose(id);
      } catch (error) {
        notify(`Не удалось закрыть документ: ${String(error)}`);
        return;
      }
      snapshotsRef.current.delete(id);
      kindByIdRef.current.delete(id);
      // Closing discards this document's recovery snapshot (whether it was
      // saved or the user chose "close without saving").
      void api.docDiscardAutosave(id).catch(() => undefined);
      setDocTabs((previous) => removeTab(previous, id));
      if (id !== docIdRef.current) return;
      // Backend already activated another document (or none). Follow its choice.
      const list = await api.docList().catch(() => []);
      const active = list.find((entry) => entry.active);
      if (active) {
        await adoptActiveDoc(active.id);
      } else {
        docRef.current = null;
        setDoc(null);
        setPages([]);
        pagesRef.current = [];
        setDocId("main");
        setDirty(false);
        dirtyRef.current = false;
      }
    },
    [adoptActiveDoc, notify]
  );

  const requestCloseDoc = useCallback(
    (id: string) => {
      const tab = docTabsRef.current.find((entry) => entry.id === id);
      const isActive = id === docIdRef.current;
      const isDirty = isActive ? dirtyRef.current : Boolean(tab?.dirty);
      if (!isDirty) {
        void finishCloseDoc(id);
        return;
      }
      if (isActive) {
        guardDirtyRef.current("закрыть документ", () => finishCloseDoc(id));
      } else {
        setTabCloseConfirm({ id, title: tab?.title ?? "Документ" });
      }
    },
    [finishCloseDoc]
  );


  const pushHistory = useCallback((entry: HistoryEntry) => {
    setHistory((previous) => {
      const next = pushHistoryState(previous, entry);
      historyRef.current = next;
      return next;
    });
  }, []);

  const updateItems = useCallback(
    (next: Item[], label: string, nextGroups?: ItemGroup[], nextLayers?: Layer[]) => {
      const before = itemsRef.current;
      const beforeGroups = groupsRef.current;
      const afterGroups = nextGroups ?? beforeGroups;
      const beforeLayers = layerListRef.current;
      const afterLayers = nextLayers ?? beforeLayers;
      const normalized = normalizeItemLayers(next, afterLayers);
      const unchanged =
        JSON.stringify(before) === JSON.stringify(normalized) &&
        JSON.stringify(beforeGroups) === JSON.stringify(afterGroups) &&
        JSON.stringify(beforeLayers) === JSON.stringify(afterLayers);
      if (unchanged) return;
      pushHistory({
        type: "vector",
        before,
        after: normalized,
        beforeGroups,
        afterGroups,
        beforeLayers,
        afterLayers,
        label,
      });
      itemsRef.current = normalized;
      setItems(normalized);
      if (nextGroups) {
        groupsRef.current = nextGroups;
        setGroups(nextGroups);
      }
      if (nextLayers) {
        layerListRef.current = nextLayers;
        setLayerList(nextLayers);
      }
      setDirty(true);
    },
    [pushHistory]
  );

  const updateLayers = useCallback(
    (next: Layer[], label: string) => {
      const beforeLayers = layerListRef.current;
      if (JSON.stringify(beforeLayers) === JSON.stringify(next)) return;
      pushHistory({
        type: "vector",
        before: itemsRef.current,
        after: itemsRef.current,
        beforeGroups: groupsRef.current,
        afterGroups: groupsRef.current,
        beforeLayers,
        afterLayers: next,
        label,
      });
      layerListRef.current = next;
      setLayerList(next);
      setDirty(true);
    },
    [pushHistory]
  );

  /**
   * Applies a mixed editor change (objects, groups, OCR, translations) as one
   * undoable step. Layers are kept as-is; item layer ids are normalized against
   * the current layer list.
   */
  const commitContent = useCallback(
    (
      next: {
        items?: Item[];
        groups?: ItemGroup[];
        ocr?: OcrRegion[];
        translations?: TranslationItem[];
      },
      label: string,
      coalesceKey?: string
    ) => {
      const beforeItems = itemsRef.current;
      const beforeGroups = groupsRef.current;
      const beforeOcr = ocrRegionsRef.current;
      const beforeTranslations = translationsRef.current;
      const afterItems = normalizeItemLayers(
        next.items ?? beforeItems,
        layerListRef.current
      );
      const afterGroups = next.groups ?? pruneGroups(beforeGroups, afterItems);
      const afterOcr = next.ocr ?? beforeOcr;
      const afterTranslations = next.translations ?? beforeTranslations;
      const unchanged =
        JSON.stringify(beforeItems) === JSON.stringify(afterItems) &&
        JSON.stringify(beforeGroups) === JSON.stringify(afterGroups) &&
        JSON.stringify(beforeOcr) === JSON.stringify(afterOcr) &&
        JSON.stringify(beforeTranslations) === JSON.stringify(afterTranslations);
      if (unchanged) return false;
      const now = Date.now();
      const state = historyRef.current;
      const previousEntry =
        state.index > 0 ? state.entries[state.index - 1] : undefined;
      const entryIndex = state.index + 1;
      const coalescing = coalesceKey
        ? shouldCoalesce(
            coalesceRef.current,
            coalesceKey,
            now,
            previousEntry,
            state.index
          )
        : false;
      coalesceRef.current = coalesceKey
        ? { key: coalesceKey, at: now, index: entryIndex }
        : null;
      if (coalescing && previousEntry && previousEntry.type === "vector") {
        // Editing one OCR field keystroke-by-keystroke must stay a single undo
        // step; the previous entry already holds the pre-edit snapshot.
        const entries = state.entries.slice();
        entries[state.index - 1] = {
          ...previousEntry,
          after: afterItems,
          afterGroups,
          afterOcr,
          afterTranslations,
        };
        const updated = { entries, index: state.index };
        historyRef.current = updated;
        setHistory(updated);
      } else {
        pushHistory({
          type: "vector",
          before: beforeItems,
          after: afterItems,
          beforeGroups,
          afterGroups,
          beforeOcr,
          afterOcr,
          beforeTranslations,
          afterTranslations,
          label,
        });
      }
      itemsRef.current = afterItems;
      setItems(afterItems);
      groupsRef.current = afterGroups;
      setGroups(afterGroups);
      ocrRegionsRef.current = afterOcr;
      setOcrRegions(afterOcr);
      translationsRef.current = afterTranslations;
      setTranslations(afterTranslations);
      setDirty(true);
      return true;
    },
    [pushHistory]
  );

  /**
   * Re-read the document after a local raster edit.
   *
   * `rev` is deliberately *not* bumped here. It is the cache key for the whole
   * tile grid, so bumping it made every brush stroke drop and refetch the entire
   * viewport — including on undo, which then could not restore a stroke at all
   * because the tiles it had just refetched were already post-undo. The canvas
   * invalidates only the touched rectangle instead (see `invalidateTiles`).
   */
  const refreshDocument = useCallback(async () => {
    const info = await api.documentInfo();
    docRef.current = info;
    setDoc(info);
    return info;
  }, []);

  const afterRaster = useCallback(
    async (label: string) => {
      try {
        const info = await refreshDocument();
        pushHistory({ type: "raster", label });
        setDirty(true);
        // `rev` is no longer the tile-cache key, so a fresh edit has to drop the
        // tiles it touched or the stroke stays invisible until the next pan/zoom.
        // The backend just pushed an entry at `rev - 1`; ask for its rectangle and
        // fall back to a full invalidation for whole-image edits (clean_regions).
        const rect = await api.historyRect(info.rev - 1).catch(() => null);
        canvasRef.current?.invalidateTiles(tilesToInvalidate(rect));
        return info;
      } catch (error) {
        notify(String(error));
        return null;
      }
    },
    [notify, pushHistory, refreshDocument]
  );

  /**
   * `full` is a page operation: the strip geometry changed, so the selection and
   * the crop rectangle no longer make sense and must be dropped.
   *
   * `partial` is a local pixel edit (undo/redo of a brush stroke): the document
   * layout is untouched, so the user's selection, crop rectangle and active tool
   * survive. Resetting them on every undo is what made the editor feel like it
   * "loses state".
   */
  const applyDocInfo = useCallback((info: DocInfo, mode: "full" | "partial" = "full") => {
    docRef.current = info;
    setDoc(info);
    // `rev` keys the whole tile grid. A partial update (local patch undo/redo)
    // must not bump it, or the canvas refetches every tile and the patch refresh
    // becomes pointless; the caller invalidates the touched rectangle instead.
    if (mode === "full") setRev(info.rev);
    if (info.pages_info) {
      setPages(info.pages_info);
      setActivePage((previous) =>
        Math.min(previous, Math.max(0, (info.pages_info?.length ?? 1) - 1))
      );
    }
    if (mode === "full") {
      setSelection(null);
      setCropRect(null);
      setSplitPreview(null);
      setSelectedPageIndices([]);
    }
  }, []);

  const undo = useCallback(async () => {
    // A new undo step must never be merged into the entry we just undid.
    coalesceRef.current = null;
    const result = undoHistoryState(historyRef.current);
    if (!result) return;
    const entry = result.entry;
    try {
      if (entry.type === "vector" || entry.type === "raster-vector") {
        if (entry.type === "raster-vector") {
          let info: DocInfo | null = null;
          const steps = Math.max(1, entry.rasterSteps ?? 1);
          for (let step = 0; step < steps; step += 1) {
            info = await api.undoRaster();
            if (!info) throw new Error("Не удалось отменить растровое изменение");
          }
          applyDocInfo(info!);
        }
        itemsRef.current = entry.before;
        setItems(entry.before);
        if (entry.beforeGroups) {
          groupsRef.current = entry.beforeGroups;
          setGroups(entry.beforeGroups);
        }
        if (entry.type === "vector" && entry.beforeLayers) {
          layerListRef.current = entry.beforeLayers;
          setLayerList(entry.beforeLayers);
        }
        if (entry.beforeOcr) {
          ocrRegionsRef.current = entry.beforeOcr;
          setOcrRegions(entry.beforeOcr);
        }
        if (entry.beforeTranslations) {
          translationsRef.current = entry.beforeTranslations;
          setTranslations(entry.beforeTranslations);
        }
      } else {
        // A raster entry may be a local patch or a whole-page operation. Only
        // the patch case can be undone without refetching every tile, so ask
        // the backend for the rectangle first.
        const rect = await api.historyRect(historyRef.current.index - 1).catch(() => null);
        const info = await api.undoRaster();
        if (info) {
          applyDocInfo(info, rect ? "partial" : "full");
          if (rect) {
            canvasRef.current?.invalidateTiles({
              x: rect[0],
              y: rect[1],
              w: rect[2],
              h: rect[3],
            });
          }
        }
      }
      historyRef.current = result.state;
      setHistory(result.state);
      setDirty(
        isDirtyAfterHistory(
          savedStateRef.current,
          historyRef.current.index,
          documentSignature()
        )
      );
    } catch (error) {
      notify(`Не удалось отменить действие: ${String(error)}`);
    }
  }, [applyDocInfo, documentSignature, notify, refreshDocument]);

  const redo = useCallback(async () => {
    coalesceRef.current = null;
    const result = redoHistoryState(historyRef.current);
    if (!result) return;
    const entry = result.entry;
    try {
      if (entry.type === "vector" || entry.type === "raster-vector") {
        if (entry.type === "raster-vector") {
          let info: DocInfo | null = null;
          const steps = Math.max(1, entry.rasterSteps ?? 1);
          for (let step = 0; step < steps; step += 1) {
            info = await api.redoRaster();
            if (!info) throw new Error("Не удалось повторить растровое изменение");
          }
          applyDocInfo(info!);
        }
        itemsRef.current = entry.after;
        setItems(entry.after);
        if (entry.afterGroups) {
          groupsRef.current = entry.afterGroups;
          setGroups(entry.afterGroups);
        }
        if (entry.type === "vector" && entry.afterLayers) {
          layerListRef.current = entry.afterLayers;
          setLayerList(entry.afterLayers);
        }
        if (entry.afterOcr) {
          ocrRegionsRef.current = entry.afterOcr;
          setOcrRegions(entry.afterOcr);
        }
        if (entry.afterTranslations) {
          translationsRef.current = entry.afterTranslations;
          setTranslations(entry.afterTranslations);
        }
      } else {
        const rect = await api.historyRect(historyRef.current.index).catch(() => null);
        const info = await api.redoRaster();
        if (info) {
          applyDocInfo(info, rect ? "partial" : "full");
          if (rect) {
            canvasRef.current?.invalidateTiles({
              x: rect[0],
              y: rect[1],
              w: rect[2],
              h: rect[3],
            });
          }
        }
      }
      historyRef.current = result.state;
      setHistory(result.state);
      setDirty(
        isDirtyAfterHistory(
          savedStateRef.current,
          historyRef.current.index,
          documentSignature()
        )
      );
    } catch (error) {
      notify(`Не удалось повторить действие: ${String(error)}`);
    }
  }, [applyDocInfo, documentSignature, notify, refreshDocument]);

  const deleteSelected = useCallback(() => {
    const ids = selectedIdsRef.current;
    if (!ids.length) {
      notify("Выделите текст или фигуру на холсте");
      return;
    }
    const next = itemsRef.current.filter((item) => !ids.includes(item.id));
    const nextGroups = pruneGroups(groupsRef.current, next);
    const nextTranslations = detachTranslationsForDeletedItems(
      translationsRef.current,
      ids
    );
    if (nextTranslations === translationsRef.current) {
      updateItems(next, "Удаление объектов", nextGroups);
    } else {
      pushHistory({
        type: "vector",
        before: itemsRef.current,
        after: next,
        beforeGroups: groupsRef.current,
        afterGroups: nextGroups,
        beforeLayers: layerListRef.current,
        afterLayers: layerListRef.current,
        beforeTranslations: translationsRef.current,
        afterTranslations: nextTranslations,
        label: "Удаление объектов",
      });
      itemsRef.current = next;
      setItems(next);
      groupsRef.current = nextGroups;
      setGroups(nextGroups);
      translationsRef.current = nextTranslations;
      setTranslations(nextTranslations);
      setDirty(true);
    }
    setSelectedIds([]);
  }, [notify, pushHistory, updateItems]);

  const duplicateSelected = useCallback(() => {
    const ids = selectedIdsRef.current;
    if (!ids.length) {
      notify("Выделите объекты для дублирования");
      return;
    }
    const copies = itemsRef.current
      .filter((item) => ids.includes(item.id))
      .map((item) => ({ ...item, id: newId(), groupId: null, x: item.x + 24, y: item.y + 24 }));
    updateItems([...itemsRef.current, ...copies], "Дублирование объектов");
    setSelectedIds(copies.map((item) => item.id));
  }, [notify, updateItems]);

  const clipboardRef = useRef<Item[]>([]);

  /**
   * Copy shares the objects three ways:
   * - an internal list, so paste works inside the app even without clipboard
   *   permission (Tauri webviews can deny `navigator.clipboard`);
   * - the system clipboard as text, so the user can paste a text block into
   *   another app (and paste text from another app into a text block);
   * - a JSON marker, so a copy here can be pasted back after a reload.
   */
  const copySelected = useCallback(() => {
    const ids = selectedIdsRef.current;
    clipboardRef.current = itemsRef.current.filter((item) => ids.includes(item.id));
    if (!clipboardRef.current.length) return;
    const text = clipboardRef.current
      .map((item) => (item.kind === "text" ? (item as TextItem).text : ""))
      .filter(Boolean)
      .join("\n");
    const payload = JSON.stringify({ kind: "zps-items", items: clipboardRef.current });
    navigator.clipboard?.writeText(text || payload).catch(() => undefined);
    notify(
      clipboardRef.current.length === 1
        ? "Объект скопирован"
        : `Скопировано объектов: ${clipboardRef.current.length}`
    );
  }, [notify]);

  const cutSelected = useCallback(() => {
    if (!selectedIdsRef.current.length) {
      notify("Выделите объекты для вырезания");
      return;
    }
    copySelected();
    deleteSelected();
  }, [copySelected, deleteSelected, notify]);

  const beginTextEdit = useCallback(
    (
      item: TextItem,
      isNew = false,
      beforeOverride?: Item[],
      context?: {
        beforeTranslations?: TranslationItem[];
        beforeOcr?: OcrRegion[];
        beforeGroups?: ItemGroup[];
      }
    ) => {
      textEditBeforeRef.current = beforeOverride ?? itemsRef.current;
      textEditBeforeTranslationsRef.current = context?.beforeTranslations ?? null;
      textEditBeforeOcrRef.current = context?.beforeOcr ?? null;
      textEditBeforeGroupsRef.current = context?.beforeGroups ?? null;
      textEditOriginalRef.current = item.text;
      textEditIsNewRef.current = isNew;
      editingTextIdRef.current = item.id;
      setEditingTextId(item.id);
      setSelectedIds([item.id]);
      setMode("text-edit");
    },
    []
  );

  /**
   * Insert a text item and open the inline editor in one step. History is
   * recorded on commit, so cancelling a fresh insert leaves no orphan entry.
   */
  const insertItemAndEdit = useCallback(
    (
      item: TextItem,
      options?: { translations?: TranslationItem[] }
    ) => {
      const beforeItems = itemsRef.current;
      const beforeTranslations = translationsRef.current;
      const beforeOcr = ocrRegionsRef.current;
      const beforeGroups = groupsRef.current;
      const nextItems = normalizeItemLayers([...beforeItems, item], layerListRef.current);
      itemsRef.current = nextItems;
      setItems(nextItems);
      if (options?.translations) {
        translationsRef.current = options.translations;
        setTranslations(options.translations);
      }
      setDirty(true);
      beginTextEdit(item, true, beforeItems, {
        beforeTranslations,
        beforeOcr,
        beforeGroups,
      });
    },
    [beginTextEdit]
  );

  /** Create a text block with the given text on the current page. */
  const pasteTextBlock = useCallback(
    (text: string) => {
      const page = pagesRef.current[activePageRef.current];
      const x = 40;
      const y = (page?.y ?? 0) + 40;
      const item: TextItem = {
        id: newId(),
        kind: "text",
        x,
        y,
        w: 340,
        h: 160,
        rotation: 0,
        text,
        ...textStyleRef.current,
        layer: "text",
      };
      insertItemAndEdit(item);
      notify("Текст вставлен из буфера обмена");
    },
    [insertItemAndEdit, notify]
  );

  /**
   * Paste prefers objects copied inside the app; otherwise it takes plain text
   * from the system clipboard and creates a text block, which is the common
   * workflow (copy a translation from the browser, paste it on the page).
   */
  const pasteClipboard = useCallback(async () => {
    if (clipboardRef.current.length) {
      const copies = clipboardRef.current.map((item) => ({
        ...item,
        id: newId(),
        groupId: null,
        x: item.x + 32,
        y: item.y + 32,
      }));
      updateItems([...itemsRef.current, ...copies], "Вставка объектов");
      setSelectedIds(copies.map((item) => item.id));
      return;
    }
    let text = "";
    try {
      text = (await navigator.clipboard.readText()) || "";
    } catch {
      notify("Буфер обмена недоступен: скопируйте объект в редакторе");
      return;
    }
    if (!text.trim()) {
      notify("Буфер обмена пуст");
      return;
    }
    try {
      const parsed = JSON.parse(text) as { kind?: string; items?: Item[] };
      if (parsed.kind === "zps-items" && Array.isArray(parsed.items) && parsed.items.length) {
        const copies = parsed.items.map((item) => ({ ...item, id: newId(), groupId: null }));
        updateItems([...itemsRef.current, ...copies], "Вставка объектов");
        setSelectedIds(copies.map((item) => item.id));
        return;
      }
    } catch {
      // Not our JSON marker: treat it as plain text.
    }
    pasteTextBlock(text);
  }, [pasteTextBlock, updateItems]);

  const groupSelected = useCallback(() => {
    const result = groupSelection(itemsRef.current, selectedIdsRef.current, groupsRef.current);
    if (!result.group) {
      notify("Для группы нужно выбрать минимум два объекта");
      return;
    }
    updateItems(result.items, "Группировка", result.groups);
    setSelectedIds(result.group.itemIds);
  }, [notify, updateItems]);

  const ungroupSelected = useCallback(() => {
    const ids = groupsForSelection(itemsRef.current, selectedIdsRef.current);
    if (!ids.length) {
      notify("Выделенные объекты не входят в группу");
      return;
    }
    const result = ungroupSelection(itemsRef.current, groupsRef.current, ids);
    updateItems(result.items, "Разгруппировка", result.groups);
  }, [notify, updateItems]);

  const patchItem = useCallback(
    (id: string, patch: Record<string, unknown>, label: string) => {
      const key = `${id}:${Object.keys(patch).sort().join(",")}:${label}`;
      const now = Date.now();
      const state = historyRef.current;
      const previousEntry = state.index > 0 ? state.entries[state.index - 1] : undefined;
      const entryIndex = state.index + 1;
      const coalescing = shouldCoalesce(
        coalesceRef.current,
        key,
        now,
        previousEntry,
        state.index
      );
      coalesceRef.current = { key, at: now, index: entryIndex };

      if (coalescing && previousEntry && previousEntry.type === "vector") {
        // Replace the in-place state without pushing a new history entry: the
        // previous entry's `before` already holds the pre-drag state.
        const next = itemsRef.current.map((item) =>
          item.id === id ? ({ ...item, ...patch } as Item) : item
        );
        itemsRef.current = next;
        setItems(next);
        const entries = state.entries.slice();
        entries[state.index - 1] = { ...previousEntry, after: next };
        const updated = { entries, index: state.index };
        historyRef.current = updated;
        setHistory(updated);
        setDirty(true);
        return;
      }
      // Coalescing into a non-vector entry (a raster page operation, for
      // example) would drop this change from the history entirely, so a fresh
      // entry is pushed instead.

      updateItems(
        itemsRef.current.map((item) => (item.id === id ? ({ ...item, ...patch } as Item) : item)),
        label
      );
    },
    [updateItems]
  );

  const toggleVisible = useCallback(
    (id: string) => {
      const item = itemsRef.current.find((entry) => entry.id === id);
      if (!item) return;
      patchItem(id, { visible: item.visible === false }, "Видимость объекта");
    },
    [patchItem]
  );

  const toggleLock = useCallback(
    (id: string) => {
      const item = itemsRef.current.find((entry) => entry.id === id);
      if (!item) return;
      patchItem(id, { locked: item.locked !== true }, "Блокировка объекта");
      setSelectedIds((previous) => previous.filter((value) => value !== id));
    },
    [patchItem]
  );

  const renameItem = useCallback(
    (id: string, name: string) => patchItem(id, { name: name || undefined }, "Переименование"),
    [patchItem]
  );

  const setItemOpacity = useCallback(
    (id: string, value: number) => {
      const item = itemsRef.current.find((entry) => entry.id === id);
      if (!item) return;
      patchItem(id, { opacity: value }, "Прозрачность");
    },
    [patchItem]
  );

  const reorderOne = useCallback(
    (id: string, action: "up" | "down" | "front" | "back") => {
      const mapped =
        action === "up" ? "forward" : action === "down" ? "backward" : action;
      updateItems(reorderItems(itemsRef.current, [id], mapped), "Порядок объектов");
    },
    [updateItems]
  );

  const alignSelected = useCallback(
    (mode: AlignMode) => {
      updateItems(alignItems(itemsRef.current, selectedIdsRef.current, mode), "Выравнивание");
    },
    [updateItems]
  );

  const distributeSelected = useCallback(
    (axis: DistributeAxis) => {
      updateItems(
        distributeItems(itemsRef.current, selectedIdsRef.current, axis),
        "Распределение"
      );
    },
    [updateItems]
  );

  const centerOnItem = useCallback((id: string) => {
    const item = itemsRef.current.find((entry) => entry.id === id);
    if (item) {
      setSelectedIds([id]);
      canvasRef.current?.centerOnItem(item);
    }
  }, []);

  const updateTextDraft = useCallback((id: string, text: string) => {
    const next = itemsRef.current.map((item) =>
      item.id === id ? ({ ...item, text } as Item) : item
    );
    itemsRef.current = next;
    setItems(next);
    // Drafts live in memory until commit; closing the window must still warn.
    dirtyRef.current = true;
    setDirty(true);
  }, []);

  const finishTextEdit = useCallback(
    (cancel = false) => {
      const id = editingTextIdRef.current;
      if (!id) return;
      const before = textEditBeforeRef.current ?? itemsRef.current;
      const beforeTranslations =
        textEditBeforeTranslationsRef.current ?? translationsRef.current;
      const beforeOcr = textEditBeforeOcrRef.current ?? ocrRegionsRef.current;
      const beforeGroups = textEditBeforeGroupsRef.current ?? groupsRef.current;
      const after = itemsRef.current;
      const item = after.find((entry) => entry.id === id);
      const empty = !item || (item.kind === "text" && item.text.trim().length === 0);
      if (cancel || (textEditIsNewRef.current && empty)) {
        itemsRef.current = before;
        setItems(before);
        if (textEditBeforeTranslationsRef.current) {
          translationsRef.current = beforeTranslations;
          setTranslations(beforeTranslations);
        }
        if (textEditBeforeOcrRef.current) {
          ocrRegionsRef.current = beforeOcr;
          setOcrRegions(beforeOcr);
        }
        if (textEditBeforeGroupsRef.current) {
          groupsRef.current = beforeGroups;
          setGroups(beforeGroups);
        }
        // A cancelled fresh insert had set dirty=true; restoring the saved
        // snapshot must clear it again (PR #9).
        setDirty(
          isDirtyAfterHistory(
            savedStateRef.current,
            historyRef.current.index,
            documentSignature()
          )
        );
      } else {
        const final = empty ? after.filter((entry) => entry.id !== id) : after;
        const nextGroups = pruneGroups(groupsRef.current, final);
        const nextTranslations = empty
          ? detachTranslationsForDeletedItems(translationsRef.current, [id])
          : translationsRef.current;
        const changed =
          JSON.stringify(before) !== JSON.stringify(final) ||
          nextTranslations !== beforeTranslations ||
          nextGroups !== beforeGroups ||
          ocrRegionsRef.current !== beforeOcr;
        if (changed) {
          pushHistory({
            type: "vector",
            before,
            after: final,
            beforeGroups,
            afterGroups: nextGroups,
            beforeTranslations,
            afterTranslations: nextTranslations,
            beforeOcr,
            afterOcr: ocrRegionsRef.current,
            label: textEditIsNewRef.current ? "Добавлен текст" : "Изменение текста",
          });
        }
        itemsRef.current = final;
        setItems(final);
        groupsRef.current = nextGroups;
        setGroups(nextGroups);
        if (nextTranslations !== translationsRef.current) {
          translationsRef.current = nextTranslations;
          setTranslations(nextTranslations);
        }
        setDirty(
          dirtyAfterEdit(
            changed,
            savedStateRef.current,
            historyRef.current.index,
            documentSignature()
          )
        );
      }
      editingTextIdRef.current = null;
      setEditingTextId(null);
      textEditBeforeRef.current = null;
      textEditBeforeTranslationsRef.current = null;
      textEditBeforeOcrRef.current = null;
      textEditBeforeGroupsRef.current = null;
      textEditIsNewRef.current = false;
      setMode("idle");
      if (!cancel) {
        const stillThere = itemsRef.current.find((entry) => entry.id === id);
        if (stillThere) setSelectedIds([id]);
      }
    },
    [documentSignature, pushHistory]
  );

  const toggleTextFormat = useCallback(
    (kind: "bold" | "italic" | "underline") => {
      const id = editingTextIdRef.current;
      if (!id) return;
      const next = itemsRef.current.map((item) =>
        item.id === id ? ({ ...item, [kind]: !(item as TextItem)[kind] } as Item) : item
      );
      itemsRef.current = next;
      setItems(next);
      dirtyRef.current = true;
      setDirty(true);
    },
    []
  );

  const createTextAt = useCallback(
    (x: number, y: number, text = "") => {
      const before = itemsRef.current;
      const activeLayer = layerListRef.current.find(
        (layer) => layer.id === activeLayerIdRef.current
      );
      const targetLayer =
        activeLayer && !activeLayer.locked
          ? activeLayer.id
          : layerListRef.current.find((layer) => !layer.locked)?.id ??
            activeLayerIdRef.current;
      const item: TextItem = {
        id: newId(),
        kind: "text",
        x,
        y,
        w: 340,
        h: 160,
        rotation: 0,
        text,
        ...textStyleRef.current,
        layer: "text",
        layerId: targetLayer,
      };
      const next = [...before, item];
      itemsRef.current = next;
      setItems(next);
      // The new block exists even before the inline editor is committed, so a
      // close request must see dirty and offer to save it.
      dirtyRef.current = true;
      setDirty(true);
      beginTextEdit(item, true, before);
    },
    [beginTextEdit]
  );

  const changeTool = useCallback(
    (next: Tool) => {
      if (editingTextIdRef.current) finishTextEdit(false);
      setTool(next);
      setMode("idle");
      setSplitPreview(null);
      if (next === "crop") {
        // Keep a rectangle already drawn with the crop tool; only fall back to
        // the Rect-tool selection when there is none.
        setCropRect((current) => current ?? selectionRef.current ?? null);
      } else if (next === "ocr") {
        // Selecting OCR opens its panel and keeps the rectangle the user
        // already drew; the tool is useless without the panel visible.
        setCropRect((current) => current ?? selectionRef.current ?? null);
        setRightTab("ocr");
      } else {
        setCropRect(null);
      }
    },
    [finishTextEdit]
  );

  /**
   * The rectangle the user wants to crop.
   *
   * The Crop tool keeps its own live `cropRect` (draggable, resizable), while the
   * Rect tool stores the finished marquee in `selection`. Both are valid crop
   * sources; reading only one of them is what made "Обрезать по выделению" claim
   * there was no rectangle even though one was clearly drawn on the canvas.
   */
  const activeCropRect = useCallback((): Selection | null => {
    const live = cropRect ?? selectionRef.current;
    if (!live || !(live.w >= 4) || !(live.h >= 4)) return null;
    return live;
  }, [cropRect]);

  /**
   * Runs a raster page operation and remaps the vector layer with it. Text
   * blocks, shapes and OCR regions must follow the pixels they were placed on;
   * otherwise a crop leaves them at their old absolute coordinates and the
   * layout drifts away from the page.
   */
  const runRemappedPageOp = useCallback(
    async (
      label: string,
      operation: () => Promise<DocInfo>,
      remap: (
        items: Item[],
        regions: OcrRegion[],
        translations: TranslationItem[],
        info: DocInfo
      ) => RemappedContent
    ) => {
      if (!docRef.current) return;
      const beforeItems = itemsRef.current;
      const beforeGroups = groupsRef.current;
      const beforeRegions = ocrRegionsRef.current;
      const beforeTranslations = translationsRef.current;
      setBusy(`${label}…`);
      try {
        const info = await operation();
        const remapped = remap(beforeItems, beforeRegions, beforeTranslations, info);
        applyDocInfo(info);
        const nextGroups = pruneGroups(beforeGroups, remapped.items);
        pushHistory({
          type: "raster-vector",
          label,
          before: beforeItems,
          after: remapped.items,
          beforeGroups,
          afterGroups: nextGroups,
          beforeOcr: beforeRegions,
          afterOcr: remapped.regions,
          beforeTranslations,
          afterTranslations: remapped.translations,
        });
        itemsRef.current = remapped.items;
        setItems(remapped.items);
        groupsRef.current = nextGroups;
        setGroups(nextGroups);
        ocrRegionsRef.current = remapped.regions;
        setOcrRegions(remapped.regions);
        translationsRef.current = remapped.translations;
        setTranslations(remapped.translations);
        setSelectedRegionId(null);
        setDirty(true);
        const removed =
          remapped.removedItemIds.length || remapped.removedRegionIds.length
            ? ` Удалено блоков: ${remapped.removedItemIds.length}, OCR-регионов: ${remapped.removedRegionIds.length}.`
            : "";
        notify(`${label}: готово. ${info.width}×${info.height} px.${removed}`);
      } catch (error) {
        notify(`${label}: ${String(error)}`);
      } finally {
        setBusy(null);
      }
    },
    [applyDocInfo, notify, pushHistory]
  );

  /**
   * Crop the whole strip to the rectangle (any size, anywhere). Vector content
   * and OCR regions shift by the crop origin; anything outside is dropped with
   * its translation. This is the "crop wherever I want" path.
   */
  const applyRegionCrop = useCallback(
    (rect: Selection, label: string) => {
      if (!docRef.current) return;
      const spec = {
        x: Math.max(0, Math.round(rect.x)),
        y: Math.max(0, Math.round(rect.y)),
        w: Math.max(1, Math.round(rect.w)),
        h: Math.max(1, Math.round(rect.h)),
      };
      void runRemappedPageOp(
        label,
        () => api.cropRegion(spec.x, spec.y, spec.w, spec.h),
        (items, regions, translations, info) => {
          const remapped = remapContentAfterRegionCrop(items, regions, translations, spec);
          const pagesInfo = info.pages_info ?? [];
          const nextRegions = remapped.regions.map((region) => {
            const index = pagesInfo.findIndex(
              (page) => region.y >= page.y && region.y < page.y + page.height
            );
            return index >= 0 && index !== region.pageIndex
              ? { ...region, pageIndex: index }
              : region;
          });
          return { ...remapped, regions: nextRegions };
        }
      );
    },
    [runRemappedPageOp]
  );

  /**
   * Crops several pages in one gesture. Targets are applied bottom-up: cropping
   * a later page does not move earlier pages, so each target keeps the
   * page-local rectangle computed from the original layout. The backend gets
   * one raster step per page; `rasterSteps` lets a single Ctrl+Z revert them all.
   */
  const applyMultiPageCrop = useCallback(
    async (targets: CropTarget[], label: string) => {
      if (!docRef.current || !targets.length) return;
      if (targets.length > 60) {
        notify("За один раз можно обрезать не более 60 страниц");
        return;
      }
      const beforeItems = itemsRef.current;
      const beforeGroups = groupsRef.current;
      const beforeRegions = ocrRegionsRef.current;
      const beforeTranslations = translationsRef.current;
      let items = beforeItems;
      let regions = beforeRegions;
      let translations = beforeTranslations;
      let pages = pagesRef.current;
      let info = docRef.current;
      let steps = 0;
      setBusy(`${label}…`);
      try {
        const ordered = [...targets].sort((a, b) => b.pageIndex - a.pageIndex);
        for (const target of ordered) {
          const page = pages[target.pageIndex];
          if (!page) continue;
          const nextInfo = await api.cropPage(
            target.pageIndex,
            target.x,
            target.y,
            target.w,
            target.h
          );
          steps += 1;
          const remapped = remapContentAfterPageCrop(items, regions, translations, {
            pageIndex: target.pageIndex,
            pageTop: page.y,
            pageHeight: page.height,
            x: target.x,
            y: target.y,
            w: target.w,
            h: target.h,
          });
          items = remapped.items;
          regions = remapped.regions;
          translations = remapped.translations;
          pages = nextInfo.pages_info ?? pages;
          info = nextInfo;
        }
        if (!steps) return;
        const nextGroups = pruneGroups(beforeGroups, items);
        applyDocInfo(info);
        pushHistory({
          type: "raster-vector",
          label,
          rasterSteps: steps,
          before: beforeItems,
          after: items,
          beforeGroups,
          afterGroups: nextGroups,
          beforeOcr: beforeRegions,
          afterOcr: regions,
          beforeTranslations,
          afterTranslations: translations,
        });
        itemsRef.current = items;
        setItems(items);
        groupsRef.current = nextGroups;
        setGroups(nextGroups);
        ocrRegionsRef.current = regions;
        setOcrRegions(regions);
        translationsRef.current = translations;
        setTranslations(translations);
        setSelectedRegionId(null);
        setDirty(true);
        notify(`${label}: готово. Страниц: ${steps}. ${info.width}×${info.height} px.`);
      } catch (error) {
        if (steps > 0) {
          let restored: DocInfo | null = null;
          for (let step = 0; step < steps; step += 1) {
            restored = await api.undoRaster().catch(() => null);
            if (!restored) break;
          }
          if (restored) applyDocInfo(restored);
        }
        notify(`${label}: ${String(error)}`);
      } finally {
        setBusy(null);
      }
    },
    [applyDocInfo, notify, pushHistory]
  );

  /**
   * "Keep the selection": every intersected page is cropped to its own part of
   * the rectangle. The rest of the chapter survives; the explicit "Обрезать
   * ленту" button is the destructive whole-strip mode.
   */
  const applySelectionCrop = useCallback(() => {
    const rect = activeCropRect();
    if (!rect) {
      notify("Сначала выделите область прямоугольником (R)");
      return;
    }
    const plan = cropPlanForRect(pages, activePageRef.current, rect);
    if (!plan) {
      notify("Рамка не пересекает страницы или совпадает с целыми страницами");
      return;
    }
    if (plan.mode === "page") {
      const target = plan.target;
      const page = pages[target.pageIndex];
      if (!page) {
        notify("Не удалось определить страницу для обрезки");
        return;
      }
      void runRemappedPageOp(
        "Обрезка выделения",
        () => api.cropPage(target.pageIndex, target.x, target.y, target.w, target.h),
        (items, regions, translations) =>
          remapContentAfterPageCrop(items, regions, translations, {
            pageIndex: target.pageIndex,
            pageTop: page.y,
            pageHeight: page.height,
            x: target.x,
            y: target.y,
            w: target.w,
            h: target.h,
          })
      );
      return;
    }
    void applyMultiPageCrop(plan.targets, "Обрезка страниц по выделению");
  }, [activeCropRect, applyMultiPageCrop, notify, pages, runRemappedPageOp]);

  /** Explicit whole-strip crop, even when the rectangle fits inside one page. */
  const applyStripCrop = useCallback(() => {
    const rect = activeCropRect();
    if (!rect) {
      notify("Сначала выделите область прямоугольником (R)");
      return;
    }
    void applyRegionCrop(rect, "Обрезка ленты по выделению");
  }, [activeCropRect, applyRegionCrop, notify]);

  /** Crop mode B: delete the selected rectangle, keep everything around it. */
  const applyDeleteSelection = useCallback(() => {
    const rect = activeCropRect();
    if (!rect) {
      notify("Сначала выделите область прямоугольником (R)");
      return;
    }
    const target = cropTargetForRect(pages, activePageRef.current, rect);
    if (!target) {
      notify("Не удалось определить страницу для удаления области");
      return;
    }
    const page = pages[target.pageIndex];
    if (!page) {
      notify("Не удалось определить страницу для удаления области");
      return;
    }
    // A full-height band removes every row of the page, so `delete_page_region`
    // turns it into a page deletion regardless of its width.
    if (coversWholePage(target, page) || target.h >= page.height) {
      if (pages.length < 2) {
        notify("Нельзя удалить единственную страницу");
        return;
      }
      void runRemappedPageOp(
        "Удаление страницы",
        () => api.deletePage(target.pageIndex),
        (items, regions, translations) =>
          remapContentAfterPageDelete(items, regions, translations, {
            pageIndex: target.pageIndex,
            pageTop: page.y,
            pageHeight: page.height,
          })
      );
      return;
    }
    void runRemappedPageOp(
      "Удаление выделенной области",
      () => api.deletePageRegion(target.pageIndex, target.x, target.y, target.w, target.h),
      (items, regions, translations) =>
        remapContentAfterPageBandDelete(items, regions, translations, {
          pageIndex: target.pageIndex,
          pageTop: page.y,
          pageHeight: page.height,
          y: target.y,
          h: target.h,
        })
    );
  }, [activeCropRect, notify, pages, runRemappedPageOp]);

  /** OCR tool: recognise only the selected rectangle and fill the OCR panel. */
  const runOcrRegion = useCallback(
    async (rect: Selection, language: string) => {
      const target = cropTargetForRect(pages, activePageRef.current, rect);
      if (!target) {
        setOcrToolError("Не удалось определить страницу для распознавания");
        return;
      }
      setOcrToolBusy(true);
      setOcrToolError(null);
      const originDocId = docIdRef.current;
      const originEpoch = documentEpochRef.current;
      try {
        const result = await api.ocrRegion(
          target.pageIndex,
          Math.round(target.x),
          Math.round(target.y),
          Math.round(target.w),
          Math.round(target.h),
          language
        );
        if (docIdRef.current !== originDocId || documentEpochRef.current !== originEpoch) {
          notify("Распознавание отменено: документ переключён");
          return;
        }
        setOcrToolResult(result);
        setOcrToolText(result.text);
        if (result.empty) {
          notify("Текст в выделенной области не найден");
        } else {
          setRightTab("ocr");
          notify(`Распознано символов: ${result.text.length}`);
        }
      } catch (error) {
        setOcrToolError(String(error));
        setOcrToolResult(null);
      } finally {
        setOcrToolBusy(false);
      }
    },
    [notify, pages]
  );

  const handleOcrSelect = useCallback(
    (rect: Selection) => {
      void runOcrRegion(rect, ocrToolLang);
    },
    [ocrToolLang, runOcrRegion]
  );
  const addOcrToolRegion = useCallback(
    (text: string) => {
      const content = text.trim();
      if (!content) {
        notify("Нет текста для OCR-региона");
        return;
      }
      const rect = activeCropRect();
      const target = rect
        ? cropTargetForRect(pagesRef.current, activePageRef.current, rect)
        : null;
      if (!target) {
        notify("Сначала выделите область на странице");
        return;
      }
      const page = pagesRef.current[target.pageIndex];
      const same = ocrRegionsRef.current.find(
        (region) =>
          region.pageIndex === target.pageIndex &&
          Math.abs(region.x - target.x) <= 3 &&
          Math.abs(region.y - ((page?.y ?? 0) + target.y)) <= 3 &&
          Math.abs(region.w - target.w) <= 3 &&
          Math.abs(region.h - target.h) <= 3
      );
      const id = same?.id ?? `ocr-manual-${Date.now()}-${Math.random().toString(36).slice(2, 7)}`;
      const next = upsertOcrRegion(
        ocrRegionsRef.current,
        {
          pageIndex: target.pageIndex,
          x: target.x,
          y: (page?.y ?? 0) + target.y,
          w: target.w,
          h: target.h,
          text: content,
          confidence: ocrToolResult?.confidence ?? 0,
          language: ocrToolLang,
        },
        id
      );
      commitContent({ ocr: next }, "OCR-регион");
      setSelectedRegionId(id);
      setActivePage(target.pageIndex);
      if (page) {
        setPageY(page.y);
        canvasRef.current?.goToPage(page.y);
      }
      notify(same ? "OCR-регион обновлён" : "OCR-регион добавлен");
    },
    [activeCropRect, commitContent, notify, ocrToolLang, ocrToolResult]
  );



  const splitActivePage = useCallback(
    (orientation: "horizontal" | "vertical", position: number, gap: number) => {
      const index = activePageRef.current;
      const pages = pagesRef.current;
      if (!pages[index] || !docRef.current) return;
      const docWidth = docRef.current.width;
      const positionValue = Math.round(position);
      const gapValue = Math.round(gap);
      void runRemappedPageOp(
        "Разрезание страницы",
        () => api.splitPage(index, orientation, positionValue, gapValue),
        (items, regions, translations) =>
          remapContentAfterSplit(items, regions, translations, {
            pages,
            pageIndex: index,
            axis: orientation,
            position: positionValue,
            gap: gapValue,
            docWidth,
          })
      );
    },
    [runRemappedPageOp]
  );

  const splitActivePageLine = useCallback(
    (x1: number, y1: number, x2: number, y2: number, gap: number) => {
      const index = activePageRef.current;
      const pages = pagesRef.current;
      const page = pages[index];
      if (!page || !docRef.current) return;
      const docWidth = docRef.current.width;
      const line = {
        x1: Math.round(x1),
        y1: Math.round(y1),
        x2: Math.round(x2),
        y2: Math.round(y2),
      };
      const gapValue = Math.round(gap);
      void (async () => {
        let firstBounds: ContentBounds | null = null;
        let secondBounds: ContentBounds | null = null;
        try {
          const thumb = await api.pageThumbnail(index, 512);
          [firstBounds, secondBounds] = splitLineBoundsFromThumbnail(
            thumb,
            line,
            Math.min(page.width, docWidth),
            page.height
          );
        } catch {
          // No thumbnail: fall back to untrimmed halves, matching trim_white's
          // `unwrap_or(page)` when a side has no ink.
        }
        await runRemappedPageOp(
          "Разрезание по линии",
          () => api.splitPageLine(index, line.x1, line.y1, line.x2, line.y2, gapValue),
          (items, regions, translations) =>
            remapContentAfterSplitLine(items, regions, translations, {
              pages,
              pageIndex: index,
              ...line,
              gap: gapValue,
              docWidth,
              firstBounds,
              secondBounds,
            })
        );
      })();
    },
    [runRemappedPageOp]
  );

  const mergePagesAt = useCallback(
    (indices: number[], gap: number, orientation: "horizontal" | "vertical") => {
      const pages = pagesRef.current;
      if (!docRef.current || pages.length < 2) return;
      const docWidth = docRef.current.width;
      const gapValue = Math.round(gap);
      void runRemappedPageOp(
        "Объединение страниц",
        () => api.mergePages(indices, gapValue, orientation),
        (items, regions, translations) =>
          remapContentAfterMerge(items, regions, translations, {
            pages,
            indices,
            gap: gapValue,
            axis: orientation,
            docWidth,
          })
      );
    },
    [runRemappedPageOp]
  );

  const transformActivePage = useCallback(
    (op: "rotate90" | "rotate180" | "rotate270" | "flip-h" | "flip-v" | "trim") => {
      const index = activePageRef.current;
      const pages = pagesRef.current;
      const page = pages[index];
      if (!page || !docRef.current) return;
      const docWidth = docRef.current.width;
      void (async () => {
        let trimBounds: ContentBounds | null = null;
        if (op === "trim") {
          try {
            const thumb = await api.pageThumbnail(index, 512);
            trimBounds = contentBoundsFromThumbnail(
              thumb,
              Math.min(page.width, docWidth),
              page.height
            );
          } catch {
            // No thumbnail: keep the page untrimmed, exactly like a blank side.
          }
        }
        await runRemappedPageOp(
          "Преобразование страницы",
          () => api.transformPage(index, op),
          (items, regions, translations) =>
            remapContentAfterTransform(items, regions, translations, {
              pages,
              pageIndex: index,
              op,
              docWidth,
              trimBounds,
            })
        );
      })();
    },
    [runRemappedPageOp]
  );

  const resizeDocumentTo = useCallback(
    (width: number, height: number) => {
      const doc = docRef.current;
      if (!doc) return;
      const oldWidth = doc.width;
      const oldHeight = doc.height;
      void runRemappedPageOp(
        "Изменение размера изображения",
        () => api.resizeDocument(width, height),
        (items, regions, translations) =>
          remapContentAfterResize(items, regions, translations, {
            oldWidth,
            oldHeight,
            newWidth: width,
            newHeight: height,
          })
      );
    },
    [runRemappedPageOp]
  );

  const deletePageAt = useCallback(
    (index: number) => {
      const page = pagesRef.current[index];
      if (!page) return;
      void runRemappedPageOp(
        "Удаление страницы",
        () => api.deletePage(index),
        (items, regions, translations) =>
          remapContentAfterPageDelete(items, regions, translations, {
            pageIndex: index,
            pageTop: page.y,
            pageHeight: page.height,
          })
      );
    },
    [runRemappedPageOp]
  );

  const movePageTo = useCallback(
    (from: number, to: number) => {
      const pages = pagesRef.current;
      if (to < 0 || to >= pages.length) return;
      void runRemappedPageOp(
        "Перемещение страницы",
        () => api.movePage(from, to),
        (items, regions, translations) =>
          remapContentAfterPageMove(items, regions, translations, {
            pages,
            from,
            to,
          })
      );
    },
    [runRemappedPageOp]
  );

  const guardDirty = useCallback(
    (action: string, run: () => void | Promise<void>) => {
      if (!dirtyRef.current) {
        void run();
        return;
      }
      setPendingUnsaved({ action, run });
    },
    []
  );
  guardDirtyRef.current = guardDirty;

  const createNewProject = useCallback(async () => {
    setBusy("Создаю документ…");
    try {
      stashCurrentDocSnapshot();
      const result = await api.docNewDocument(1200, 1600);
      const info = result.info;
      docRef.current = info;
      setDoc(info);
      setPages(info.pages_info ?? []);
      setActivePage(0);
      setItems([]);
      itemsRef.current = [];
      setHistory({ entries: [], index: 0 });
      historyRef.current = { entries: [], index: 0 };
      setGroups([]);
      setOcrRegions([]);
      setTranslations([]);
      setGlossary([]);
      setVersions([]);
      setProjectPath(null);
      projectPathRef.current = null;
      setMeta({ title: info.title });
      setLayers({ original: true, clean: true, shapes: true, text: true });
      setLayerList(DEFAULT_LAYERS.map((layer) => ({ ...layer })));
      setActiveLayerId(TEXT_LAYER_ID);
      setSelectedIds([]);
      setSelection(null);
      setCropRect(null);
      setSplitPreview(null);
      setRev(info.rev);
      savedOnLoadRef.current = true;
      setDocumentEpoch((value) => value + 1);
      setDirty(false);
      registerDocumentTab(result.doc_id, info.title, "new");
      notify("Новый документ создан");
    } catch (error) {
      notify(`Не удалось создать документ: ${String(error)}`);
    } finally {
      setBusy(null);
    }
  }, [notify, stashCurrentDocSnapshot, registerDocumentTab]);

  const newProject = useCallback(() => {
    // Opening a new document keeps the current one as a tab, so no guard.
    void createNewProject();
  }, [createNewProject]);

  const addLayer = useCallback(() => {
    const layer = createLayer(layerListRef.current, newId());
    const next = [...layerListRef.current, layer];
    updateLayers(next, "Новый слой");
    setActiveLayerId(layer.id);
  }, [updateLayers]);

  const duplicateLayer = useCallback(
    (id: string) => {
      const source = layerListRef.current.find((layer) => layer.id === id);
      if (!source) return;
      const layer = createLayer(layerListRef.current, newId(), `${source.name} копия`);
      const copies = itemsRef.current
        .filter((item) => item.layerId === id)
        .map((item) => ({ ...item, id: newId(), layerId: layer.id, groupId: null }));
      const nextLayers = [...layerListRef.current, layer];
      setActiveLayerId(layer.id);
      updateItems([...itemsRef.current, ...copies], "Дублирование слоя", undefined, nextLayers);
      notify(`Слой «${source.name}» продублирован`);
    },
    [notify, updateItems]
  );

  const deleteLayer = useCallback(
    (id: string) => {
      if (layerListRef.current.length < 2) {
        notify("Нельзя удалить единственный слой");
        return;
      }
      const index = layerListRef.current.findIndex((layer) => layer.id === id);
      if (index < 0) return;
      const fallback = layerListRef.current[index > 0 ? index - 1 : 1];
      const moved = moveItemsToLayer(itemsRef.current, itemsRef.current.filter((item) => item.layerId === id).map((item) => item.id), fallback.id);
      const nextLayers = layerListRef.current.filter((layer) => layer.id !== id);
      if (activeLayerIdRef.current === id) setActiveLayerId(fallback.id);
      updateItems(moved, "Удаление слоя", undefined, nextLayers);
    },
    [notify, updateItems]
  );

  const renameLayer = useCallback(
    (id: string, name: string) => {
      if (!name.trim()) return;
      const next = layerListRef.current.map((layer) =>
        layer.id === id ? { ...layer, name: name.trim() } : layer
      );
      updateLayers(next, "Переименование слоя");
    },
    [updateLayers]
  );

  const patchLayer = useCallback(
    (id: string, patch: Partial<Layer>) => {
      const next = layerListRef.current.map((layer) =>
        layer.id === id ? { ...layer, ...patch } : layer
      );
      updateLayers(next, "Свойства слоя");
    },
    [updateLayers]
  );

  const moveSelectionToLayer = useCallback(
    (layerId: string) => {
      const ids = selectedIdsRef.current;
      if (!ids.length) {
        notify("Сначала выберите объекты");
        return;
      }
      updateItems(moveItemsToLayer(itemsRef.current, ids, layerId), "Перенос в слой");
    },
    [notify, updateItems]
  );

  const selectLayerItems = useCallback((layerId: string) => {
    setSelectedIds(
      itemsRef.current.filter((item) => item.layerId === layerId).map((item) => item.id)
    );
  }, []);

  const jumpHistory = useCallback(
    async (target: number) => {
      let guard = 0;
      while (historyRef.current.index > target && guard < 200) {
        await undo();
        guard += 1;
      }
      while (historyRef.current.index < target && guard < 200) {
        await redo();
        guard += 1;
      }
    },
    [redo, undo]
  );

  const saveVersion = useCallback(() => {
    const version: ProjectVersion = {
      id: newId(),
      name: `Версия ${versionsRef.current.length + 1}`,
      items: JSON.parse(JSON.stringify(itemsRef.current)) as Item[],
      createdAt: Date.now(),
    };
    setVersions((previous) => [...previous, version]);
    setDirty(true);
    notify(`Сохранена ${version.name}`);
  }, [notify]);

  const deleteVersion = useCallback((id: string) => {
    setVersions((previous) => previous.filter((version) => version.id !== id));
    setDirty(true);
  }, []);

  const collectMeta = useCallback(
    () =>
      buildProjectMeta({
        base: metaRef.current,
        title: (docRef.current?.title ?? metaRef.current.title) as string,
        pages: pagesRef.current,
        groups: groupsRef.current,
        layers: layerListRef.current,
        activeLayer: activeLayerIdRef.current,
        ocrRegions: ocrRegionsRef.current,
        translations: translationsRef.current,
        glossary: glossaryRef.current,
        versions: versionsRef.current,
      }),
    []
  );

  // ---- Per-document autosave and multi-document session ----
  const metaFromSnapshot = useCallback(
    (snap: EditorSnapshot, title: string) =>
      buildProjectMeta({
        base: snap.meta,
        title,
        pages: [],
        groups: snap.groups,
        layers: snap.layerList,
        activeLayer: snap.activeLayerId,
        ocrRegions: snap.ocr,
        translations: snap.translations,
        glossary: snap.glossary,
        versions: snap.versions,
      }),
    []
  );

  const buildSessionDocs = useCallback((): api.SessionDoc[] => {
    const activeId = docIdRef.current;
    return docTabsRef.current.map((tab, order) => {
      const isActive = tab.id === activeId;
      const snap = snapshotsRef.current.get(tab.id);
      const workspace = isActive
        ? {
            page: activePageRef.current,
            pageY,
            zoom: zoomRef.current,
            splitView: splitViewRef.current,
            compareMode: compareModeRef.current,
          }
        : snap
        ? {
            page: snap.activePage,
            pageY: snap.pageY,
            zoom: snap.zoom,
            splitView: snap.splitView,
            compareMode: snap.compareMode,
          }
        : undefined;
      return {
        docId: tab.id,
        title: tab.title,
        kind: tab.kind,
        projectPath: isActive ? projectPathRef.current : (snap?.projectPath ?? null),
        sourcePath: null,
        active: isActive,
        order,
        clean: isActive ? !dirtyRef.current : !tab.dirty,
        updatedAt: Date.now(),
        workspace,
      };
    });
  }, [pageY]);

  const persistSession = useCallback(() => {
    const docs = buildSessionDocs();
    if (!docs.length) return;
    void api.saveDocumentSession(docs).catch(() => undefined);
  }, [buildSessionDocs]);
  persistSessionRef.current = persistSession;

  /** Autosave every dirty document (active from refs, inactive from snapshots). */
  const autosaveDirtyDocs = useCallback(async () => {
    const activeId = docIdRef.current;
    for (const tab of docTabsRef.current) {
      const isActive = tab.id === activeId;
      const isDirty = isActive ? dirtyRef.current : Boolean(tab.dirty);
      if (!isDirty) continue;
      try {
        if (isActive) {
          await api.docAutosave(
            tab.id,
            docRef.current?.title ?? tab.title,
            tab.kind,
            projectPathRef.current,
            itemsRef.current,
            layersRef.current,
            collectMeta()
          );
        } else {
          const snap = snapshotsRef.current.get(tab.id);
          if (!snap) continue;
          await api.docAutosave(
            tab.id,
            tab.title,
            tab.kind,
            snap.projectPath,
            snap.items,
            snap.layers,
            metaFromSnapshot(snap, tab.title)
          );
        }
      } catch {
        // Keep autosaving the other documents even if one fails.
      }
    }
    persistSession();
  }, [collectMeta, metaFromSnapshot, persistSession]);
  autosaveDirtyRef.current = autosaveDirtyDocs;

  const openChapterAt = useCallback(
    async (path: string, recursive = recursiveImport, archive = false) => {
      setBusy(archive ? "Распаковываю архив…" : "Импортирую страницы…");
      try {
        stashCurrentDocSnapshot();
        const result = archive
          ? await api.docOpenArchive(path)
          : await api.docOpenChapter(path, recursive);
        if (result.reused) {
          await adoptActiveDoc(result.doc_id);
          return;
        }
        const info = result.info as NonNullable<typeof result.info>;
        const docInfo: DocInfo = {
          width: info.width,
          height: info.height,
          rev: 0,
          title: info.title,
          pages: info.pages,
          path: info.path,
        };
        docRef.current = docInfo;
        setDoc(docInfo);
        setPages(info.pages_info ?? []);
        setActivePage(0);
        setLayerList(DEFAULT_LAYERS.map((layer) => ({ ...layer })));
        setActiveLayerId(TEXT_LAYER_ID);
        setImportErrors(info.errors ?? []);
        setImportWarnings(info.warnings ?? []);
        setItems([]);
        itemsRef.current = [];
        setLayers({ original: true, clean: true, shapes: true, text: true });
        setHistory({ entries: [], index: 0 });
        historyRef.current = { entries: [], index: 0 };
        setProjectPath(null);
        setMeta({
          title: info.title,
          chapter_dir: path,
          page_infos: info.pages_info ?? [],
        });
        setGroups([]);
        setOcrRegions([]);
        setTranslations([]);
        setGlossary([]);
        setVersions([]);
        setSelectedRegionId(null);
        savedOnLoadRef.current = true;
        setDocumentEpoch((value) => value + 1);
        setDirty(false);
        setSelection(null);
        setMaskPoints([]);
        setRev(0);
        setSelectedIds([]);
        setCompareMode(false);
        registerDocumentTab(result.doc_id, info.title, archive ? "archive" : "chapter");
        const failed = info.errors?.length ?? 0;
        const warned = info.warnings?.length ?? 0;
        notify(
          `Загружено страниц: ${info.pages}. Ошибок: ${failed}. Предупреждений: ${warned}.`
        );
      } catch (error) {
        notify(`Не удалось открыть главу: ${String(error)}`);
      } finally {
        setBusy(null);
      }
    },
    [notify, recursiveImport, stashCurrentDocSnapshot, adoptActiveDoc, registerDocumentTab]
  );

  const selectPage = useCallback((page: PageInfo, index: number) => {
    setActivePage(index);
    setPageY(page.y);
    canvasRef.current?.goToPage(page.y);
  }, []);

  const openFolder = useCallback(async () => {
    const selected = await openDialog({
      directory: true,
      multiple: false,
      title: "Открыть папку с главой",
    });
    if (typeof selected !== "string") return;
    void openChapterAt(selected);
  }, [openChapterAt]);

  const openArchive = useCallback(async () => {
    const selected = await openDialog({
      directory: false,
      multiple: false,
      title: "Импорт главы из ZIP/CBZ",
      filters: [{ name: "Архивы глав", extensions: ["zip", "cbz", "ZIP", "CBZ"] }],
    });
    if (typeof selected !== "string") return;
    if (!/\.(zip|cbz)$/i.test(selected)) {
      notify("Выберите архив .zip или .cbz");
      return;
    }
    void openChapterAt(selected, false, true);
  }, [notify, openChapterAt]);

  const openProjectAt = useCallback(
    async (selected: string) => {
      setBusy("Открываю проект…");
      try {
        stashCurrentDocSnapshot();
        const result = await api.docOpenProject(selected);
        if (result.reused) {
          await adoptActiveDoc(result.doc_id);
          notify("Документ уже открыт — переключился на него");
          return;
        }
        const info = result.info as NonNullable<typeof result.info>;
        const docInfo: DocInfo = {
          width: info.width,
          height: info.height,
          rev: info.rev,
          title: info.title,
          pages: info.pages,
          path: info.path,
        };
        docRef.current = docInfo;
        setDoc(docInfo);
        setPages([]);
        setActivePage(0);
        setImportErrors([]);
        setImportWarnings([]);
        const loadedMetaForLayers = (info.meta ?? {}) as Record<string, unknown>;
        const loadedLayerList = normalizeLayers(loadedMetaForLayers.layers);
        const migratedItems = migrateItems(info.items ?? [], loadedLayerList);
        setItems(migratedItems);
        itemsRef.current = migratedItems;
        setLayerList(loadedLayerList);
        setActiveLayerId(pickActiveLayer(loadedLayerList, loadedMetaForLayers.active_layer));
        setPages(info.pages_info ?? []);
        const loadedLayers = info.layers ?? ({} as Partial<LayersState>);
        setLayers({
          original: loadedLayers.original ?? true,
          clean: loadedLayers.clean ?? true,
          shapes: loadedLayers.shapes ?? true,
          text: loadedLayers.text ?? true,
        });
        setMeta(info.meta ?? {});
        const loadedMeta = (info.meta ?? {}) as Record<string, unknown>;
        setGroups(Array.isArray(loadedMeta.groups) ? (loadedMeta.groups as ItemGroup[]) : []);
        setOcrRegions(
          Array.isArray(loadedMeta.ocr_regions) ? (loadedMeta.ocr_regions as OcrRegion[]) : []
        );
        setTranslations(
          Array.isArray(loadedMeta.translations)
            ? (loadedMeta.translations as TranslationItem[])
            : []
        );
        setGlossary(
          Array.isArray(loadedMeta.glossary) ? (loadedMeta.glossary as GlossaryEntry[]) : []
        );
        setVersions(
          Array.isArray(loadedMeta.versions) ? (loadedMeta.versions as ProjectVersion[]) : []
        );
        setSelectedRegionId(null);
        setProjectPath(info.path);
        setHistory({ entries: [], index: 0 });
        historyRef.current = { entries: [], index: 0 };
        setRev(info.rev);
        savedOnLoadRef.current = true;
        setDocumentEpoch((value) => value + 1);
        setDirty(false);
        setSelection(null);
        setMaskPoints([]);
        setSelectedIds([]);
        setCompareMode(false);
        registerDocumentTab(result.doc_id, info.title, "project");
        notify(`Проект открыт: ${info.title}`);
      } catch (error) {
        notify(`Не удалось открыть проект: ${String(error)}`);
      } finally {
        setBusy(null);
      }
    },
    [notify, stashCurrentDocSnapshot, adoptActiveDoc, registerDocumentTab]
  );

  /** Apply a recovered ProjectInfo into the editor and register its tab. */
  const adoptRecoveredProject = useCallback(
    (docIdValue: string, info: ProjectInfo, kind: DocTab["kind"]) => {
      const docInfo: DocInfo = {
        width: info.width,
        height: info.height,
        rev: info.rev,
        title: info.title,
        pages: info.pages,
        path: info.path,
      };
      docRef.current = docInfo;
      setDoc(docInfo);
      const loadedMeta = (info.meta ?? {}) as Record<string, unknown>;
      const loadedLayerList = normalizeLayers(loadedMeta.layers);
      const migratedItems = migrateItems(info.items ?? [], loadedLayerList);
      setItems(migratedItems);
      itemsRef.current = migratedItems;
      setLayerList(loadedLayerList);
      layerListRef.current = loadedLayerList;
      setActiveLayerId(pickActiveLayer(loadedLayerList, loadedMeta.active_layer));
      setPages(info.pages_info ?? []);
      pagesRef.current = info.pages_info ?? [];
      const loadedLayers = info.layers ?? ({} as Partial<LayersState>);
      setLayers({
        original: loadedLayers.original ?? true,
        clean: loadedLayers.clean ?? true,
        shapes: loadedLayers.shapes ?? true,
        text: loadedLayers.text ?? true,
      });
      setMeta(info.meta ?? {});
      metaRef.current = info.meta ?? {};
      setGroups(Array.isArray(loadedMeta.groups) ? (loadedMeta.groups as ItemGroup[]) : []);
      setOcrRegions(
        Array.isArray(loadedMeta.ocr_regions) ? (loadedMeta.ocr_regions as OcrRegion[]) : []
      );
      setTranslations(
        Array.isArray(loadedMeta.translations)
          ? (loadedMeta.translations as TranslationItem[])
          : []
      );
      setGlossary(
        Array.isArray(loadedMeta.glossary) ? (loadedMeta.glossary as GlossaryEntry[]) : []
      );
      setVersions(
        Array.isArray(loadedMeta.versions) ? (loadedMeta.versions as ProjectVersion[]) : []
      );
      setSelectedRegionId(null);
      const path = info.path ? info.path : null;
      setProjectPath(path);
      projectPathRef.current = path;
      setHistory({ entries: [], index: 0 });
      historyRef.current = { entries: [], index: 0 };
      setRev(info.rev);
      // Recovered content is unsaved by definition.
      savedOnLoadRef.current = false;
      savedStateRef.current = null;
      setDocumentEpoch((value) => value + 1);
      setDirty(true);
      dirtyRef.current = true;
      setSelection(null);
      setMaskPoints([]);
      setSelectedIds([]);
      setCompareMode(false);
      registerDocumentTab(docIdValue, info.title, kind);
    },
    [registerDocumentTab]
  );

  const applyWorkspace = useCallback((workspace: unknown) => {
    const w = sanitizeDocWorkspace(workspace);
    if (!w) return;
    setActivePage(w.page);
    activePageRef.current = w.page;
    if (w.pageY !== null) setPageY(w.pageY);
    setZoom(w.zoom);
    zoomRef.current = w.zoom;
    canvasRef.current?.setZoom(w.zoom);
    setSplitView(w.splitView);
    splitViewRef.current = w.splitView;
    setCompareMode(w.compareMode);
    compareModeRef.current = w.compareMode;
  }, []);

  const restorePendingRecovery = useCallback(async () => {
    const entries = pendingRecovery ?? [];
    setPendingRecovery(null);
    setBusy("Восстанавливаю документы…");
    const activeEntry = entries.find((entry) => entry.active);
    let restored = 0;
    try {
      for (const entry of entries) {
        if (!entry.valid) {
          await api.docDiscardAutosave(entry.docId).catch(() => undefined);
          continue;
        }
        stashCurrentDocSnapshot();
        try {
          const info = await api.docRecover(entry.docId);
          const kind = (entry.kind || "project") as DocTab["kind"];
          adoptRecoveredProject(entry.docId, info, kind);
          applyWorkspace(entry.workspace);
          restored += 1;
        } catch (error) {
          notify(`Не удалось восстановить «${entry.title}»: ${String(error)}`);
        }
      }
      if (activeEntry && restored > 0 && docIdRef.current !== activeEntry.docId) {
        await switchToDoc(activeEntry.docId);
      }
      notify(`Восстановлено документов: ${restored}`);
    } finally {
      setBusy(null);
    }
  }, [pendingRecovery, stashCurrentDocSnapshot, adoptRecoveredProject, switchToDoc, notify]);

  const discardPendingRecovery = useCallback(async () => {
    const entries = pendingRecovery ?? [];
    setPendingRecovery(null);
    for (const entry of entries) {
      await api.docDiscardAutosave(entry.docId).catch(() => undefined);
    }
    notify("Восстановление отклонено");
  }, [pendingRecovery, notify]);



  const openProject = useCallback(async () => {
    const selected = await openDialog({
      directory: true,
      multiple: false,
      title: "Открыть проект .zpproj (выберите папку проекта)",
    });
    if (typeof selected !== "string") return;
    void openProjectAt(selected);
  }, [openProjectAt]);

  const saveProject = useCallback(async (forceNewPath = false) => {
    if (!docRef.current) return false;
    let path = forceNewPath ? null : projectPathRef.current;
    if (!path) {
      let selected: string | null = null;
      try {
        selected = await saveDialog({
          defaultPath: `${sanitizeName(docRef.current.title)}.zpproj`,
          filters: [{ name: "Проект «Зато Перевели»", extensions: ["zpproj"] }],
          title: "Сохранить проект",
        });
      } catch (error) {
        notify(`Не удалось открыть диалог сохранения: ${String(error)}`);
        return false;
      }
      if (!selected) return false;
      path = selected;
    }
    setBusy("Сохраняю проект…");
    try {
      const saved = await api.saveProject(
        path,
        itemsRef.current,
        layersRef.current,
        collectMeta()
      );
      projectPathRef.current = saved;
      setProjectPath(saved);
      markSaved();
      // The main file now holds this document; drop its recovery snapshot.
      void api.docDiscardAutosave(docIdRef.current).catch(() => undefined);
      persistSessionRef.current();
      notify(`Проект сохранён: ${saved}`);
      return true;
    } catch (error) {
      notify(`Не удалось сохранить проект: ${String(error)}`);
      return false;
    } finally {
      setBusy(null);
    }
  }, [collectMeta, markSaved, notify]);

  const chooseExportDirectory = useCallback(async () => {
    const selected = await openDialog({
      directory: true,
      multiple: false,
      title: "Папка экспорта",
    });
    if (typeof selected === "string") {
      setExportSettings((previous) => ({ ...previous, directory: selected }));
    }
  }, []);

  const runExport = useCallback(
    async (overrides?: { maxHeight?: number; zip?: boolean; format?: string }) => {
      if (!docRef.current) {
        notify("Сначала откройте главу");
        return;
      }
      let directory = exportRef.current.directory;
      if (!directory) {
        const selected = await openDialog({
          directory: true,
          multiple: false,
          title: "Папка экспорта",
        });
        if (typeof selected !== "string") return;
        directory = selected;
        setExportSettings((previous) => ({ ...previous, directory }));
      }
      const empty = await api
        .exportDirectoryIsEmpty(directory)
        .catch(() => true);
      if (!empty) {
        notify(
          "Папка экспорта не пуста. Экспорт не перезаписывает файлы: выберите пустую папку."
        );
        return;
      }
      const maxHeight = overrides?.maxHeight ?? exportRef.current.maxHeight;
      const zip = overrides?.zip ?? exportRef.current.zip;
      const settings = exportRef.current;
      const pageIndex = settings.scope === "page" ? activePageRef.current : null;
      const pageCount = Math.max(docRef.current.pages ?? 0, pages.length);
      const rangeStart =
        settings.scope === "range"
          ? Math.max(0, Math.min(settings.pageFrom - 1, Math.max(0, pageCount - 1)))
          : null;
      const rangeEnd =
        settings.scope === "range"
          ? Math.min(pageCount, Math.max((rangeStart ?? 0) + 1, settings.pageTo))
          : null;
      setBusy(
        pageIndex !== null
          ? `Рендерю страницу ${pageIndex + 1}…`
          : settings.scope === "range"
          ? `Рендерю страницы ${(rangeStart ?? 0) + 1}–${rangeEnd ?? 0}…`
          : "Рендерю и нарезаю главу…"
      );
      try {
        const result = await api.exportChapterV2(
          directory,
          {
            format: overrides?.format ?? settings.format,
            maxHeight,
            quality: settings.quality,
            scale: settings.scale,
            zip,
            archiveName: sanitizeName(docRef.current.title),
            pageIndex,
            mobileWidth: 720,
            textBoost: 1.2,
            pageStart: rangeStart,
            pageEnd: rangeEnd,
            pageWise:
              settings.scope === "pages" ||
              settings.scope === "range" ||
              (["psd", "pdf"].includes(overrides?.format ?? settings.format) &&
                settings.scope === "chapter"),
          },
          itemsForExport(itemsRef.current, layerListRef.current, layersRef.current)
        );
        setExportResult(result);
        notify(
          pageIndex === null
            ? `Экспорт готов: ${result.pages} файлов`
            : `Страница ${pageIndex + 1} экспортирована: ${result.pages} файл(ов)`
        );
      } catch (error) {
        const text = String(error);
        notify(text.includes("отменён") ? "Экспорт отменён" : `Ошибка экспорта: ${text}`);
      } finally {
        setBusy(null);
      }
    },
    [notify, pages.length]
  );

  const applyVerticalCrop = useCallback(
    async (
      label: string,
      spec: Omit<VerticalCropSpec, "oldHeight">,
      operation: () => Promise<DocInfo>
    ) => {
      if (!docRef.current) return;
      const oldHeight = docRef.current.height;
      const beforeItems = itemsRef.current;
      const beforeGroups = groupsRef.current;
      const beforeRegions = ocrRegionsRef.current;
      const beforeTranslations = translationsRef.current;
      setBusy(`${label}…`);
      try {
        const info = await operation();
        const remapped = remapContentAfterVerticalCrop(
          beforeItems,
          beforeRegions,
          beforeTranslations,
          { ...spec, oldHeight }
        );
        applyDocInfo(info);
        const nextGroups = pruneGroups(beforeGroups, remapped.items);
        pushHistory({
          type: "raster-vector",
          label,
          before: beforeItems,
          after: remapped.items,
          beforeGroups,
          afterGroups: nextGroups,
          beforeOcr: beforeRegions,
          afterOcr: remapped.regions,
          beforeTranslations,
          afterTranslations: remapped.translations,
        });
        itemsRef.current = remapped.items;
        setItems(remapped.items);
        groupsRef.current = nextGroups;
        setGroups(nextGroups);
        ocrRegionsRef.current = remapped.regions;
        setOcrRegions(remapped.regions);
        translationsRef.current = remapped.translations;
        setTranslations(remapped.translations);
        setDirty(true);
        const removed =
          remapped.removedItemIds.length || remapped.removedRegionIds.length
            ? ` Удалено блоков: ${remapped.removedItemIds.length}, OCR-регионов: ${remapped.removedRegionIds.length}.`
            : "";
        notify(`${label}: готово. Высота: ${info.height} px.${removed}`);
      } catch (error) {
        notify(`${label}: ${String(error)}`);
      } finally {
        setBusy(null);
      }
    },
    [applyDocInfo, notify, pushHistory]
  );

  const cropTop = useCallback(
    (pixels: number) => {
      const top = Math.round(pixels);
      if (!docRef.current || top <= 0) return;
      void applyVerticalCrop("Обрезка сверху", { top, bottom: 0 }, () =>
        api.cropVertical(top, 0)
      );
    },
    [applyVerticalCrop]
  );

  const cropBottom = useCallback(
    (pixels: number) => {
      const bottom = Math.round(pixels);
      if (!docRef.current || bottom <= 0) return;
      void applyVerticalCrop("Обрезка снизу", { top: 0, bottom }, () =>
        api.cropVertical(0, bottom)
      );
    },
    [applyVerticalCrop]
  );

  const removeBand = useCallback(() => {
    const current = selectionRef.current;
    if (!current) {
      notify("Сначала выделите полосу рамкой (R)");
      return;
    }
    const pages = pagesRef.current;
    const y0 = Math.round(current.y);
    const y1 = Math.round(current.y + current.h);
    void runRemappedPageOp(
      "Удаление полосы",
      () => api.removeBand(y0, y1),
      (items, regions, translations) =>
        remapContentAfterBandDelete(items, regions, translations, { pages, y0, y1 })
    );
  }, [notify, runRemappedPageOp]);

  const fillSelection = useCallback(async () => {
    const current = selectionRef.current;
    if (!current) {
      notify("Сначала выделите прямоугольник (R)");
      return;
    }
    setBusy("Заливаю выделение…");
    try {
      await api.fillRect(
        Math.round(current.x),
        Math.round(current.y),
        Math.round(current.w),
        Math.round(current.h),
        brushRef.current.color,
        255
      );
      await afterRaster("Заливка выделения");
    } catch (error) {
      notify(`Не удалось залить: ${String(error)}`);
    } finally {
      setBusy(null);
    }
  }, [afterRaster, notify]);

  const applyInpaint = useCallback(async () => {
    if (!docRef.current) return;
    const current = selectionRef.current;
    const mask = maskRef.current;
    if (!current && mask.length === 0) {
      notify("Выделите бабл рамкой (R) или нарисуйте маску (E)");
      return;
    }
    setBusy("Удаляю текст и логотипы…");
    try {
      if (mask.length > 0) {
        await api.inpaintMask(
          mask,
          brushRef.current.inpaintRadius,
          brushRef.current.inpaintMethod
        );
        setMaskPoints([]);
      } else if (current) {
        await api.inpaintRect(
          Math.round(current.x),
          Math.round(current.y),
          Math.round(current.w),
          Math.round(current.h),
          brushRef.current.inpaintRadius,
          brushRef.current.inpaintMethod,
          brushRef.current.smartMask
        );
      }
      await afterRaster("Inpainting");
    } catch (error) {
      notify(`Ошибка inpainting: ${String(error)}`);
    } finally {
      setBusy(null);
    }
  }, [afterRaster, notify]);

  const resetClean = useCallback(async () => {
    setBusy("Возвращаю оригинал…");
    try {
      const info = await api.resetClean();
      setDoc(info);
      docRef.current = info;
      setRev(info.rev);
      pushHistory({ type: "raster", label: "Сброс клина" });
      setDirty(true);
      notify("Слой клина сброшен к оригиналу");
    } catch (error) {
      notify(String(error));
    } finally {
      setBusy(null);
    }
  }, [notify, pushHistory]);

  const applyShapeStyle = useCallback(() => {
    const item = itemsRef.current.find((entry) => entry.id === selectedIdsRef.current[selectedIdsRef.current.length - 1]);
    if (!item || item.kind === "text") {
      notify("Выделите фигуру на холсте");
      return;
    }
    updateItems(
      itemsRef.current.map((entry) =>
        entry.id === item.id ? { ...(item as ShapeItem), ...shapeStyle } : entry
      ),
      "Стиль фигуры"
    );
  }, [notify, shapeStyle, updateItems]);

  const applyTextStyle = useCallback(() => {
    const selected = new Set(selectedIdsRef.current);
    const targets = itemsRef.current.filter(
      (entry) => entry.kind === "text" && selected.has(entry.id)
    );
    if (!targets.length) {
      notify("Выделите текстовый блок на холсте");
      return;
    }
    updateItems(
      itemsRef.current.map((entry) =>
        entry.kind === "text" && selected.has(entry.id)
          ? { ...(entry as TextItem), ...textStyleRef.current }
          : entry
      ),
      "Стиль текста"
    );
    notify(`Стиль применён к блокам: ${targets.length}`);
  }, [notify, updateItems]);

  const applyPreset = useCallback(
    (preset: "dialog" | "thought" | "shout") => {
      const presets: Record<string, Partial<TextStyle>> = {
        dialog: {
          fontSize: 24,
          bold: false,
          italic: false,
          color: "#111111",
          strokeColor: "#ffffff",
          strokeWidth: 0,
          shadow: false,
          align: "center",
          lineSpacing: 1.15,
          bgAlpha: 0,
        },
        thought: {
          fontSize: 22,
          bold: false,
          italic: true,
          color: "#1b1b1b",
          strokeWidth: 0,
          shadow: false,
          align: "left",
          lineSpacing: 1.25,
          bgColor: "#ffffff",
          bgAlpha: 225,
        },
        shout: {
          fontSize: 38,
          bold: true,
          italic: false,
          color: "#ffd400",
          strokeColor: "#111111",
          strokeWidth: 4,
          shadow: true,
          align: "center",
          lineSpacing: 1.05,
          bgAlpha: 0,
        },
      };
      const merged = { ...textStyleRef.current, ...presets[preset] };
      textStyleRef.current = merged;
      setTextStyle(merged);
      const selected = new Set(selectedIdsRef.current);
      const targets = itemsRef.current.filter(
        (entry) => entry.kind === "text" && selected.has(entry.id)
      );
      if (targets.length) {
        updateItems(
          itemsRef.current.map((entry) =>
            entry.kind === "text" && selected.has(entry.id)
              ? { ...(entry as TextItem), ...presets[preset] }
              : entry
          ),
          "Пресет текста"
        );
      }
      notify(`Применён пресет: ${preset === "dialog" ? "Обычный диалог" : preset === "thought" ? "Мысли" : "Звук / Крик"}`);
    },
    [notify, updateItems]
  );

  const updateTranslations = useCallback(
    (next: TranslationItem[], label: string) => {
      const before = translationsRef.current;
      if (JSON.stringify(before) === JSON.stringify(next)) return false;
      pushHistory({
        type: "vector",
        before: itemsRef.current,
        after: itemsRef.current,
        beforeGroups: groupsRef.current,
        afterGroups: groupsRef.current,
        beforeLayers: layerListRef.current,
        afterLayers: layerListRef.current,
        beforeTranslations: before,
        afterTranslations: next,
        label,
      });
      translationsRef.current = next;
      setTranslations(next);
      setDirty(true);
      return true;
    },
    [pushHistory]
  );

  const focusTextItem = useCallback(
    (itemId: string) => {
      const item = itemsRef.current.find((entry) => entry.id === itemId);
      if (!item) return;
      setTool("select");
      setSelectedIds([item.id]);
      const pageIndex = itemPageIndex(item, pages);
      setActivePage(pageIndex);
      canvasRef.current?.goToPage(item.y + item.h / 2);
    },
    [pages]
  );

  const focusTranslation = useCallback(
    (translationId: string) => {
      const translation = translationsRef.current.find((entry) => entry.id === translationId);
      const region = translation?.regionId
        ? ocrRegionsRef.current.find((entry) => entry.id === translation.regionId)
        : undefined;
      setRightTab("translate");
      if (!region) return;
      setSelectedRegionId(region.id);
      setActivePage(region.pageIndex);
      canvasRef.current?.goToPage(region.y + region.h / 2);
    },
    []
  );

  const replaceChapterText = useCallback(
    (
      query: string,
      replacement: string,
      scope: TextSearchScope,
      options: TextSearchOptions,
      includeSource = false
    ) => {
      const itemResult =
        scope === "translations"
          ? { items: itemsRef.current, count: 0 }
          : replaceInTextItems(itemsRef.current, query, replacement, options);
      const translationResult =
        scope === "text"
          ? { translations: translationsRef.current, count: 0 }
          : replaceInTranslations(
              translationsRef.current,
              query,
              replacement,
              options,
              includeSource ? ["source", "target"] : ["target"]
            );
      const total = itemResult.count + translationResult.count;
      if (total === 0) {
        notify("Совпадений не найдено");
        return 0;
      }
      pushHistory({
        type: "vector",
        before: itemsRef.current,
        after: itemResult.items,
        beforeGroups: groupsRef.current,
        afterGroups: groupsRef.current,
        beforeLayers: layerListRef.current,
        afterLayers: layerListRef.current,
        beforeTranslations: translationsRef.current,
        afterTranslations: translationResult.translations,
        label: "Замена по главе",
      });
      itemsRef.current = itemResult.items;
      setItems(itemResult.items);
      translationsRef.current = translationResult.translations;
      setTranslations(translationResult.translations);
      setDirty(true);
      notify(
        `Заменено вхождений: ${total} (текст: ${itemResult.count}, перевод: ${translationResult.count})`
      );
      return total;
    },
    [notify, pushHistory]
  );

  const applyTextStyleToScope = useCallback(
    (style: Partial<TextStyle>, scope: StyleScope, label = "Стиль текста по главе") => {
      const ids = textItemIdsForScope(
        itemsRef.current,
        pages,
        scope,
        activePageRef.current,
        selectedIdsRef.current
      );
      if (!ids.length) {
        notify(
          scope === "selected"
            ? "Выделите текстовые блоки"
            : "На выбранной области нет текстовых блоков"
        );
        return 0;
      }
      const result = applyTextStyleToItems(itemsRef.current, style, ids);
      updateItems(result.items, label);
      notify(`Стиль применён к блокам: ${result.count}`);
      return result.count;
    },
    [notify, pages, updateItems]
  );

  const saveTextPreset = useCallback(
    (name: string, style: TextStyle) => {
      const preset = createTextPreset(name, style);
      setTextPresets((previous) => [...previous, preset]);
      notify(`Пресет сохранён: ${preset.name}`);
      return preset;
    },
    [notify]
  );

  const deleteTextPreset = useCallback(
    (id: string) => {
      setTextPresets((previous) => previous.filter((preset) => preset.id !== id || preset.builtin));
    },
    []
  );

  const applyPresetToScope = useCallback(
    (preset: TextPreset, scope: StyleScope) => {
      textStyleRef.current = { ...preset.style };
      setTextStyle({ ...preset.style });
      return applyTextStyleToScope(preset.style, scope, `Пресет «${preset.name}»`);
    },
    [applyTextStyleToScope]
  );

  const applyGlossaryToAll = useCallback(() => {
    const result = applyGlossary(translationsRef.current, glossaryRef.current);
    if (result.count === 0) {
      notify("Глоссарий не дал совпадений в переводах");
      return 0;
    }
    updateTranslations(result.translations, "Применение глоссария");
    notify(`Глоссарий заменён: ${result.count} вхождений`);
    return result.count;
  }, [notify, updateTranslations]);

  const insertAllTranslations = useCallback(() => {
    const plan = planTranslationInsert(
      translationsRef.current,
      ocrRegionsRef.current
    );
    if (!plan.length) {
      notify("Нет готовых переводов, ещё не вставленных в текст");
      return 0;
    }
    const fallbackLayer =
      layerListRef.current.find((layer) => layer.id === TEXT_LAYER_ID)?.id ??
      layerListRef.current[0]?.id;
    const additions: TextItem[] = [];
    const itemByTranslation = new Map<string, string>();
    for (const { translation, region } of plan) {
      const item: TextItem = {
        id: newId(),
        kind: "text",
        x: region.x,
        y: region.y,
        w: Math.max(120, region.w),
        h: Math.max(60, region.h),
        rotation: 0,
        text: translation.target.trim(),
        ...textStyleRef.current,
        layer: "text",
        ...(fallbackLayer ? { layerId: fallbackLayer } : {}),
      };
      additions.push(item);
      itemByTranslation.set(translation.id, item.id);
    }
    const nextTranslations = translationsRef.current.map((translation) =>
      itemByTranslation.has(translation.id)
        ? {
            ...translation,
            itemId: itemByTranslation.get(translation.id) as string,
            updatedAt: Date.now(),
          }
        : translation
    );
    const nextItems = [...itemsRef.current, ...additions];
    pushHistory({
      type: "vector",
      before: itemsRef.current,
      after: nextItems,
      beforeGroups: groupsRef.current,
      afterGroups: groupsRef.current,
      beforeLayers: layerListRef.current,
      afterLayers: layerListRef.current,
      beforeTranslations: translationsRef.current,
      afterTranslations: nextTranslations,
      label: "Вставка всех переводов",
    });
    itemsRef.current = nextItems;
    setItems(nextItems);
    translationsRef.current = nextTranslations;
    setTranslations(nextTranslations);
    setSelectedIds(additions.map((item) => item.id));
    setDirty(true);
    notify(`Вставлено переводов: ${additions.length}`);
    return additions.length;
  }, [notify, pushHistory]);

  const insertText = useCallback(
    (text: string, rect: Selection, style?: string) => {
      const preset: Partial<TextStyle> =
        style === "shout"
          ? {
              fontSize: 36,
              bold: true,
              color: "#ffd400",
              strokeColor: "#111111",
              strokeWidth: 4,
              shadow: true,
            }
          : style === "thought"
          ? { italic: true, bgAlpha: 220, bgColor: "#ffffff", align: "left" }
          : {};
      const base = { ...textStyleRef.current, ...preset };
      const fontSize = Math.max(
        10,
        Math.min(52, Math.round(Math.sqrt((rect.w * rect.h) / Math.max(1, text.length)) * 0.9))
      );
      const item: TextItem = {
        id: newId(),
        kind: "text",
        x: rect.x,
        y: rect.y,
        w: Math.max(120, rect.w),
        h: Math.max(60, rect.h),
        rotation: 0,
        text,
        ...base,
        fontSize,
        layer: "text",
      };
      insertItemAndEdit(item);
      setTool("select");
    },
    [insertItemAndEdit]
  );

  const sendChat = useCallback(
    async (text: string) => {
      if (!providerRef.current.model) {
        setSettingsOpen(true);
        notify("Выберите модель ИИ в настройках");
        return;
      }
      const userMessage: ChatMessage = { role: "user", content: text };
      let conversation = [...messagesRef.current, userMessage];
      messagesRef.current = conversation;
      setMessages(conversation);
      setChatBusy(true);
      setChatStatus("ИИ думает…");
      try {
        for (let round = 0; round < 4; round += 1) {
          const response = await api.aiChat(
            providerRef.current,
            conversation,
            agentRef.current ? TOOL_DEFS : undefined
          );
          const calls = response.tool_calls ?? [];
          const assistant: ChatMessage = {
            role: "assistant",
            content: response.content || "",
            ...(calls.length ? { tool_calls: calls } : {}),
          };
          conversation = [...conversation, assistant];
          messagesRef.current = conversation;
          setMessages(conversation);
          if (calls.length === 0) break;

          for (const call of calls) {
            setChatStatus(`Выполняю: ${call.name}`);
            const result = await executeTool(call);
            conversation = [
              ...conversation,
              {
                role: "tool",
                tool_call_id: call.id,
                tool_name: call.name,
                content: result,
              },
            ];
            messagesRef.current = conversation;
            setMessages(conversation);
          }
        }
      } catch (error) {
        const message: ChatMessage = {
          role: "assistant",
          content: `Ошибка ИИ: ${String(error)}`,
        };
        conversation = [...conversation, message];
        messagesRef.current = conversation;
        setMessages(conversation);
      } finally {
        setChatBusy(false);
        setChatStatus("");
      }
    },
    // eslint-disable-next-line react-hooks/exhaustive-deps
    [notify]
  );

  async function executeTool(call: ToolCall): Promise<string> {
    const args = (call.arguments ?? {}) as Record<string, unknown>;
    try {
      if (call.name === "crop_banner") {
        const top = Math.max(0, Math.round(Number(args.top_px ?? 0)));
        const bottom = Math.max(0, Math.round(Number(args.bottom_px ?? 0)));
        if (top === 0 && bottom === 0) return "Не указаны пиксели для обрезки.";
        const info = await api.cropVertical(top, bottom);
        setDoc(info);
        docRef.current = info;
        setRev(info.rev);
        pushHistory({ type: "raster", label: "Обрезка баннера" });
        setDirty(true);
        setSelection(null);
        return `Обрезано: сверху ${top} px, снизу ${bottom} px. Новая высота: ${info.height} px.`;
      }
      if (call.name === "translate_selection") {
        const current = selectionRef.current;
        if (!current) {
          return "Нет выделенной области. Попросите пользователя выделить бабл рамкой (R).";
        }
        setChatStatus("Распознаю текст и перевожу…");
        const translation = await api.aiTranslateSelection(
          providerRef.current,
          Math.round(current.x),
          Math.round(current.y),
          Math.round(current.w),
          Math.round(current.h),
          aiTargetPrompt(targetLanguageRef.current)
        );
        lastTranslationRef.current = translation;
        lastTranslationRectRef.current = current;
        setLastTranslation(translation);
        setLastTranslationRect(current);
        return translation;
      }
      if (call.name === "insert_text_bubble") {
        const text = String(args.text ?? lastTranslationRef.current ?? "").trim();
        if (!text) return "Нет текста для вставки.";
        const rect =
          selectionRef.current ??
          lastTranslationRectRef.current ?? { x: 40, y: 40, w: 420, h: 200 };
        insertText(text, rect, typeof args.style === "string" ? args.style : undefined);
        return "Текст вставлен в бабл.";
      }
      if (call.name === "export_chapter") {
        const maxHeight = Number(args.max_height ?? 4000);
        const zip = args.zip === undefined ? true : Boolean(args.zip);
        await runExport({ maxHeight, zip });
        return `Экспорт выполнен: максимальная высота ${maxHeight} px, ZIP: ${zip ? "да" : "нет"}.`;
      }
      return `Неизвестный инструмент: ${call.name}`;
    } catch (error) {
      return `Ошибка инструмента ${call.name}: ${String(error)}`;
    }
  }

  const persistSettings = useCallback(async (next: AiSettings) => {
    const saved = await api.aiSettingsSave(next);
    setAiSettings(saved);
    const active =
      saved.providers.find((item) => item.id === saved.activeProvider) ??
      saved.providers[0];
    if (active) {
      providerRef.current = active;
      setProvider(active);
    }
    return saved;
  }, []);

  const handleKeySet = useCallback(async (providerId: string, apiKey: string) => {
    await api.aiKeySet(providerId, apiKey);
    setKeyStatus((previous) => ({ ...previous, [providerId]: true }));
  }, []);

  const handleKeyDelete = useCallback(async (providerId: string) => {
    await api.aiKeyDelete(providerId);
    setKeyStatus((previous) => ({ ...previous, [providerId]: false }));
  }, []);

  const actionsRef = useRef({
    openFolder,
    openProject,
    saveProject,
    runExport,
    undo,
    redo,
    deleteSelected,
    duplicateSelected,
    copySelected,
    cutSelected,
    pasteClipboard,
    groupSelected,
    ungroupSelected,
    selectAll: () => undefined as void,
  });
  actionsRef.current = {
    openFolder,
    openProject,
    saveProject,
    runExport,
    undo,
    redo,
    deleteSelected,
    duplicateSelected,
    copySelected,
    cutSelected,
    pasteClipboard,
    groupSelected,
    ungroupSelected,
    selectAll: () =>
      setSelectedIds(
        itemsRef.current
          .filter((item) => {
            const map = layerMap(layerListRef.current);
            return itemIsVisible(item, map) && !itemIsLocked(item, map);
          })
          .map((item) => item.id)
      ),
  };

  const toggleSelectedTextFormat = (key: "bold" | "italic" | "underline") => {
    if (!selectedItem || selectedItem.kind !== "text") {
      notify("Выделите текстовый блок");
      return;
    }
    patchItem(
      selectedItem.id,
      { [key]: !(selectedItem as TextItem)[key] },
      "Формат текста"
    );
  };

  useEffect(() => {
    const handler = (event: KeyboardEvent) => {
      if (isTypingTarget(event.target)) return;

      if (event.key === "Escape") {
        if (editingTextIdRef.current) {
          event.preventDefault();
          finishTextEdit(true);
          return;
        }
        if (cropRect || splitPreview) {
          event.preventDefault();
          setCropRect(null);
          setSplitPreview(null);
          setMode("idle");
          return;
        }
        if (selection || maskPoints.length > 0) {
          event.preventDefault();
          setSelection(null);
          setMaskPoints([]);
          return;
        }
        // Nothing modal is active: Escape is the universal "deselect" gesture.
        if (selectedIds.length > 0) {
          event.preventDefault();
          setSelectedIds([]);
          return;
        }
        return;
      }

      if (mode === "text-edit") return;

      // Page navigation. One press scrolls most of a viewport, PageUp/PageDown
      // a full one, Home/End jump to the strip edges.
      const navKeys: Record<string, number> = {
        ArrowDown: 0.85,
        ArrowUp: -0.85,
        PageDown: 0.95,
        PageUp: -0.95,
      };
      const step = navKeys[event.key];
      if (step !== undefined && !event.ctrlKey && !event.metaKey) {
        event.preventDefault();
        canvasRef.current?.scrollByViewport(step);
        return;
      }
      if (event.key === "Home" && !event.ctrlKey && !event.metaKey) {
        event.preventDefault();
        canvasRef.current?.goToPage(0);
        return;
      }
      if (event.key === "End" && !event.ctrlKey && !event.metaKey) {
        event.preventDefault();
        const last = pagesRef.current[pagesRef.current.length - 1];
        if (last) canvasRef.current?.goToPage(last.y);
        return;
      }

      const id = shortcutFor(event);
      if (!id) return;
      event.preventDefault();

      if (id.startsWith("tool.")) {
        changeTool(id.slice("tool.".length) as Tool);
        return;
      }

      switch (id) {
        case "file.new":
          void newProject();
          break;
        case "file.open":
          void openFolder();
          break;
        case "file.openArchive":
          void openArchive();
          break;
        case "file.openProject":
          void openProject();
          break;
        case "file.save":
          void saveProject();
          break;
        case "file.saveAs":
          void saveProject(true);
          break;
        case "file.export":
          void runExport();
          break;
        case "edit.undo":
          void undo();
          break;
        case "edit.redo":
          void redo();
          break;
        case "edit.cut":
          cutSelected();
          break;
        case "edit.copy":
          copySelected();
          break;
        case "edit.paste":
          void pasteClipboard();
          break;
        case "edit.selectAll":
          actionsRef.current.selectAll();
          break;
        case "edit.duplicate":
          duplicateSelected();
          break;
        case "edit.group":
          groupSelected();
          break;
        case "edit.ungroup":
          ungroupSelected();
          break;
        case "edit.delete":
          deleteSelected();
          break;
        case "edit.bold":
          toggleSelectedTextFormat("bold");
          break;
        case "edit.italic":
          toggleSelectedTextFormat("italic");
          break;
        case "edit.underline":
          toggleSelectedTextFormat("underline");
          break;
        case "view.split":
          setSplitView((value) => !value);
          break;
        case "window.new":
          windowActionsRef.current.open("compare");
          break;
        case "window.page":
          windowActionsRef.current.open("page");
          break;
        case "window.original":
          windowActionsRef.current.open("original");
          break;
        case "window.translation":
          windowActionsRef.current.open("translation");
          break;
        case "window.close":
          windowActionsRef.current.closeActive();
          break;
        case "window.next":
          windowActionsRef.current.cycle();
          break;
        case "window.syncZoom":
          windowActionsRef.current.toggleSync("zoom");
          break;
        case "window.syncPan":
          windowActionsRef.current.toggleSync("pan");
          break;
        case "view.theme":
          setTheme((value) => (value === "light" ? "dark" : "light"));
          break;
        case "view.grid":
          setShowGrid((value) => !value);
          break;
        case "view.compare":
          if (!splitView) setCompareMode((value) => !value);
          break;
        case "view.fit":
          canvasRef.current?.fitWidth();
          break;
        case "view.actual":
          canvasRef.current?.actualSize();
          break;
        case "view.zoomIn":
          canvasRef.current?.zoomIn();
          break;
        case "view.zoomOut":
          canvasRef.current?.zoomOut();
          break;
        case "help.shortcuts":
          setHotkeysOpen(true);
          break;
        default:
          break;
      }
    };
    window.addEventListener("keydown", handler);
    return () => window.removeEventListener("keydown", handler);
  }, [
    changeTool,
    copySelected,
    cropRect,
    cutSelected,
    deleteSelected,
    duplicateSelected,
    finishTextEdit,
    groupSelected,
    mode,
    newProject,
    openArchive,
    openFolder,
    openProject,
    pasteClipboard,
    redo,
    runExport,
    saveProject,
    selection,
    splitPreview,
    splitView,
    toggleSelectedTextFormat,
    undo,
    ungroupSelected,
  ]);

  useEffect(() => {
    const timer = setInterval(() => {
      void autosaveDirtyDocs();
    }, 3 * 60 * 1000);
    return () => clearInterval(timer);
  }, [autosaveDirtyDocs]);

  // Persist the multi-document session whenever the tab set, active tab or
  // dirty state changes (debounced), so a crash still restores the workspace.
  useEffect(() => {
    if (!docTabs.length) return;
    const timer = setTimeout(() => persistSession(), 600);
    return () => clearTimeout(timer);
  }, [docTabs, docId, dirty, persistSession]);

  const translateAbortRef = useRef<AbortController | null>(null);

  useEffect(() => {
    saveTheme(theme);
    applyTheme(theme);
  }, [theme]);

  useEffect(() => {
    api
      .ocrStatus()
      .then(setOcrStatus)
      .catch(() => undefined);
  }, []);

  useEffect(() => {
    const handler = () => {
      if (!dirtyRef.current) {
        void api.markSessionClean().catch(() => undefined);
      }
    };
    window.addEventListener("beforeunload", handler);
    return () => window.removeEventListener("beforeunload", handler);
  }, []);

  // --- Multi-window orchestration -----------------------------------------
  // The editor stays the single source of truth. Satellite windows receive a
  // snapshot of the vector/OCR state and re-fetch raster tiles from the shared
  // Rust document, so no document data is duplicated.
  const publishSnapshotRef = useRef<() => void>(() => undefined);
  const snapshotSeqRef = useRef(0);

  const publishSnapshot = useCallback(() => {
    const currentDoc = docRef.current;
    if (!currentDoc) return;
    snapshotSeqRef.current += 1;
    const snapshot: WindowSnapshot = {
      seq: snapshotSeqRef.current,
      documentTitle: currentDoc.title,
      documentPath: currentDoc.path ?? null,
      width: currentDoc.width,
      height: currentDoc.height,
      pages: pagesRef.current,
      rev: currentDoc.rev,
      items: renderItemsRef.current,
      ocrRegions: ocrRegionsRef.current,
      translations: translationsRef.current,
      versions: versionsRef.current,
      layers: layerListRef.current,
      meta: metaRef.current,
      updatedAt: Date.now(),
    };
    api.publishWindowSnapshot(snapshot).catch(() => undefined);
  }, []);
  publishSnapshotRef.current = publishSnapshot;

  useEffect(() => {
    if (!doc || !viewWindowsRef.current.length) return;
    const timer = window.setTimeout(() => publishSnapshotRef.current(), 150);
    return () => window.clearTimeout(timer);
  }, [doc, rev, items, ocrRegions, translations, versions, layerList, meta, pages]);

  useEffect(() => {
    api.setMainDirty(dirty).catch(() => undefined);
  }, [dirty]);

  useEffect(() => {
    const onFocus = () => setActiveWindowId("main");
    window.addEventListener("focus", onFocus);
    return () => window.removeEventListener("focus", onFocus);
  }, []);

  useEffect(() => {
    api
      .setMainTitle(doc ? windowTitle(doc.title, "editor") : "Зато Перевели Studio")
      .catch(() => undefined);
  }, [doc?.title]);

  useEffect(() => {
    let alive = true;
    const stops: Array<() => void> = [];
    api
      .listViewWindows()
      .then((list) => {
        if (alive) setViewWindows(normalizeWindows(list));
      })
      .catch(() => undefined);
    import("@tauri-apps/api/event")
      .then(async ({ listen }) => {
        const stopWindows = await listen<WindowDescriptor[]>(
          "zps://windows-changed",
          (event) => setViewWindows(normalizeWindows(event.payload))
        );
        const stopReady = await listen<{ id: string }>(VIEWER_READY_EVENT, (event) => {
          setActiveWindowId(event.payload.id);
          publishSnapshotRef.current();
        });
        const stopFocus = await listen<{ id: string }>("zps://viewer-focused", (event) => {
          setActiveWindowId(event.payload.id);
        });
        const stopClose = await listen("zps://close-requested", () => {
          if (dirtyRef.current) {
            setClosePromptOpen(true);
          } else {
            void api
              .closeMainWindow()
              .catch((error) =>
                setToast(`Не удалось закрыть приложение: ${String(error)}`)
              );
          }
        });
        if (!alive) {
          stopWindows();
          stopReady();
          stopFocus();
          stopClose();
          return;
        }
        stops.push(stopWindows, stopReady, stopFocus, stopClose);
      })
      .catch(() => undefined);
    return () => {
      alive = false;
      stops.forEach((stop) => stop());
    };
  }, []);

  useEffect(() => {
    let alive = true;
    api
      .loadWorkspacesBackend()
      .then((raw) => {
        if (!alive || !Array.isArray(raw)) return;
        const backend = raw
          .map(sanitizeWorkspace)
          .filter((value): value is Workspace => !!value);
        if (backend.length) setWorkspaces(backend);
      })
      .catch(() => undefined)
      .finally(() => {
        if (alive) setWorkspacesLoaded(true);
      });
    return () => {
      alive = false;
    };
  }, []);

  const persistWorkspaces = useCallback((next: Workspace[]) => {
    setWorkspaces(next);
    saveWorkspaces(next);
    api.saveWorkspacesBackend(next).catch(() => undefined);
  }, []);

  useEffect(() => {
    if (activeWorkspaceId) saveLastWorkspaceId(activeWorkspaceId);
  }, [activeWorkspaceId]);

  useEffect(() => {
    if (workspaceOfferId || workspaceOfferCheckedRef.current) return;
    if (!workspacesLoaded || !workspaces.length) return;
    workspaceOfferCheckedRef.current = true;
    const offer = pickRestoreOffer(workspaces, loadLastWorkspaceId());
    if (offer) setWorkspaceOfferId(offer.id);
  }, [workspaces, workspaceOfferId, workspacesLoaded]);

  const workspaceOffer = workspaceOfferId
    ? workspaces.find((workspace) => workspace.id === workspaceOfferId) ?? null
    : null;

  const openViewWindow = useCallback(
    async (kind: ViewerKind, pageIndex = activePageRef.current) => {
      if (!docRef.current) {
        notify("Сначала откройте главу");
        return;
      }
      try {
        const info = await api.createViewWindow({
          kind,
          pageIndex,
          documentTitle: docRef.current.title,
        });
        setViewWindows((previous) => normalizeWindows([...previous, info]));
        setActiveWindowId(info.id);
        window.setTimeout(() => publishSnapshotRef.current(), 250);
      } catch (error) {
        notify(`Не удалось открыть окно: ${String(error)}`);
      }
    },
    [notify]
  );

  const closeViewWindowById = useCallback(
    async (id: string) => {
      try {
        await api.closeViewWindow(id);
      } catch (error) {
        notify(String(error));
        return;
      }
      setViewWindows((previous) => previous.filter((window) => window.id !== id));
      setActiveWindowId((current) => (current === id ? "main" : current));
    },
    [notify]
  );

  const closeAllViewWindows = useCallback(async () => {
    try {
      await api.closeAllViewWindows();
    } catch (error) {
      notify(String(error));
      return;
    }
    setViewWindows([]);
    setActiveWindowId("main");
  }, [notify]);

  const focusWindow = useCallback(
    async (id: string) => {
      setActiveWindowId(id);
      try {
        if (id === "main") await api.focusMainWindow();
        else await api.focusViewWindow(id);
      } catch (error) {
        notify(String(error));
      }
    },
    [notify]
  );

  const cycleWindow = useCallback(() => {
    const ids = ["main", ...viewWindows.map((window) => window.id)];
    const index = ids.indexOf(activeWindowId);
    const next = ids[(index + 1) % ids.length];
    void focusWindow(next);
  }, [activeWindowId, focusWindow, viewWindows]);

  const openWindowsPanel = useCallback(async () => {
    try {
      setViewWindows(normalizeWindows(await api.listViewWindows()));
    } catch {
      // The registry list is still usable; geometry is only a display detail.
    }
    setWindowsPanelOpen(true);
  }, []);

  const toggleSplitSync = useCallback(
    (key: "zoom" | "pan" | "scroll" | "page") => {
      const current = loadSplitSync();
      saveSplitSync({ ...current, [key]: !current[key] });
      setSplitKey((value) => value + 1);
    },
    []
  );

  windowActionsRef.current = {
    open: (kind) => {
      void openViewWindow(kind);
    },
    closeActive: () => {
      if (activeWindowId !== "main") void closeViewWindowById(activeWindowId);
    },
    cycle: cycleWindow,
    toggleSync: toggleSplitSync,
  };

  const currentWorkspaceView = useCallback((): WorkspaceView => {
    const layout = loadSplitLayout();
    return {
      activePage: activePageRef.current,
      zoom,
      splitRatio: layout.ratio,
      splitLayout: layout.layout,
      splitLeftSource: layout.leftSource,
      splitRightSource: layout.rightSource,
      splitOpen: splitView,
      sync: loadSplitSync(),
    };
  }, [splitView, zoom]);

  const saveCurrentWorkspace = useCallback(async () => {
    const document = docRef.current;
    if (!document) {
      notify("Сначала откройте главу");
      return;
    }
    const name = window.prompt("Название рабочего пространства", document.title);
    if (name === null) return;
    let windows = viewWindows;
    try {
      windows = normalizeWindows(await api.listViewWindows());
      setViewWindows(windows);
    } catch {
      // Geometry is best-effort; the in-memory descriptors are still usable.
    }
    const workspace = captureWorkspace(
      name,
      document.title,
      document.path ?? null,
      windows,
      currentWorkspaceView(),
      activeWorkspaceId &&
        workspaces.find((entry) => entry.id === activeWorkspaceId)?.name === name.trim()
        ? activeWorkspaceId
        : undefined
    );
    const next = upsertWorkspace(workspaces, workspace);
    persistWorkspaces(next);
    setActiveWorkspaceId(workspace.id);
    notify(`Рабочее пространство «${workspace.name}» сохранено`);
  }, [
    activeWorkspaceId,
    currentWorkspaceView,
    notify,
    persistWorkspaces,
    viewWindows,
    workspaces,
  ]);

  const restoreWorkspaceById = useCallback(
    async (id: string) => {
      if (!docRef.current) {
        notify("Сначала откройте главу");
        return;
      }
      const workspace = workspaces.find((entry) => entry.id === id);
      if (!workspace) return;
      const plan = planWorkspaceRestore(
        workspace,
        docRef.current?.title ?? "",
        docRef.current?.path ?? null
      );
      if (!plan.canRestore) {
        notify(plan.reason ?? "Документ не открыт");
        return;
      }
      saveSplitLayout({
        ratio: plan.view.splitRatio,
        mobile: false,
        leftSource: plan.view.splitLeftSource,
        rightSource: plan.view.splitRightSource,
        layout: plan.view.splitLayout,
      });
      saveSplitSync(plan.view.sync);
      const pageCount = pagesRef.current.length;
      setActivePage(clampPageIndex(plan.view.activePage, pageCount));
      setZoom(plan.view.zoom);
      canvasRef.current?.setZoom(plan.view.zoom);
      setSplitKey((value) => value + 1);
      setSplitView(plan.view.splitOpen);
      setActiveWorkspaceId(workspace.id);
      try {
        await api.closeAllViewWindows();
      } catch (error) {
        notify(`Не удалось закрыть старые окна: ${String(error)}`);
        return;
      }
      const created: WindowDescriptor[] = [];
      let failed = 0;
      for (const window of plan.windows) {
        try {
          created.push(
            await api.createViewWindow({
              kind: window.kind as ViewerKind,
              pageIndex: clampPageIndex(window.pageIndex, pageCount),
              documentTitle: window.documentTitle,
              width: window.width,
              height: window.height,
              x: window.x,
              y: window.y,
              maximized: window.maximized,
            })
          );
        } catch {
          failed += 1;
        }
      }
      setViewWindows(normalizeWindows(created));
      window.setTimeout(() => publishSnapshotRef.current(), 250);
      if (failed) {
        notify(
          `Рабочее пространство «${workspace.name}»: окон ${created.length}, ошибок ${failed}`
        );
      } else {
        notify(`Рабочее пространство «${workspace.name}» восстановлено`);
      }
    },
    [notify, workspaces]
  );

  const renameWorkspaceById = useCallback(
    (id: string) => {
      const workspace = workspaces.find((entry) => entry.id === id);
      if (!workspace) return;
      const name = window.prompt("Новое название рабочего пространства", workspace.name);
      if (name === null || !name.trim()) return;
      const next = upsertWorkspace(workspaces, {
        ...workspace,
        name: name.trim().slice(0, 80),
        updatedAt: Date.now(),
      });
      persistWorkspaces(next);
      notify("Рабочее пространство переименовано");
    },
    [notify, persistWorkspaces, workspaces]
  );

  const deleteWorkspaceById = useCallback(
    (id: string) => {
      const next = deleteWorkspace(workspaces, id);
      persistWorkspaces(next);
      if (activeWorkspaceId === id) {
        setActiveWorkspaceId(null);
        saveLastWorkspaceId(null);
      }
      notify("Рабочее пространство удалено");
    },
    [activeWorkspaceId, notify, persistWorkspaces, workspaces]
  );

  const handleCloseSave = useCallback(async () => {
    setClosingApp(true);
    const saved = await saveProject();
    setClosingApp(false);
    if (!saved) return;
    setClosePromptOpen(false);
    try {
      await api.closeMainWindow();
    } catch (error) {
      notify(`Не удалось закрыть приложение: ${String(error)}`);
    }
  }, [notify, saveProject]);

  const handleCloseDiscard = useCallback(async () => {
    setClosePromptOpen(false);
    setClosingApp(true);
    // The user explicitly discarded changes; do not offer them again through
    // the crash-recovery prompt on the next launch.
    await api.markSessionClean().catch(() => undefined);
    try {
      await api.closeMainWindow();
    } catch (error) {
      setClosingApp(false);
      notify(`Не удалось закрыть приложение: ${String(error)}`);
    }
  }, [notify]);

  const handleUnsavedSave = useCallback(async () => {
    if (!pendingUnsaved) return;
    setUnsavedBusy(true);
    const saved = await saveProject();
    setUnsavedBusy(false);
    if (!saved) return;
    const action = pendingUnsaved;
    setPendingUnsaved(null);
    await action.run();
  }, [pendingUnsaved, saveProject]);

  const handleUnsavedDiscard = useCallback(async () => {
    const action = pendingUnsaved;
    setPendingUnsaved(null);
    if (action) await action.run();
  }, [pendingUnsaved]);

  const handleUnsavedCancel = useCallback(() => {
    setPendingUnsaved(null);
  }, []);

  const mergeRegions = useCallback(
    (incoming: OcrRegion[], label = "OCR") => {
      const map = new Map(ocrRegionsRef.current.map((region) => [region.id, region]));
      incoming.forEach((region) => map.set(region.id, region));
      const next = Array.from(map.values()).sort(
        (left, right) =>
          left.pageIndex - right.pageIndex || left.order - right.order
      );
      commitContent({ ocr: next }, label);
    },
    [commitContent]
  );

  const runOcrPage = useCallback(
    async (language: string) => {
      if (!docRef.current) return;
      setOcrBusy(true);
      try {
        const result = await api.ocrPage(activePage, language);
        mergeRegions(result.regions, `OCR страницы ${activePage + 1}`);
        notify(
          `OCR страницы ${activePage + 1}: ${result.regions.length} блоков за ${(result.elapsedMs / 1000).toFixed(1)} с`
        );
      } catch (error) {
        notify(`OCR не выполнен: ${String(error)}`);
      } finally {
        setOcrBusy(false);
      }
    },
    [activePage, mergeRegions, notify]
  );

  const runOcrChapter = useCallback(
    async (language: string, skipExisting = true) => {
      if (!docRef.current) return;
      const donePages = skipExisting
        ? Array.from(new Set(ocrRegionsRef.current.map((region) => region.pageIndex)))
        : [];
      const remaining = Math.max(1, pages.length - donePages.length);
      setOcrBusy(true);
      setOcrProgress({ done: 0, total: remaining, page: 0, regions: 0, error: null, cancelled: false });
      let unlisten: (() => void) | undefined;
      try {
        unlisten = await listen<OcrProgress>("ocr-progress", (event) =>
          setOcrProgress(event.payload)
        );
        const result = await api.ocrChapter(language, donePages);
        mergeRegions(result.pages.flatMap((page) => page.regions), "OCR главы");
        notify(
          `OCR главы: ${result.processedPages} стр., ${result.totalRegions} блоков, пустых ${result.emptyPages}, пропущено ${result.skippedPages}, низкая точность ${result.lowConfidence}, ${(result.elapsedMs / 1000).toFixed(1)} с${result.cancelled ? " (отменено)" : ""}`
        );
        if (result.errors.length) {
          console.warn("OCR errors", result.errors);
        }
      } catch (error) {
        notify(`OCR главы не выполнен: ${String(error)}`);
      } finally {
        unlisten?.();
        setOcrBusy(false);
        setOcrProgress(null);
      }
    },
    [mergeRegions, notify, pages.length]
  );

  const cancelOcr = useCallback(() => {
    void api.ocrCancel().catch(() => undefined);
  }, []);

  const updateRegion = useCallback(
    (id: string, text: string, confidence?: number, language?: string) => {
      const next = ocrRegionsRef.current.map((region) =>
        region.id === id
          ? {
              ...region,
              text,
              ...(confidence === undefined ? {} : { confidence }),
              ...(language ? { language } : {}),
            }
          : region
      );
      commitContent({ ocr: next }, "Изменение OCR", `ocr:${id}:text`);
    },
    [commitContent]
  );

  const moveRegion = useCallback((id: string, x: number, y: number, w: number, h: number) => {
    const next = ocrRegionsRef.current.map((region) => {
      if (region.id !== id) return region;
      const page = pagesRef.current[region.pageIndex];
      const width = Math.max(8, page ? Math.min(w, page.width) : w);
      const height = Math.max(8, page ? Math.min(h, page.height) : h);
      const minY = page?.y ?? 0;
      const maxY = page ? page.y + page.height - height : y;
      return {
        ...region,
        x: Math.max(0, page ? Math.min(x, page.width - width) : x),
        y: Math.max(minY, Math.min(y, maxY)),
        w: width,
        h: height,
      };
    });
    commitContent({ ocr: next }, "Перемещение OCR-рамки");
  }, [commitContent]);

  const deleteRegion = useCallback(
    (id: string) => {
      const next = ocrRegionsRef.current.filter((region) => region.id !== id);
      commitContent({ ocr: next }, "Удаление OCR-рамки");
      setSelectedRegionId((current) => (current === id ? null : current));
    },
    [commitContent]
  );

  const recognizeOcrRegions = useCallback(
    async (ids: string[]) => {
      const targets = ocrRegionsRef.current.filter(
        (region) => ids.includes(region.id) && !region.excluded
      );
      if (!targets.length) {
        notify("Нет OCR-регионов для распознавания");
        return;
      }
      ocrRegionCancelRef.current = false;
      const originDocId = docIdRef.current;
      const originEpoch = documentEpochRef.current;
      setOcrRegionBusy(true);
      setOcrRegionProgress({ done: 0, total: targets.length });
      let done = 0;
      let failures = 0;
      let next = ocrRegionsRef.current;
      try {
        for (const region of targets) {
          if (ocrRegionCancelRef.current) break;
          const page = pagesRef.current[region.pageIndex];
          const rect = regionPageRect(region, page?.y ?? 0);
          try {
            const result = await api.ocrRegion(
              region.pageIndex,
              rect.x,
              rect.y,
              rect.w,
              rect.h,
              region.language || ocrToolLang
            );
            next = next.map((entry) =>
              entry.id === region.id
                ? {
                    ...entry,
                    text: result.text,
                    confidence: result.confidence,
                    language: region.language || ocrToolLang,
                  }
                : entry
            );
          } catch {
            failures += 1;
          }
          done += 1;
          setOcrRegionProgress({ done, total: targets.length });
        }
        if (next !== ocrRegionsRef.current) {
          // Drop the batch if the user switched or reopened the document while
          // OCR was running — the result belongs to the document it started in.
          if (docIdRef.current !== originDocId || documentEpochRef.current !== originEpoch) {
            notify("Распознавание отменено: документ переключён");
            return;
          }
          // One undo step for a batch, and partial successes survive a failure
          // or a cancel in the middle of the loop.
          commitContent({ ocr: next }, "Распознавание OCR-регионов");
        }
      } finally {
        setOcrRegionBusy(false);
        setOcrRegionProgress(null);
      }
      notify(
        `Распознано регионов: ${done - failures} из ${targets.length}` +
          (failures ? `, ошибок: ${failures}` : "") +
          (ocrRegionCancelRef.current ? " (отменено)" : "")
      );
    },
    [notify, ocrToolLang, updateRegion]
  );

  const cancelOcrRegions = useCallback(() => {
    ocrRegionCancelRef.current = true;
  }, []);

  const selectRegion = useCallback(
    (region: OcrRegion | null) => {
      setSelectedRegionId(region?.id ?? null);
      if (region) {
        const page = pages[region.pageIndex];
        if (page) selectPage(page, region.pageIndex);
      }
    },
    [pages, selectPage]
  );

  const createTextFromRegion = useCallback(
    (region: OcrRegion, text?: string) => {
      const content = (text ?? region.text).trim();
      if (!content) return;
      const item: TextItem = {
        id: newId(),
        kind: "text",
        x: region.x,
        y: region.y,
        w: Math.max(120, region.w),
        h: Math.max(60, region.h),
        rotation: 0,
        text: content,
        ...textStyleRef.current,
        layer: "text",
      };
      const nextTranslations = translationsRef.current.map((translation) =>
        translation.regionId === region.id
          ? { ...translation, itemId: item.id, updatedAt: Date.now() }
          : translation
      );
      insertItemAndEdit(item, { translations: nextTranslations });
      notify("Текстовый объект создан");
    },
    [insertItemAndEdit, notify]
  );

  const ensureTranslations = useCallback((ids: string[]) => {
    const regions = ocrRegionsRef.current.filter((region) => ids.includes(region.id));
    const existing = new Map(
      translationsRef.current.map((translation) => [translation.regionId, translation])
    );
    const additions: TranslationItem[] = [];
    for (const region of regions) {
      if (!existing.has(region.id)) {
        const translation: TranslationItem = {
          id: newId(),
          regionId: region.id,
          itemId: null,
          source: region.text,
          target: "",
          status: "pending",
          updatedAt: Date.now(),
        };
        existing.set(region.id, translation);
        additions.push(translation);
      }
    }
    if (additions.length) {
      commitContent(
        { translations: [...translationsRef.current, ...additions] },
        "Добавление переводов"
      );
    }
    return { regions, translations: Array.from(existing.values()) };
  }, [commitContent]);

  const translateRegions = useCallback(
    async (ids: string[]) => {
      if (!ids.length) {
        notify("Нет выбранных OCR-блоков для перевода");
        return;
      }
      if (!providerRef.current.model) {
        setSettingsOpen(true);
        notify("Выберите модель ИИ в настройках");
        return;
      }
      const { translations: all } = ensureTranslations(ids);
      const pending = all.filter(
        (translation) =>
          translation.regionId &&
          ids.includes(translation.regionId) &&
          translation.status !== "edited"
      );
      if (!pending.length) {
        notify("Все выбранные блоки уже переведены вручную");
        return;
      }
      const controller = new AbortController();
      translateAbortRef.current = controller;
      // Capture the immutable request context: the result must be applied to
      // this document/regions only, never to whatever is active on completion.
      const requestId = newId();
      const originRegions = ocrRegionsRef.current.filter((region) =>
        pending.some((translation) => translation.regionId === region.id)
      );
      const requestContext = makeRequestContext(
        docIdRef.current,
        documentEpochRef.current,
        requestId,
        originRegions
      );
      setTranslateBusy(true);
      setTranslateProgress({ done: 0, total: pending.length });
      try {
        const results = await runQueue(pending, {
          batchSize: 6,
          retries: 2,
          signal: controller.signal,
          onProgress: (done, total) => setTranslateProgress({ done, total }),
          worker: async (batch) => {
            try {
              const response = await api.aiTranslateBatch(
                providerRef.current,
                batch.map((translation) => ({
                  id: translation.id,
                  text: translation.source,
                })),
                aiTargetPrompt(targetLanguageRef.current),
                glossaryRef.current,
                translationContext(
                  batch,
                  ocrRegionsRef.current,
                  docRef.current?.title ?? "",
                  contextRadius(contextLevelRef.current)
                ),
                aiInstructionsRef.current,
                undefined
              );
              const byId = new Map(response.map((entry) => [entry.id, entry.text]));
              return batch.map(
                (translation) =>
                  byId.get(translation.id) ?? new Error("Модель не вернула перевод")
              );
            } catch (error) {
              return batch.map(() =>
                error instanceof Error ? error : new Error(String(error))
              );
            }
          },
        });
        const byId = new Map<string, string>();
        const errors = new Map<string, string>();
        results.forEach((result) => {
          const id = pending[result.index]?.id;
          if (!id) return;
          if (result.value) byId.set(id, result.value);
          else if (result.error) errors.set(id, result.error);
        });
        const plan = planRequestApply(
          requestContext,
          {
            docId: docIdRef.current,
            docEpoch: documentEpochRef.current,
            exists: true,
          },
          ocrRegionsRef.current,
          appliedRequestsRef.current
        );
        if (!plan.apply) {
          notify("Перевод отменён: документ переключён или закрыт");
          return;
        }
        appliedRequestsRef.current.add(requestId);
        const valid = new Set(plan.validRegionIds);
        const nextTranslations = translationsRef.current.map((translation) => {
          const regionId = translation.regionId ?? "";
          if (!valid.has(regionId)) return translation;
          if (byId.has(translation.id)) {
            return {
              ...translation,
              target: byId.get(translation.id) as string,
              status: "translated" as const,
              provider: providerRef.current.name,
              model: providerRef.current.model,
              error: undefined,
              updatedAt: Date.now(),
            };
          }
          if (errors.has(translation.id)) {
            return {
              ...translation,
              status: "error" as const,
              error: errors.get(translation.id),
              updatedAt: Date.now(),
            };
          }
          return translation;
        });
        const appliedCount = pending.filter(
          (translation) => translation.regionId && valid.has(translation.regionId)
        ).length;
        if (appliedCount === 0) {
          notify("Перевод отменён: исходный текст изменился");
          return;
        }
        commitContent({ translations: nextTranslations }, "Перевод");
        notify(
          `Переведено: ${byId.size} из ${pending.length}${errors.size ? `, ошибок: ${errors.size}` : ""}`
        );
      } finally {
        translateAbortRef.current = null;
        setTranslateBusy(false);
        setTranslateProgress(null);
      }
    },
    [commitContent, ensureTranslations, notify]
  );

  const cancelTranslation = useCallback(() => {
    translateAbortRef.current?.abort();
  }, []);

  const applyMangaProfile = useCallback(
    (id: string) => {
      const profile = profiles.find((entry) => entry.id === id);
      if (!profile) return;
      setTargetLanguage(profile.targetLanguage);
      setOcrToolLang(profile.ocrLanguage);
      setContextLevel(profile.contextLevel);
      setAiInstructions(profile.aiInstructions);
      setGlossary(profile.glossary.map((entry) => ({ ...entry })));
      setTextStyle((previous) => ({ ...previous, ...profile.textStyle }));
      setActiveProfileId(profile.id);
      setDirty(true);
      notify(`Профиль «${profile.name}» применён`);
    },
    [profiles, notify]
  );

  const saveMangaProfile = useCallback(
    (name: string) => {
      const existing = activeProfileId
        ? profiles.find((entry) => entry.id === activeProfileId)
        : undefined;
      const trimmed = name.trim();
      const profile = captureProfile(
        {
          name: trimmed,
          ocrLanguage: ocrToolLang,
          targetLanguage,
          contextLevel,
          aiInstructions,
          glossary: glossaryRef.current,
          textStyle: textStyleRef.current,
        },
        existing && existing.name === trimmed ? existing.id : undefined
      );
      const next = upsertProfile(profiles, profile);
      setProfiles(next);
      saveProfiles(next);
      setActiveProfileId(profile.id);
      notify(`Профиль «${profile.name}» сохранён`);
    },
    [activeProfileId, profiles, ocrToolLang, targetLanguage, contextLevel, aiInstructions, notify]
  );

  const removeMangaProfile = useCallback(
    (id: string) => {
      const next = deleteProfile(profiles, id);
      setProfiles(next);
      saveProfiles(next);
      if (activeProfileId === id) setActiveProfileId(null);
      notify("Профиль удалён");
    },
    [profiles, activeProfileId, notify]
  );

  const updateTranslationTarget = useCallback((id: string, target: string) => {
    const next = translationsRef.current.map((translation) =>
      translation.id === id
        ? {
            ...translation,
            target,
            status: "edited" as const,
            error: undefined,
            updatedAt: Date.now(),
          }
        : translation
    );
    translationsRef.current = next;
    setTranslations(next);
    setDirty(true);
  }, []);

  const insertTranslation = useCallback(
    (translation: TranslationItem) => {
      const region = ocrRegionsRef.current.find(
        (value) => value.id === translation.regionId
      );
      const rect = region
        ? { x: region.x, y: region.y, w: region.w, h: region.h }
        : { x: 40, y: 40, w: 320, h: 120 };
      const item: TextItem = {
        id: newId(),
        kind: "text",
        x: rect.x,
        y: rect.y,
        w: Math.max(120, rect.w),
        h: Math.max(60, rect.h),
        rotation: 0,
        text: translation.target || translation.source,
        ...textStyleRef.current,
        layer: "text",
      };
      const nextTranslations = translationsRef.current.map((value) =>
        value.id === translation.id
          ? { ...value, itemId: item.id, updatedAt: Date.now() }
          : value
      );
      insertItemAndEdit(item, { translations: nextTranslations });
    },
    [insertItemAndEdit]
  );

  const cleanRegionIds = useCallback(
    async (ids: string[]) => {
      const regions = ocrRegionsRef.current.filter(
        (region) => ids.includes(region.id) && !region.excluded
      );
      if (!regions.length) {
        notify("Нет OCR-блоков для очистки");
        return;
      }
      setBusy(`Очищаю блоки: 0/${regions.length}`);
      setCleanProgress({ done: 0, total: regions.length });
      let unlisten: (() => void) | undefined;
      try {
        unlisten = await listen<{ done: number; total: number }>("clean-progress", (event) => {
          setCleanProgress(event.payload);
          setBusy(`Очищаю блоки: ${event.payload.done}/${event.payload.total}`);
        });
        await api.cleanRegions(
          regions.map((region) => ({
            x: Math.round(region.x),
            y: Math.round(region.y),
            w: Math.round(region.w),
            h: Math.round(region.h),
          })),
          brushRef.current.inpaintRadius,
          brushRef.current.inpaintMethod,
          brushRef.current.smartMask
        );
        await afterRaster("Очистка OCR");
        notify(`Очищено блоков: ${regions.length}`);
      } catch (error) {
        notify(`Очистка не выполнена: ${String(error)}`);
      } finally {
        unlisten?.();
        setCleanProgress(null);
        setBusy(null);
      }
    },
    [afterRaster, notify]
  );

  const toggleRegionExcluded = useCallback(
    (id: string) => {
      const next = ocrRegionsRef.current.map((region) =>
        region.id === id ? { ...region, excluded: !region.excluded } : region
      );
      commitContent({ ocr: next }, "Исключение OCR-региона");
    },
    [commitContent]
  );

  const clearOcr = useCallback(() => {
    if (!ocrRegionsRef.current.length) return;
    commitContent({ ocr: [], translations: [] }, "Удаление OCR-данных");
    setSelectedRegionId(null);
    notify("OCR-данные удалены");
  }, [commitContent, notify]);

  const restoreRecovery = useCallback(async () => {
    setBusy("Восстанавливаю автосохранение…");
    try {
      const info = await api.recoverAutosave();
      const docInfo: DocInfo = {
        width: info.width,
        height: info.height,
        rev: info.rev,
        title: info.title,
        pages: info.pages,
        path: info.path || null,
      };
      docRef.current = docInfo;
      setDoc(docInfo);
      setPages(info.pages_info ?? []);
      const loadedMeta = (info.meta ?? {}) as Record<string, unknown>;
      const recoveredLayerList = normalizeLayers(loadedMeta.layers);
      const recoveredItems = migrateItems(info.items ?? [], recoveredLayerList);
      setItems(recoveredItems);
      itemsRef.current = recoveredItems;
      setLayerList(recoveredLayerList);
      setActiveLayerId(pickActiveLayer(recoveredLayerList, loadedMeta.active_layer));
      const recoveredLayers = info.layers ?? ({} as Partial<LayersState>);
      setLayers({
        original: recoveredLayers.original ?? true,
        clean: recoveredLayers.clean ?? true,
        shapes: recoveredLayers.shapes ?? true,
        text: recoveredLayers.text ?? true,
      });
      setMeta(loadedMeta);
      setGroups(Array.isArray(loadedMeta.groups) ? (loadedMeta.groups as ItemGroup[]) : []);
      setOcrRegions(
        Array.isArray(loadedMeta.ocr_regions) ? (loadedMeta.ocr_regions as OcrRegion[]) : []
      );
      setTranslations(
        Array.isArray(loadedMeta.translations)
          ? (loadedMeta.translations as TranslationItem[])
          : []
      );
      setGlossary(
        Array.isArray(loadedMeta.glossary) ? (loadedMeta.glossary as GlossaryEntry[]) : []
      );
      setVersions(
        Array.isArray(loadedMeta.versions) ? (loadedMeta.versions as ProjectVersion[]) : []
      );
      setProjectPath(info.path || null);
      projectPathRef.current = info.path || null;
      setHistory({ entries: [], index: 0 });
      historyRef.current = { entries: [], index: 0 };
      setRev(info.rev);
      savedOnLoadRef.current = false;
      setDocumentEpoch((value) => value + 1);
      setDirty(true);
      setSelectedIds([]);
      setSelectedRegionId(null);
      setSelection(null);
      setCropRect(null);
      setSplitPreview(null);
      setMaskPoints([]);
      setCompareMode(false);
      setRecovery(null);
      notify(`Восстановлено: ${info.title}`);
    } catch (error) {
      notify(`Восстановление не удалось: ${String(error)}`);
    } finally {
      setBusy(null);
    }
  }, [notify]);

  const discardRecovery = useCallback(async () => {
    try {
      await api.discardAutosave();
      setRecovery(null);
      notify("Автосохранение удалено");
    } catch (error) {
      notify(`Не удалось удалить автосохранение: ${String(error)}`);
    }
  }, [notify]);

  const availableOcrLanguages = ocrStatus?.languages ?? [];
  const preferredOcrLanguage =
    availableOcrLanguages.includes("chi_sim") || availableOcrLanguages.includes("chi_tra")
      ? "chi_auto"
      : availableOcrLanguages[0] ?? "eng";

  const toggleTheme = () =>
    setTheme((value) => (value === "light" ? "dark" : "light"));

  const openTextEditor = (item: TextItem) => {
    setSplitView(false);
    beginTextEdit(item);
  };

  const menuEntry = (
    label: string,
    action: () => void,
    extra: Partial<MenuItem> = {}
  ): MenuItem => ({ label, action, ...extra });
  const separator: MenuItem = { separator: true };
  const openSplit = (leftSource: string, rightSource: string) => {
    saveSplitLayout({ ...loadSplitLayout(), leftSource, rightSource });
    setSplitKey((value) => value + 1);
    setSplitView(true);
  };
  const hasDoc = !!doc;
  const textSelected = selectedItem?.kind === "text";

  const toolMenuItems: MenuItem[] = (Object.keys(TOOL_LABELS) as Tool[]).map((id) =>
    menuEntry(TOOL_LABELS[id], () => changeTool(id), {
      shortcut: TOOL_SHORTCUTS[id],
      checked: tool === id,
    })
  );

  // Right-click parameters for a single tool. Each entry opens the exact panel
  // that owns the setting (tool options bar / properties / pages) instead of a
  // duplicate copy, so a value lives in one place only.
  const toolParamItems = (target: Tool): MenuItem[] => {
    const openToolOptions = () => changeTool(target);
    const brushSize = (delta: number) => () =>
      setBrush({ ...brush, size: Math.max(1, Math.min(400, brush.size + delta)) });
    switch (target) {
      case "crop":
        return [
          menuEntry("Обрезать страницы по выделению", applySelectionCrop, {
            disabled: !hasDoc,
          }),
          menuEntry("Обрезать ленту по выделению (удалить остальное)", applyStripCrop, {
            disabled: !hasDoc,
          }),
          menuEntry("Удалить выделенное (вырезать область)", applyDeleteSelection, {
            disabled: !hasDoc,
          }),
          separator,
          menuEntry("Настройки инструмента обрезки", openToolOptions),
        ];
      case "brush":
      case "eraser":
      case "restore":
      case "stamp":
      case "fill":
      case "inpaint":
        return [
          menuEntry(`Размер кисти: ${brush.size} px`, openToolOptions),
          menuEntry("− 5 px", brushSize(-5)),
          menuEntry("+ 5 px", brushSize(5)),
          separator,
          menuEntry("Настройки инструмента", openToolOptions),
        ];
      case "shape-rect":
      case "shape-round":
      case "shape-ellipse":
      case "line":
        return [
          menuEntry("Цвет заливки/обводки…", openToolOptions),
          menuEntry("Открыть свойства фигуры", () => {
            changeTool(target);
            setRightTab("properties");
          }),
        ];
      case "text":
        return [
          menuEntry(`Размер шрифта: ${textStyle.fontSize} pt`, openToolOptions),
          menuEntry("Шрифт и стиль…", openToolOptions),
          menuEntry("Открыть свойства текста", () => setRightTab("properties")),
        ];
      default:
        return [menuEntry("Настройки инструмента", openToolOptions)];
    }
  };

  const runPipelineJob = useCallback(async () => {
    const selected = await openDialog({
      multiple: false,
      filters: [{ name: "Pipeline job", extensions: ["toml"] }],
    });
    if (!selected || Array.isArray(selected)) return;
    setBusy("Pipeline…");
    try {
      const report = await api.runPipeline(selected);
      notify(
        `Pipeline: ${report.stages.length} стадий, ${report.totalMs} мс (${report.jobId})`
      );
    } catch (error) {
      notify(`Pipeline: ${String(error)}`);
    } finally {
      setBusy(null);
    }
  }, [notify]);

  const menus: MenuDefinition[] = [
    {
      id: "file",
      label: "Файл",
      items: [
        menuEntry("Новый проект", () => void newProject(), { shortcut: "Ctrl+N" }),
        menuEntry("Открыть папку с главой…", () => void openFolder(), { shortcut: "Ctrl+O" }),
        menuEntry("Импорт ZIP/CBZ…", () => void openArchive(), {
          shortcut: "Ctrl+Shift+I",
        }),
        menuEntry("Открыть проект…", () => void openProject(), { shortcut: "Ctrl+Shift+O" }),
        separator,
        menuEntry("Сохранить", () => void saveProject(), {
          shortcut: "Ctrl+S",
          disabled: !hasDoc,
        }),
        menuEntry("Сохранить как…", () => void saveProject(true), {
          shortcut: "Ctrl+Shift+S",
          disabled: !hasDoc,
        }),
        separator,
        menuEntry("Экспорт главы…", () => void runExport(), {
          shortcut: "Ctrl+E",
          disabled: !hasDoc,
        }),
        menuEntry("Запустить pipeline…", () => void runPipelineJob()),
        menuEntry("Скачать главу…", () => setParserOpen(true)),
        menuEntry("Анализ главы…", () => setAnalysisOpen(true)),
        separator,
        menuEntry("Настройки ИИ…", () => setSettingsOpen(true)),
        menuEntry("Горячие клавиши", () => setHotkeysOpen(true), { shortcut: "F1" }),
      ],
    },
    {
      id: "edit",
      label: "Правка",
      items: [
        menuEntry("Отменить", () => void undo(), {
          shortcut: "Ctrl+Z",
          disabled: history.index === 0,
        }),
        menuEntry("Повторить", () => void redo(), {
          shortcut: "Ctrl+Shift+Z",
          disabled: history.index >= history.entries.length,
        }),
        separator,
        menuEntry("Вырезать", cutSelected, { shortcut: "Ctrl+X" }),
        menuEntry("Копировать", copySelected, { shortcut: "Ctrl+C" }),
        menuEntry("Вставить", pasteClipboard, { shortcut: "Ctrl+V" }),
        menuEntry("Дублировать", duplicateSelected, { shortcut: "Ctrl+D" }),
        menuEntry("Удалить", deleteSelected, { shortcut: "Delete" }),
        separator,
        menuEntry("Выделить всё", () => actionsRef.current.selectAll(), {
          shortcut: "Ctrl+A",
        }),
        menuEntry("Снять выделение", () => setSelectedIds([])),
        separator,
        menuEntry("Группировать", groupSelected, { shortcut: "Ctrl+G" }),
        menuEntry("Разгруппировать", ungroupSelected, { shortcut: "Ctrl+Shift+G" }),
      ],
    },
    {
      id: "view",
      label: "Вид",
      items: [
        menuEntry("Вписать по ширине", () => canvasRef.current?.fitWidth(), {
          shortcut: "Ctrl+0",
        }),
        menuEntry("Реальный размер", () => canvasRef.current?.actualSize(), {
          shortcut: "Ctrl+1",
        }),
        menuEntry("Приблизить", () => canvasRef.current?.zoomIn(), { shortcut: "Ctrl++" }),
        menuEntry("Отдалить", () => canvasRef.current?.zoomOut(), { shortcut: "Ctrl+-" }),
        separator,
        menuEntry("Сетка", () => setShowGrid((value) => !value), {
          checked: showGrid,
          shortcut: "Ctrl+'",
        }),
        menuEntry("Размер сетки…", () => {
          const raw = window.prompt("Шаг сетки, px (4–512)", String(gridSize));
          if (raw === null) return;
          const parsed = Number(raw.replace(",", "."));
          if (Number.isFinite(parsed)) {
            setGridSize(Math.min(512, Math.max(4, Math.round(parsed))));
          }
        }, { disabled: !showGrid }),
        menuEntry("Границы страниц", () => setShowPageBounds((value) => !value), {
          checked: showPageBounds,
        }),
        menuEntry("OCR-области", () => setShowOcr((value) => !value), {
          checked: showOcr,
        }),
        separator,
        menuEntry("Горизонтальная направляющая", () =>
          setGuides((previous) => ({
            ...previous,
            horizontal: [...previous.horizontal, cursorStore.get().y],
          }))
        ),
        menuEntry("Вертикальная направляющая", () =>
          setGuides((previous) => ({
            ...previous,
            vertical: [...previous.vertical, cursorStore.get().x],
          }))
        ),
        menuEntry("Очистить направляющие", () => setGuides({ horizontal: [], vertical: [] })),
        menuEntry("Split View", () => setSplitView((value) => !value), {
          checked: splitView,
          shortcut: "Ctrl+Shift+D",
          disabled: !hasDoc,
        }),
        separator,
        menuEntry(theme === "light" ? "Тёмная тема" : "Светлая тема", toggleTheme, {
          shortcut: "Ctrl+Shift+L",
        }),
        menuEntry(rightCollapsed ? "Показать панель" : "Скрыть панель", () =>
          setRightCollapsed((value) => !value)
        ),
        separator,
        menuEntry("Масштаб интерфейса 90%", () => setUiScale(0.9), { checked: uiScale === 0.9 }),
        menuEntry("Масштаб интерфейса 100%", () => setUiScale(1), { checked: uiScale === 1 }),
        menuEntry("Масштаб интерфейса 110%", () => setUiScale(1.1), { checked: uiScale === 1.1 }),
        menuEntry("Масштаб интерфейса 125%", () => setUiScale(1.25), { checked: uiScale === 1.25 }),
      ],
    },
    {
      id: "windows",
      label: "Окна",
      items: [
        menuEntry(
          "Split View: оригинал и перевод",
          () => openSplit("original", "current"),
          { disabled: !hasDoc, checked: splitView }
        ),
        menuEntry(
          "Split View: два варианта перевода",
          () => openSplit("current", versions[0]?.id ?? "original"),
          { disabled: !hasDoc }
        ),
        separator,
        menuEntry("Сравнение в новом окне", () => void openViewWindow("compare"), {
          shortcut: "Ctrl+Shift+N",
          disabled: !hasDoc,
        }),
        menuEntry("Текущая страница в новом окне", () => void openViewWindow("page"), {
          shortcut: "Ctrl+Shift+P",
          disabled: !hasDoc,
        }),
        menuEntry("Оригинал в новом окне", () => void openViewWindow("original"), {
          shortcut: "Ctrl+Shift+M",
          disabled: !hasDoc,
        }),
        menuEntry("Перевод в новом окне", () => void openViewWindow("translation"), {
          shortcut: "Ctrl+Shift+T",
          disabled: !hasDoc,
        }),
        separator,
        ...viewWindows.map((window) =>
          menuEntry(window.title, () => void focusWindow(window.id), {
            checked: activeWindowId === window.id,
          })
        ),
        ...(viewWindows.length
          ? [
              separator,
              menuEntry("Закрыть все дополнительные окна", () => void closeAllViewWindows()),
            ]
          : []),
        separator,
        menuEntry("Панель окон и рабочих пространств…", () => void openWindowsPanel()),
        menuEntry("Сохранить рабочее пространство…", () => void saveCurrentWorkspace(), {
          disabled: !hasDoc,
        }),
        ...workspaces
          .slice(0, 6)
          .map((workspace) =>
            menuEntry(`Восстановить: ${workspace.name}`, () =>
              void restoreWorkspaceById(workspace.id)
            )
          ),
        separator,
        menuEntry("Синхронизация масштаба", () => toggleSplitSync("zoom"), {
          checked: loadSplitSync().zoom,
          disabled: !splitView,
        }),
        menuEntry("Синхронизация панорамирования", () => toggleSplitSync("pan"), {
          checked: loadSplitSync().pan,
          disabled: !splitView,
        }),
        menuEntry("Синхронизация страниц", () => toggleSplitSync("page"), {
          checked: loadSplitSync().page,
          disabled: !splitView,
        }),
      ],
    },
    {
      id: "image",
      label: "Изображение",
      items: [
        menuEntry("Инструмент обрезки", () => changeTool("crop"), {
          shortcut: "C",
          disabled: !hasDoc,
        }),
        menuEntry("Обрезать страницы по выделению", applySelectionCrop, { disabled: !hasDoc }),
        menuEntry("Обрезать ленту по выделению", applyStripCrop, { disabled: !hasDoc }),
        menuEntry("Удалить выделенное (вырезать область)", applyDeleteSelection, { disabled: !hasDoc }),
        separator,
        menuEntry("Удалить пустые поля страницы", () => transformActivePage("trim"), {
          disabled: !hasDoc,
        }),
        menuEntry("Повернуть на 90°", () => transformActivePage("rotate90"), { disabled: !hasDoc }),
        menuEntry("Повернуть на 180°", () => transformActivePage("rotate180"), { disabled: !hasDoc }),
        menuEntry("Повернуть на 270°", () => transformActivePage("rotate270"), { disabled: !hasDoc }),
        menuEntry("Отразить по горизонтали", () => transformActivePage("flip-h"), { disabled: !hasDoc }),
        menuEntry("Отразить по вертикали", () => transformActivePage("flip-v"), { disabled: !hasDoc }),
        separator,
        menuEntry("Размер изображения…", () => setRightTab("pages"), { disabled: !hasDoc }),
        menuEntry("Залить выделение", () => void fillSelection(), { disabled: !selection }),
        menuEntry("Inpainting выделения", () => void applyInpaint(), { disabled: !hasDoc }),
        menuEntry("Сбросить клин к оригиналу", () => void resetClean(), { disabled: !hasDoc }),
      ],
    },
    {
      id: "page",
      label: "Страница",
      items: [
        menuEntry(
          "Разрезать страницу",
          () => {
            changeTool("split");
            setRightTab("pages");
          },
          { shortcut: "K", disabled: !hasDoc }
        ),
        menuEntry("Объединить страницы…", () => setRightTab("pages"), { disabled: !hasDoc }),
        separator,
        menuEntry("Удалить страницу", () => deletePageAt(activePage), {
          disabled: !hasDoc || pages.length < 2,
        }),
        menuEntry("Переместить выше", () => movePageTo(activePage, activePage - 1), {
          disabled: activePage <= 0,
        }),
        menuEntry("Переместить ниже", () => movePageTo(activePage, activePage + 1), {
          disabled: activePage >= pages.length - 1,
        }),
        separator,
        menuEntry(
          "Предыдущая страница",
          () => {
            const index = Math.max(0, activePage - 1);
            setActivePage(index);
            if (pages[index]) canvasRef.current?.goToPage(pages[index].y);
          },
          { disabled: activePage <= 0 }
        ),
        menuEntry(
          "Следующая страница",
          () => {
            const index = Math.min(pages.length - 1, activePage + 1);
            setActivePage(index);
            if (pages[index]) canvasRef.current?.goToPage(pages[index].y);
          },
          { disabled: activePage >= pages.length - 1 }
        ),
      ],
    },
    {
      id: "layers",
      label: "Слои",
      items: [
        menuEntry("Новый слой", addLayer),
        menuEntry("Дублировать слой", () => duplicateLayer(activeLayerId)),
        menuEntry("Удалить слой", () => deleteLayer(activeLayerId), {
          disabled: layerList.length < 2,
        }),
        separator,
        menuEntry("Показать/скрыть слой", () => {
          const layer = layerLookup.get(activeLayerId);
          if (layer) patchLayer(layer.id, { visible: !layer.visible });
        }),
        menuEntry("Заблокировать/разблокировать слой", () => {
          const layer = layerLookup.get(activeLayerId);
          if (layer) patchLayer(layer.id, { locked: !layer.locked });
        }),
        separator,
        menuEntry("Слой выше", () => {
          updateLayers(moveLayer(layerList, activeLayerId, "up"), "Порядок слоёв");
        }),
        menuEntry("Слой ниже", () => {
          updateLayers(moveLayer(layerList, activeLayerId, "down"), "Порядок слоёв");
        }),
      ],
    },
    {
      id: "text",
      label: "Текст",
      items: [
        menuEntry("Новый текст", () => changeTool("text"), { shortcut: "T" }),
        menuEntry(
          "Редактировать выбранный",
          () => {
            if (selectedItem?.kind === "text") openTextEditor(selectedItem as TextItem);
          },
          { disabled: !textSelected }
        ),
        separator,
        menuEntry("Жирный", () => toggleSelectedTextFormat("bold"), {
          shortcut: "Ctrl+B",
          disabled: !textSelected,
          checked: textSelected ? (selectedItem as TextItem).bold : false,
        }),
        menuEntry("Курсив", () => toggleSelectedTextFormat("italic"), {
          shortcut: "Ctrl+I",
          disabled: !textSelected,
          checked: textSelected ? (selectedItem as TextItem).italic : false,
        }),
        menuEntry("Подчёркивание", () => toggleSelectedTextFormat("underline"), {
          shortcut: "Ctrl+U",
          disabled: !textSelected,
          checked: textSelected ? (selectedItem as TextItem).underline === true : false,
        }),
        separator,
        menuEntry(
          "По левому краю",
          () => {
            if (selectedItem?.kind === "text")
              patchItem(selectedItem.id, { align: "left" }, "Выравнивание");
          },
          { disabled: !textSelected }
        ),
        menuEntry(
          "По центру",
          () => {
            if (selectedItem?.kind === "text")
              patchItem(selectedItem.id, { align: "center" }, "Выравнивание");
          },
          { disabled: !textSelected }
        ),
        menuEntry(
          "По правому краю",
          () => {
            if (selectedItem?.kind === "text")
              patchItem(selectedItem.id, { align: "right" }, "Выравнивание");
          },
          { disabled: !textSelected }
        ),
        separator,
        menuEntry(
          "Увеличить шрифт",
          () => {
            if (selectedItem?.kind === "text") {
              patchItem(
                selectedItem.id,
                { fontSize: Math.min(240, (selectedItem as TextItem).fontSize + 2) },
                "Размер шрифта"
              );
            }
          },
          { disabled: !textSelected }
        ),
        menuEntry(
          "Уменьшить шрифт",
          () => {
            if (selectedItem?.kind === "text") {
              patchItem(
                selectedItem.id,
                { fontSize: Math.max(6, (selectedItem as TextItem).fontSize - 2) },
                "Размер шрифта"
              );
            }
          },
          { disabled: !textSelected }
        ),
      ],
    },
    {
      id: "ocr",
      label: "OCR",
      items: [
        menuEntry("Открыть панель OCR", () => setRightTab("ocr")),
        menuEntry(
          "Распознать страницу",
          () => {
            setRightTab("ocr");
            void runOcrPage(preferredOcrLanguage);
          },
          { disabled: !hasDoc || ocrBusy }
        ),
        menuEntry(
          "Распознать главу",
          () => {
            setRightTab("ocr");
            void runOcrChapter(preferredOcrLanguage, false);
          },
          { disabled: !hasDoc || ocrBusy }
        ),
        menuEntry("Отменить распознавание", cancelOcr, { disabled: !ocrBusy }),
        menuEntry("Копировать результаты OCR", () => {
          if (!ocrRegions.length) {
            notify("Нет результатов OCR");
            return;
          }
          const payload = JSON.stringify(
            ocrRegions.map(({ pageIndex, x, y, w, h, text, confidence, language }) => ({
              pageIndex,
              x,
              y,
              w,
              h,
              text,
              confidence,
              language,
            })),
            null,
            2
          );
          navigator.clipboard
            ?.writeText(payload)
            .then(() => notify(`Скопировано регионов: ${ocrRegions.length}`))
            .catch(() => notify("Не удалось скопировать OCR в буфер"));
        }, { disabled: !ocrRegions.length }),
        separator,
        menuEntry("Перевод регионов", () => setRightTab("translate"), {
          disabled: !ocrRegions.length,
        }),
      ],
    },
    {
      id: "chapter",
      label: "Глава",
      items: [
        menuEntry("Поиск и замена по главе…", () => setRightTab("chapter"), {
          disabled: !hasDoc,
        }),
        separator,
        menuEntry("Применить стиль к странице", () =>
          applyTextStyleToScope(textStyleRef.current, "page"), { disabled: !hasDoc }),
        menuEntry("Применить стиль ко всей главе", () =>
          applyTextStyleToScope(textStyleRef.current, "chapter"), { disabled: !hasDoc }),
        menuEntry("Применить глоссарий ко всем переводам", () => applyGlossaryToAll(), {
          disabled: !hasDoc || glossary.length === 0,
        }),
        separator,
        menuEntry(compareMode ? "Скрыть сравнение до/после" : "Сравнить до/после", () =>
          setCompareMode((value) => !value), {
          checked: compareMode,
          shortcut: "\\",
          disabled: !hasDoc || splitView,
        }),
      ],
    },
    {
      id: "tools",
      label: "Инструменты",
      items: toolMenuItems,
    },
    {
      id: "settings",
      label: "Настройки",
      items: [
        menuEntry("Настройки ИИ…", () => setSettingsOpen(true)),
        menuEntry("Горячие клавиши…", () => setHotkeysOpen(true)),
        separator,
        menuEntry("Тёмная тема", () => setTheme("dark"), { checked: theme === "dark" }),
        menuEntry("Светлая тема", () => setTheme("light"), { checked: theme === "light" }),
        menuEntry("Системная тема", () => setTheme("system"), { checked: theme === "system" }),
        separator,
        menuEntry("Масштаб интерфейса 100%", () => setUiScale(1), { checked: uiScale === 1 }),
        menuEntry("Масштаб интерфейса 125%", () => setUiScale(1.25), { checked: uiScale === 1.25 }),
      ],
    },
  ];

  const tabDefs = [
    ["layers", "Слои", Layers],
    ["properties", "Свойства", SlidersHorizontal],
    ["history", "История", History],
    ["pages", "Страницы", FileImage],
    ["tools", "Инструмент", Wrench],
    ["objects", "Объекты", MousePointer2],
    ["ocr", "OCR", Scan],
    ["translate", "Перевод", Sparkles],
    ["ai", "ИИ", Sparkles],
    ["chapter", "Глава", BookOpenCheck],
    ["mt", "Переводчик", Languages],
    ["export", "Экспорт", Download],
  ] as const;

  return (
    <div className="flex h-full flex-col bg-ink text-body" style={{ zoom: uiScale }}>
      <MenuBar
        menus={menus}
        title={doc ? doc.title : "Откройте главу или проект"}
        subtitle={doc ? `${doc.width}×${doc.height} px · ${pages.length} стр.` : undefined}
        dirty={dirty}
      />

      <DocumentTabs
        tabs={docTabs.map((tab) => (tab.id === docId ? { ...tab, dirty } : tab))}
        activeId={docId}
        onSelect={(id) => void switchToDoc(id)}
        onClose={requestCloseDoc}
      />

      <div className="flex min-h-0 flex-1">
        <ToolRail
          tool={tool}
          setTool={changeTool}
          color={brush.color}
          setColor={(color) => setBrush({ ...brush, color })}
          onToolContextMenu={(id, event) => {
            changeTool(id);
            setToolMenu({ x: event.clientX, y: event.clientY, tool: id });
          }}
        />

        <main className="relative flex min-w-0 flex-1 flex-col">
          {selectedItem?.kind === "text" && (
            <TextFormatBar
              item={selectedItem as TextItem}
              fonts={fonts}
              editing={editingTextId === selectedItem.id}
              onPatch={(patch, label) =>
                patchItem(selectedItem.id, patch as Record<string, unknown>, label)
              }
              onToggleFormat={(kind) => {
                if (editingTextId === selectedItem.id) toggleTextFormat(kind);
                else toggleSelectedTextFormat(kind);
              }}
              onDone={() => finishTextEdit(false)}
            />
          )}

          <ToolOptionsBar
            tool={tool}
            brush={brush}
            setBrush={setBrush}
            shapeStyle={shapeStyle}
            setShapeStyle={setShapeStyle}
            textStyle={textStyle}
            setTextStyle={setTextStyle}
            onApplyInpaint={() => void applyInpaint()}
            canApplyInpaint={maskPoints.length > 0}
            onClearMask={() => setMaskPoints([])}
          />

          <div className="relative min-h-0 flex-1">
            {doc && !splitView && (
              <PageScrollbar
                offset={scrollMetrics.offset}
                total={scrollMetrics.total}
                viewport={scrollMetrics.viewport}
                onScroll={(offset) => canvasRef.current?.scrollTo(offset)}
              />
            )}
            {doc && splitView ? (
              <SplitView
                key={splitKey}
                doc={doc}
                rev={rev}
                pages={pages}
                items={renderItems}
                layerOpacity={layerOpacity}
                regions={ocrRegions}
                versions={versions}
                selectedIds={selectedIds}
                onSelectIds={(ids) => setSelectedIds(expandSelectionWithGroups(items, ids))}
                onMoveItems={(ids, dx, dy) => {
                  const moving = expandSelectionWithGroups(items, ids);
                  updateItems(
                    items.map((entry) =>
                      moving.includes(entry.id)
                        ? { ...entry, x: entry.x + dx, y: entry.y + dy }
                        : entry
                    ),
                    "Перемещение объекта"
                  );
                }}
                onTransformItem={(id, patch) =>
                  updateItems(
                    items.map((entry) =>
                      entry.id === id ? { ...entry, ...patch } : entry
                    ),
                    "Изменение объекта"
                  )
                }
                onEditText={openTextEditor}
                onCreateTextFromRegion={createTextFromRegion}
                pageY={pageY}
                onClose={() => setSplitView(false)}
              />
            ) : doc ? (
              <CanvasStage
                ref={canvasRef}
                doc={doc}
                rev={rev}
                docKey={`${docId}:${documentEpoch}`}
                items={items}
                renderItems={renderItems}
                selectableItems={selectableItems}
                layerOpacity={layerOpacity}
                ocrRegions={ocrRegions}
                selectedRegionId={selectedRegionId}
                showOcr={showOcr}
                onSelectRegion={selectRegion}
                onRegionMoved={moveRegion}
                tool={tool}
                brush={brush}
                textStyle={textStyle}
                shapeStyle={shapeStyle}
                selection={selection}
                setSelection={setSelection}
                maskPoints={maskPoints}
                setMaskPoints={setMaskPoints}
                layers={layers}
                pages={pages}
                guides={guides}
                showGrid={showGrid}
                gridSize={gridSize}
                showPageBounds={showPageBounds}
                compare={compareMode}
                onToggleCompare={() => setCompareMode((value) => !value)}
                cropRect={cropRect}
                setCropRect={setCropRect}
                cropAspect={cropAspect}
                onOcrSelect={handleOcrSelect}
                ocrLines={tool === "ocr" ? ocrToolResult?.lines : undefined}
                splitPreview={splitPreview}
                editingTextId={editingTextId}
                onItemsChange={updateItems}
                onRasterChange={(label) => void afterRaster(label)}
                onTextEdit={openTextEditor}
                onCreateText={createTextAt}
                onShapeCreated={(item) => {
                  // Select the new shape so its transformer and properties are
                  // visible, but KEEP the active shape tool so the user can
                  // draw several shapes in a row (drawing a square must not
                  // silently drop back to "select").
                  setSelectedIds([item.id]);
                  setRightTab("properties");
                }}
                onTextDraft={updateTextDraft}
                onTextCommit={() => finishTextEdit(false)}
                onTextCancel={() => finishTextEdit(true)}
                onToggleTextFormat={toggleTextFormat}
                onToolChange={changeTool}
                onColorPicked={(color) => {
                  setBrush((previous) => ({ ...previous, color }));
                  notify(`Цвет: ${color.toUpperCase()}`);
                }}
                onZoomChange={setZoom}
                onCursorChange={(x, y) => cursorStore.set({ x, y })}
                onScrollChange={setScrollMetrics}
                onSelectionChange={(rect) => {
                  setSelection(rect);
                  // Keep the crop rectangle in sync with a fresh marquee so the
                  // Crop tool and the page-ops panel show the same region the
                  // user just drew with the Rect tool.
                  if (rect && tool === "rect") setCropRect(rect);
                }}
                onMessage={notify}
                onModeChange={setMode}
                onSplitPoint={(position, orientation) => {
                  setSplitPreview({ orientation, position });
                }}
                onSplitLine={({ x1, y1, x2, y2 }) => {
                  // The backend cuts one page, so the strip-space line is moved
                  // into the page that contains it. A line spanning several
                  // pages is rejected by the backend with a clear message.
                  const page = pagesRef.current[activePageRef.current];
                  if (!page) return;
                  splitActivePageLine(x1, y1 - page.y, x2, y2 - page.y, 0);
                }}
                onEmptyClick={(y) => {
                  const index = pages.findIndex(
                    (page) => y >= page.y && y < page.y + page.height
                  );
                  if (index >= 0) setActivePage(index);
                }}
                onContextMenu={(payload) => {
                  if (payload.itemId) setSelectedIds([payload.itemId]);
                  setContextMenu(payload);
                }}
                selectedIds={selectedIds}
                setSelectedIds={setSelectedIds}
              />
            ) : (
              <div className="flex h-full items-center justify-center p-8">
                <div className="w-full max-w-xl rounded-2xl border border-line bg-panel/80 p-8 text-center shadow-2xl">
                  <div className="mx-auto mb-4 flex h-16 w-16 items-center justify-center rounded-2xl bg-gradient-to-br from-[#5f86f7] via-[#7c5cff] to-[#ff6b9d] text-xl font-bold text-white">
                    ЗП
                  </div>
                  <h1 className="text-2xl font-semibold text-body">Зато Перевели Studio</h1>
                  <p className="mt-2 text-sm text-muted">
                    Склейка главы, очистка, слои, текст, локальный ИИ-перевод и умный экспорт.
                  </p>
                  <div className="mt-6 flex flex-col gap-2">
                    <button className="btn btn-primary h-11" onClick={openFolder}>
                      <FolderOpen size={18} /> Открыть папку с главой
                    </button>
                    <button className="btn h-11" onClick={openArchive}>
                      <FileArchive size={18} /> Импортировать ZIP/CBZ
                    </button>
                    <button className="btn h-11" onClick={openProject}>
                      <Download size={18} /> Открыть проект .zpproj
                    </button>
                    <button className="btn h-11" onClick={() => void newProject()}>
                      <Sparkles size={18} /> Новый пустой документ
                    </button>
                    <button className="btn h-11" onClick={() => setSettingsOpen(true)}>
                      <Sparkles size={18} /> Настроить ИИ-провайдеров
                    </button>
                  </div>
                  <p className="mt-5 text-[11px] text-muted">
                    JPG, PNG, WEBP, GIF, BMP, TIFF, AVIF из папки или архива ZIP/CBZ.
                    Формат определяется по содержимому. Натуральная сортировка: 1, 2, … 109.
                    Повреждённые страницы пропускаются с отчётом.
                  </p>
                </div>
              </div>
            )}

            {busy && (
              <div className="pointer-events-none absolute inset-0 z-20 flex items-center justify-center bg-black/40 backdrop-blur-[1px]">
                <div className="flex items-center gap-3 rounded-xl border border-line bg-panel px-4 py-3 text-sm text-body shadow-2xl">
                  <Loader2 size={18} className="animate-spin text-accent" />
                  {busy}
                </div>
              </div>
            )}
          </div>

          <StatusBar
            doc={doc}
            pages={pages}
            activePage={activePage}
            zoom={zoom}
            tool={tool}
            mode={mode}
            busy={busy}
            dirty={dirty}
            selection={selection}
            windowCount={viewWindows.length}
            onOpenWindows={() => void openWindowsPanel()}
            onZoom={(value) => canvasRef.current?.setZoom(value)}
            onFit={() => canvasRef.current?.fitWidth()}
          />
        </main>

        {rightCollapsed ? (
          <button
            className="flex w-9 shrink-0 items-center justify-center border-l border-line bg-surface text-muted hover:text-body"
            onClick={() => setRightCollapsed(false)}
            title="Показать панель"
          >
            <PanelRightOpen size={16} />
          </button>
        ) : (
          <>
            <PanelResizer
              onResize={(deltaX) => {
                setRightWidth((width) => Math.min(620, Math.max(260, width - deltaX)));
              }}
            />
            <aside
              className="flex shrink-0 flex-col border-l border-line bg-surface"
              style={{ width: rightWidth }}
            >
              <div className="grid grid-cols-6 gap-0.5 border-b border-line p-1">
                {tabDefs.map(([key, label, Icon]) => (
                  <button
                    key={key}
                    className={`flex flex-col items-center gap-0.5 rounded px-0.5 py-1 text-[9px] transition ${
                      rightTab === key
                        ? "bg-accent/15 text-body"
                        : "text-muted hover:bg-panel2 hover:text-body"
                    }`}
                    onClick={() => setRightTab(key)}
                    title={label}
                  >
                    <Icon size={14} />
                    <span className="truncate">{label}</span>
                  </button>
                ))}
              </div>
              <div className="flex items-center justify-end border-b border-line px-1 py-0.5">
                <button
                  className="icon-btn h-5 w-6"
                  onClick={() => setRightCollapsed(true)}
                  title="Свернуть панель"
                >
                  <PanelRightClose size={12} />
                </button>
              </div>

              <div className="min-h-0 flex-1 overflow-hidden">
                {rightTab === "layers" && (
                  <LayersPanel
                    layers={layerList}
                    activeLayerId={activeLayerId}
                    items={items}
                    selectedIds={selectedIds}
                    onSelectLayer={setActiveLayerId}
                    onToggleVisible={(id) => {
                      const layer = layerLookup.get(id);
                      if (!layer) return;
                      if (layer.visible) {
                        setSelectedIds((previous) =>
                          previous.filter((itemId) => {
                            const item = itemsRef.current.find((entry) => entry.id === itemId);
                            return item?.layerId !== id;
                          })
                        );
                      }
                      patchLayer(id, { visible: !layer.visible });
                    }}
                    onToggleLock={(id) => {
                      const layer = layerLookup.get(id);
                      if (!layer) return;
                      if (!layer.locked) {
                        setSelectedIds((previous) =>
                          previous.filter((itemId) => {
                            const item = itemsRef.current.find((entry) => entry.id === itemId);
                            return item?.layerId !== id;
                          })
                        );
                      }
                      patchLayer(id, { locked: !layer.locked });
                    }}
                    onOpacity={(id, value) => patchLayer(id, { opacity: value })}
                    onRename={renameLayer}
                    onAdd={addLayer}
                    onDuplicate={duplicateLayer}
                    onDelete={deleteLayer}
                    onMove={(id, direction) => {
                      updateLayers(moveLayer(layerList, id, direction), "Порядок слоёв");
                    }}
                    onMoveSelection={moveSelectionToLayer}
                    onSelectLayerItems={selectLayerItems}
                  />
                )}

                {rightTab === "properties" && (
                  <PropertiesPanel
                    selectedItem={selectedItem}
                    selectedCount={selectedIds.length}
                    fonts={fonts}
                    textStyle={textStyle}
                    setTextStyle={setTextStyle}
                    shapeStyle={shapeStyle}
                    setShapeStyle={setShapeStyle}
                    onPatch={(id, patch, label) => patchItem(id, patch, label)}
                    docSize={doc ? { width: doc.width, height: doc.height } : null}
                    pageCount={pages.length}
                    activePage={activePage}
                    zoom={zoom}
                    selection={selection}
                  />
                )}

                {rightTab === "history" && (
                  <HistoryPanel
                    entries={history.entries}
                    index={history.index}
                    onUndo={() => void undo()}
                    onRedo={() => void redo()}
                    onJump={(index) => void jumpHistory(index)}
                    versions={versions}
                    onSaveVersion={doc ? saveVersion : undefined}
                    onDeleteVersion={deleteVersion}
                  />
                )}

                {rightTab === "pages" && (
                  <div className="flex h-full flex-col">
                    <div className="max-h-[54%] overflow-y-auto border-b border-line">
                      <PageOpsPanel
                        docSize={doc ? { width: doc.width, height: doc.height } : null}
                        page={selectedPage}
                        activeIndex={activePage}
                        cropRect={activeCropRect()}
                        setCropRect={setCropRect}
                        cropAspect={cropAspect}
                        setCropAspect={setCropAspect}
                        onApplySelectionCrop={applySelectionCrop}
                        onApplyStripCrop={applyStripCrop}
                        onDeleteSelection={applyDeleteSelection}
                        onClearSelection={() => {
                          setCropRect(null);
                          setSelection(null);
                        }}
                        onSplit={splitActivePage}
                        onSplitLine={splitActivePageLine}
                        onPreviewSplit={setSplitPreview}
                        onMerge={mergePagesAt}
                        selectedPageIndices={selectedPageIndicesForOps}
                        onResizeDocument={resizeDocumentTo}
                        onTransform={transformActivePage}
                        busy={!!busy}
                      />
                    </div>
                    <div className="min-h-0 flex-1">
                      <PagesPanel
                        pages={pages}
                        activeIndex={activePage}
                        busy={!!busy}
                        onSelect={(index) => {
                          setActivePage(index);
                          if (pages[index]) canvasRef.current?.goToPage(pages[index].y);
                        }}
                        onRotate={(_, direction) =>
                          transformActivePage(direction === "cw" ? "rotate90" : "rotate270")
                        }
                        onFlip={(_, direction) =>
                          transformActivePage(direction === "h" ? "flip-h" : "flip-v")
                        }
                        onTrim={() => transformActivePage("trim")}
                        onDelete={deletePageAt}
                        onMove={movePageTo}
                        onSplit={() => {
                          changeTool("split");
                          setRightTab("pages");
                        }}
                        onMerge={(indices) => mergePagesAt(indices, 0, "vertical")}
                        selectedIndices={selectedPageIndicesForOps}
                        onSelectedChange={setSelectedPageIndices}
                        version={rev}
                        recursive={recursiveImport}
                        onRecursiveChange={setRecursiveImport}
                        errors={importErrors}
                        warnings={importWarnings}
                      />
                    </div>
                  </div>
                )}

                {rightTab === "tools" && (
                  <div className="h-full overflow-y-auto">
                    <ToolsPanel
                      setTool={changeTool}
                      brush={brush}
                      setBrush={setBrush}
                      color={brush.color}
                      setColor={(color) => setBrush({ ...brush, color })}
                      selection={selection}
                      maskPoints={maskPoints}
                      onApplyInpaint={applyInpaint}
                      onClearMask={() => setMaskPoints([])}
                      onCropTop={cropTop}
                      onCropBottom={cropBottom}
                      onRemoveBand={removeBand}
                      onFillSelection={fillSelection}
                      shapeStyle={shapeStyle}
                      setShapeStyle={setShapeStyle}
                      textStyle={textStyle}
                      setTextStyle={setTextStyle}
                      fonts={fonts}
                      selectedItem={selectedItem}
                      onApplyTextStyle={applyTextStyle}
                      onApplyShapeStyle={applyShapeStyle}
                      onApplyPreset={applyPreset}
                      onCreateText={() => changeTool("text")}
                      onResetClean={resetClean}
                      busy={!!busy}
                    />
                  </div>
                )}

                {rightTab === "objects" && (
                  <ObjectPanel
                    items={items}
                    selectedIds={selectedIds}
                    groups={groups}
                    onSelect={(ids) => setSelectedIds(expandSelectionWithGroups(items, ids))}
                    onRename={renameItem}
                    onToggleVisible={toggleVisible}
                    onToggleLock={toggleLock}
                    onOpacity={setItemOpacity}
                    onReorder={reorderOne}
                    onDuplicate={duplicateSelected}
                    onDelete={deleteSelected}
                    onGroup={groupSelected}
                    onUngroup={ungroupSelected}
                    onAlign={alignSelected}
                    onDistribute={distributeSelected}
                    onCenter={centerOnItem}
                  />
                )}

                {rightTab === "ocr" && (
                  tool === "ocr" || ocrToolResult ? (
                    <OcrToolPanel
                      status={ocrStatus}
                      hasSelection={!!cropRect && cropRect.w >= 4 && cropRect.h >= 4}
                      result={ocrToolResult}
                      busy={ocrToolBusy}
                      error={ocrToolError}
                      language={ocrToolLang}
                      text={ocrToolText}
                      onLanguageChange={(language) => {
                        setOcrToolLang(language);
                        if (cropRect) void runOcrRegion(cropRect, language);
                      }}
                      onRun={() => {
                        if (cropRect) void runOcrRegion(cropRect, ocrToolLang);
                      }}
                      onClear={() => {
                        setOcrToolResult(null);
                        setOcrToolError(null);
                        setOcrToolText("");
                      }}
                      onTextChange={setOcrToolText}
                      onCopy={(text) => void navigator.clipboard.writeText(text)}
                      onInsertText={(text) => {
                        const rect = cropRect;
                        const x = rect ? rect.x + 8 : 20;
                        const y = rect ? rect.y + 8 : 20;
                        createTextAt(x, y, text);
                      }}
                      onAddRegion={addOcrToolRegion}
                      onTranslate={(text) => {
                        setTranslatorSeed({ text, nonce: Date.now() });
                        setRightTab("mt");
                        notify("Текст передан в панель переводчика");
                      }}
                      notify={notify}
                    />
                  ) : (
                  <OcrPanel
                    regions={ocrRegions}
                    pageIndex={activePage}
                    status={ocrStatus}
                    busy={ocrBusy}
                    progress={ocrProgress}
                    onRunPage={(language) => void runOcrPage(language)}
                    onRunChapter={(language, skipExisting) =>
                      void runOcrChapter(language, skipExisting)
                    }
                    onCancel={cancelOcr}
                    onUpdateRegion={updateRegion}
                    onToggleExcluded={toggleRegionExcluded}
                    cleanProgress={cleanProgress}
                    onSelectRegion={selectRegion}
                    selectedRegionId={selectedRegionId}
                    onTranslate={(ids) => void translateRegions(ids)}
                    onCreateText={(region) => createTextFromRegion(region)}
                    onClean={(ids) => void cleanRegionIds(ids)}
                    onClear={clearOcr}
                    onRecognizeRegions={(ids) => void recognizeOcrRegions(ids)}
                    onDeleteRegion={deleteRegion}
                    recognizeBusy={ocrRegionBusy}
                    recognizeProgress={ocrRegionProgress}
                    onCancelRecognize={cancelOcrRegions}
                  />
                  )
                )}

                {rightTab === "translate" && (
                  <TranslationPanel
                    translations={translations}
                    regions={ocrRegions}
                    glossary={glossary}
                    pageIndex={activePage}
                    busy={translateBusy}
                    progress={translateProgress}
                    onTranslate={(ids) => void translateRegions(ids)}
                    onCancel={cancelTranslation}
                    onUpdateTarget={updateTranslationTarget}
                    onGlossaryChange={(next) => {
                      setGlossary(next);
                      setDirty(true);
                    }}
                    onInsertText={insertTranslation}
                    onOpenOcr={() => setRightTab("ocr")}
                  />
                )}

                {rightTab === "ai" && (
                  <ChatPanel
                    messages={messages}
                    busy={chatBusy}
                    provider={provider}
                    agentMode={agentMode}
                    setAgentMode={setAgentMode}
                    onSend={(text) => void sendChat(text)}
                    onOpenSettings={() => setSettingsOpen(true)}
                    onClear={() => {
                      setMessages([]);
                      messagesRef.current = [];
                    }}
                    status={chatStatus}
                  />
                )}

                {rightTab === "chapter" && (
                  <ChapterPanel
                    items={items}
                    pages={pages}
                    activePage={activePage}
                    selectedIds={selectedIds}
                    translations={translations}
                    regions={ocrRegions}
                    glossary={glossary}
                    textStyle={
                      selectedItem?.kind === "text"
                        ? textStyleFromItem(selectedItem as TextItem)
                        : textStyle
                    }
                    presets={textPresets}
                    busy={!!busy}
                    onFocusItem={focusTextItem}
                    onFocusTranslation={focusTranslation}
                    onFocusRegion={(id) => {
                      const region = ocrRegions.find((entry) => entry.id === id);
                      if (!region) return;
                      selectRegion(region);
                      setRightTab("ocr");
                    }}
                    onReplace={replaceChapterText}
                    onApplyStyle={applyTextStyleToScope}
                    onApplyPreset={applyPresetToScope}
                    onSavePreset={saveTextPreset}
                    onDeletePreset={deleteTextPreset}
                    onApplyGlossary={applyGlossaryToAll}
                    onInsertAllTranslations={insertAllTranslations}
                    onGoToPage={(index) => {
                      setActivePage(index);
                      if (pages[index]) canvasRef.current?.goToPage(pages[index].y);
                    }}
                  />
                )}

                {rightTab === "mt" && (
                  <TranslatorPanel
                    onMessage={notify}
                    onInsert={(text) => pasteTextBlock(text)}
                    seedText={translatorSeed?.text}
                    seedNonce={translatorSeed?.nonce}
                  />
                )}

                {rightTab === "export" && (
                  <div className="h-full overflow-y-auto">
                    <ExportPanel
                      settings={exportSettings}
                      setSettings={setExportSettings}
                      onChooseDirectory={chooseExportDirectory}
                      onExport={() => void runExport()}
                      onCancel={() => void api.exportCancel()}
                      busy={!!busy}
                      pageCount={pages.length}
                      activePage={activePage}
                    />
                  </div>
                )}
              </div>
            </aside>
          </>
        )}
      </div>

      {toolMenu && (
        <ContextMenu
          x={toolMenu.x}
          y={toolMenu.y}
          onClose={() => setToolMenu(null)}
          items={[
            menuEntry(TOOL_LABELS[toolMenu.tool], () => undefined, { checked: true }),
            separator,
            ...toolParamItems(toolMenu.tool),
          ]}
        />
      )}

      {contextMenu && (
        <ContextMenu
          x={contextMenu.screenX}
          y={contextMenu.screenY}
          onClose={() => setContextMenu(null)}
          items={[
            ...(contextMenu.itemId
              ? [
                  menuEntry("Вырезать", cutSelected, { shortcut: "Ctrl+X" }),
                  menuEntry("Копировать", copySelected, { shortcut: "Ctrl+C" }),
                  menuEntry("Дублировать", duplicateSelected, { shortcut: "Ctrl+D" }),
                  menuEntry("Удалить", deleteSelected, { shortcut: "Delete" }),
                  separator,
                  menuEntry("На передний план", () => reorderOne(contextMenu.itemId!, "front")),
                  menuEntry("На задний план", () => reorderOne(contextMenu.itemId!, "back")),
                  menuEntry("Свойства", () => setRightTab("properties")),
                  separator,
                ]
              : []),
            menuEntry("Создать текст здесь", () => createTextAt(contextMenu.x, contextMenu.y)),
            menuEntry("Обрезать страницы по выделению", applySelectionCrop),
            menuEntry("Обрезать ленту по выделению", applyStripCrop),
            menuEntry("Удалить выделенное (вырезать область)", applyDeleteSelection),
            menuEntry("Вписать по ширине", () => canvasRef.current?.fitWidth()),
          ]}
        />
      )}

      {windowsPanelOpen && (
        <WindowsPanel
          windows={viewWindows}
          activeWindowId={activeWindowId}
          workspaces={workspaces}
          activeWorkspaceId={activeWorkspaceId}
          onClose={() => setWindowsPanelOpen(false)}
          onFocus={(id) => void focusWindow(id)}
          onCloseWindow={(id) => void closeViewWindowById(id)}
          onCloseAll={() => void closeAllViewWindows()}
          onOpenWindow={(kind) => void openViewWindow(kind)}
          onSaveWorkspace={() => void saveCurrentWorkspace()}
          onRestoreWorkspace={(id) => void restoreWorkspaceById(id)}
          onRenameWorkspace={renameWorkspaceById}
          onDeleteWorkspace={deleteWorkspaceById}
        />
      )}
      {closePromptOpen && (
        <ClosePromptModal
          busy={closingApp}
          onSave={() => void handleCloseSave()}
          onDiscard={handleCloseDiscard}
          onCancel={() => setClosePromptOpen(false)}
        />
      )}
      {pendingUnsaved && (
        <UnsavedChangesModal
          action={pendingUnsaved.action}
          busy={unsavedBusy}
          onSave={() => void handleUnsavedSave()}
          onDiscard={() => void handleUnsavedDiscard()}
          onCancel={handleUnsavedCancel}
        />
      )}
      {workspaceOffer &&
        (() => {
          const plan = planWorkspaceRestore(
            workspaceOffer,
            doc?.title ?? "",
            doc?.path ?? null
          );
          return (
            <RestoreWorkspaceModal
              name={workspaceOffer.name}
              documentTitle={workspaceOffer.documentTitle}
              windowCount={workspaceOffer.windows.length}
              reason={plan.canRestore ? null : plan.reason ?? "Документ не открыт"}
              onRestore={() => {
                const id = workspaceOffer.id;
                setWorkspaceOfferId(null);
                void restoreWorkspaceById(id);
              }}
              onDecline={() => setWorkspaceOfferId(null)}
            />
          );
        })()}
      {settingsOpen && (
        <SettingsModal
          settings={aiSettings}
          activeProviderId={provider.id}
          keyStatus={keyStatus}
          agentMode={agentMode}
          setAgentMode={setAgentMode}
          onSave={async (next) => {
            await persistSettings(next);
            setSettingsOpen(false);
            notify("Настройки ИИ сохранены");
          }}
          onKeySet={handleKeySet}
          onKeyDelete={handleKeyDelete}
          onClose={() => setSettingsOpen(false)}
          theme={theme}
          onThemeChange={setTheme}
          targetLanguage={targetLanguage}
          onTargetLanguageChange={setTargetLanguage}
          contextLevel={contextLevel}
          onContextLevelChange={setContextLevel}
          aiInstructions={aiInstructions}
          onAiInstructionsChange={setAiInstructions}
          profiles={profiles}
          activeProfileId={activeProfileId}
          onApplyProfile={applyMangaProfile}
          onSaveProfile={saveMangaProfile}
          onDeleteProfile={removeMangaProfile}
        />
      )}
      {hotkeysOpen && <HotkeysModal onClose={() => setHotkeysOpen(false)} />}
      {exportResult && (
        <ExportResultModal
          result={exportResult}
          onOpenFolder={() => {
            const directory = exportSettings.directory;
            if (directory) {
              navigator.clipboard?.writeText(directory);
              notify(`Путь скопирован: ${directory}`);
            }
            setExportResult(null);
          }}
          onClose={() => setExportResult(null)}
        />
      )}
      {analysisOpen && <ChapterAnalysisDialog onClose={() => setAnalysisOpen(false)} />}
      {parserOpen && (
        <ParserDialog
          onClose={() => setParserOpen(false)}
          onFinished={(report) => {
            const saved = report.results.reduce((sum, item) => sum + item.saved, 0);
            const skipped = report.results.reduce((sum, item) => sum + item.skipped, 0);
            const failed = report.results.reduce((sum, item) => sum + item.failed, 0);
            notify(
              `Скачано глав: ${report.results.length}, изображений: ${saved}, пропущено: ${skipped}, ошибок: ${failed}`
            );
          }}
        />
      )}
      {recovery && (
        <RecoveryModal
          info={recovery}
          onRestore={() => void restoreRecovery()}
          onDiscard={() => void discardRecovery()}
          onClose={() => setRecovery(null)}
        />
      )}
      {pendingRecovery && pendingRecovery.length > 0 && (
        <div className="fixed inset-0 z-50 flex items-center justify-center bg-black/60">
          <div className="w-[460px] rounded-xl border border-line bg-panel p-4 text-body shadow-2xl">
            <div className="mb-2 text-sm font-semibold">Восстановить сессию?</div>
            <p className="mb-3 text-xs leading-relaxed text-muted">
              Найдены несохранённые документы прошлой сессии. Восстановить их как
              вкладки? Восстановленные документы остаются несохранёнными.
            </p>
            <ul className="mb-3 max-h-48 space-y-1 overflow-y-auto text-xs">
              {pendingRecovery.map((entry) => (
                <li key={entry.docId} className="flex items-center justify-between gap-2">
                  <span className="truncate">{entry.title || entry.docId}</span>
                  <span className={entry.valid ? "text-muted" : "text-rose-300"}>
                    {entry.valid ? `${entry.items} объект(ов)` : "повреждён"}
                  </span>
                </li>
              ))}
            </ul>
            <div className="flex justify-end gap-2">
              <button className="btn" onClick={() => void discardPendingRecovery()}>
                Отклонить
              </button>
              <button className="btn btn-primary" onClick={() => void restorePendingRecovery()}>
                Восстановить
              </button>
            </div>
          </div>
        </div>
      )}
      {tabCloseConfirm && (
        <div className="fixed inset-0 z-50 flex items-center justify-center bg-black/60">
          <div className="w-[380px] rounded-xl border border-line bg-panel p-4 text-body shadow-2xl">
            <div className="mb-2 text-sm font-semibold">Закрыть документ?</div>
            <p className="mb-4 text-xs leading-relaxed text-muted">
              «{tabCloseConfirm.title}» содержит несохранённые изменения. Откройте его,
              чтобы сохранить, или закройте без сохранения.
            </p>
            <div className="flex justify-end gap-2">
              <button className="btn" onClick={() => setTabCloseConfirm(null)}>
                Отмена
              </button>
              <button
                className="btn text-rose-300"
                onClick={() => {
                  const id = tabCloseConfirm.id;
                  setTabCloseConfirm(null);
                  void finishCloseDoc(id);
                }}
              >
                Закрыть без сохранения
              </button>
            </div>
          </div>
        </div>
      )}
      {toast && (
        <div className="pointer-events-none fixed bottom-14 left-1/2 z-[60] -translate-x-1/2 rounded-xl border border-line bg-panel px-4 py-2 text-xs text-body shadow-2xl">
          {toast}
        </div>
      )}
    </div>
  );
}

/**
 * A satellite window created by the Rust window manager renders the read-only
 * viewer. The main window always renders the full editor. Keeping the switch in
 * a tiny wrapper guarantees both variants keep a stable hook order.
 */
export default function App() {
  const view = readViewParams();
  if (view) return <WindowViewer params={view} />;
  return <EditorApp />;
}
