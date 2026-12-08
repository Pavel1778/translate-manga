import { useCallback, useEffect, useMemo, useRef, useState } from "react";
import { open as openDialog, save as saveDialog } from "@tauri-apps/plugin-dialog";
import { listen } from "@tauri-apps/api/event";
import {
  Download,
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
  Wrench,
} from "lucide-react";
import CanvasStage, {
  type CanvasHandle,
  type SplitPreview,
} from "./components/CanvasStage";
import ChatPanel from "./components/ChatPanel";
import ExportPanel, { type ExportSettings } from "./components/ExportPanel";
import {
  ExportResultModal,
  HotkeysModal,
  SettingsModal,
} from "./components/Modals";
import ToolRail from "./components/ToolRail";
import ToolsPanel from "./components/ToolsPanel";
import ObjectPanel from "./components/ObjectPanel";
import OcrPanel from "./components/OcrPanel";
import TranslationPanel from "./components/TranslationPanel";
import SplitView from "./components/SplitView";
import RecoveryModal from "./components/RecoveryModal";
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
import * as api from "./lib/api";
import {
  DEFAULT_LAYERS,
  SHAPE_LAYER_ID,
  TEXT_LAYER_ID,
  createLayer,
  itemIsLocked,
  itemIsVisible,
  layerItemCount,
  layerMap,
  migrateItems,
  moveItemsToLayer,
  moveLayer,
  normalizeLayers,
  sortItemsByLayer,
} from "./lib/layers";
import { isTypingTarget, shortcutFor } from "./lib/shortcuts";
import { applyTheme, loadTheme, saveTheme } from "./lib/theme";
import { loadSettings, saveSettings, type AppSettings } from "./lib/settings";
import { pickActiveLayer } from "./lib/layers";
import { cropTargetForRect } from "./lib/pageCrop";
import { DEFAULT_SHAPE_STYLE } from "./lib/shapeDefaults";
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
  type OcrStatus,
  type ProjectVersion,
  type RecoveryInfo,
  type ThemeMode,
  type TranslationItem,
} from "./types";

const AGENT_KEY = "zps-agent-mode";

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
  fontSize: 24,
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

export default function App() {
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
  const [selectedRegionId, setSelectedRegionId] = useState<string | null>(null);
  const [translateBusy, setTranslateBusy] = useState(false);
  const [translateProgress, setTranslateProgress] = useState<{ done: number; total: number } | null>(null);
  const [cleanProgress, setCleanProgress] = useState<{ done: number; total: number } | null>(null);
  const [splitView, setSplitView] = useState(false);
  const [pageY, setPageY] = useState<number | null>(null);
  const [theme, setTheme] = useState<ThemeMode>(() => loadTheme());
  const [recovery, setRecovery] = useState<RecoveryInfo | null>(null);
  const [projectPath, setProjectPath] = useState<string | null>(null);
  const [meta, setMeta] = useState<Record<string, unknown>>({});
  const [dirty, setDirty] = useState(false);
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
    | "export"
  >(() => {
    const saved = initialSettings.panels.rightTab;
    const valid = [
      "layers", "properties", "history", "pages", "tools",
      "objects", "ocr", "translate", "ai", "export",
    ];
    return (valid.includes(saved) ? saved : "layers") as
      | "layers" | "properties" | "history" | "pages" | "tools"
      | "objects" | "ocr" | "translate" | "ai" | "export";
  });
  const [settingsOpen, setSettingsOpen] = useState(false);
  const [hotkeysOpen, setHotkeysOpen] = useState(false);
  const [mode, setMode] = useState<InteractionMode>("idle");
  const [editingTextId, setEditingTextId] = useState<string | null>(null);
  const [layerList, setLayerList] = useState<Layer[]>(() => DEFAULT_LAYERS.map((layer) => ({ ...layer })));
  const [activeLayerId, setActiveLayerId] = useState<string>(TEXT_LAYER_ID);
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
      version: 2,
      tool,
      brush,
      fillTolerance: brush.fillTolerance,
      textStyle,
      grid: { enabled: showGrid, size: gridSize, snap: false },
      panels: { rightTab, showPageStrip: true },
      theme,
    });
  }, [tool, brush, textStyle, showGrid, gridSize, rightTab, theme]);
  const [provider, setProvider] = useState<ProviderConfig>(DEFAULT_PROVIDER);
  const [aiSettings, setAiSettings] = useState<AiSettings>(DEFAULT_SETTINGS);
  const [keyStatus, setKeyStatus] = useState<Record<string, boolean>>({});
  const [agentMode, setAgentMode] = useState(
    () => localStorage.getItem(AGENT_KEY) !== "0"
  );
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
  const layerListRef = useRef(layerList);
  const activeLayerIdRef = useRef(activeLayerId);
  const editingTextIdRef = useRef(editingTextId);
  const textEditBeforeRef = useRef<Item[] | null>(null);
  const textEditOriginalRef = useRef<string>("");
  const textEditIsNewRef = useRef(false);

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
  layerListRef.current = layerList;
  activeLayerIdRef.current = activeLayerId;
  editingTextIdRef.current = editingTextId;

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
  const layerOpacity = useMemo(
    () => new Map(layerList.map((layer) => [layer.id, layer.opacity])),
    [layerList]
  );
  const editingTextItem = useMemo(
    () =>
      editingTextId
        ? (items.find((item) => item.id === editingTextId) as TextItem | undefined) ?? null
        : null,
    [editingTextId, items]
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
        const info = await api.recoveryStatus();
        if (info.pending) {
          setRecovery(info);
          return;
        }
      } catch {
        // recovery check must not block startup
      }
      try {
        const path = await api.startupPath();
        if (path) await openChapterAt(path);
      } catch {
        // no startup path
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

  const pushHistory = useCallback((entry: HistoryEntry) => {
    setHistory((previous) => {
      const entries = [...previous.entries.slice(0, previous.index), entry].slice(-60);
      const next = { entries, index: entries.length };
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
      const normalized = next.map((item) => {
        if (item.layerId && layerListRef.current.some((layer) => layer.id === item.layerId)) {
          return item;
        }
        const preferred = item.kind === "text" ? TEXT_LAYER_ID : SHAPE_LAYER_ID;
        const fallback = layerListRef.current.some((layer) => layer.id === preferred)
          ? preferred
          : layerListRef.current[0]?.id;
        return fallback ? { ...item, layerId: fallback } : item;
      });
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

  const refreshDocument = useCallback(async () => {
    const info = await api.documentInfo();
    docRef.current = info;
    setDoc(info);
    setRev(info.rev);
    return info;
  }, []);

  const afterRaster = useCallback(
    async (label: string) => {
      try {
        const info = await refreshDocument();
        pushHistory({ type: "raster", label });
        setDirty(true);
        return info;
      } catch (error) {
        notify(String(error));
        return null;
      }
    },
    [notify, pushHistory, refreshDocument]
  );

  const applyDocInfo = useCallback((info: DocInfo) => {
    docRef.current = info;
    setDoc(info);
    setRev(info.rev);
    if (info.pages_info) {
      setPages(info.pages_info);
      setActivePage((previous) =>
        Math.min(previous, Math.max(0, (info.pages_info?.length ?? 1) - 1))
      );
    }
    setSelection(null);
    setCropRect(null);
    setSplitPreview(null);
    setSelectedPageIndices([]);
  }, []);

  const undo = useCallback(async () => {
    const current = historyRef.current;
    if (current.index === 0) return;
    const entry = current.entries[current.index - 1];
    try {
      if (entry.type === "vector") {
        itemsRef.current = entry.before;
        setItems(entry.before);
        if (entry.beforeGroups) {
          groupsRef.current = entry.beforeGroups;
          setGroups(entry.beforeGroups);
        }
        if (entry.beforeLayers) {
          layerListRef.current = entry.beforeLayers;
          setLayerList(entry.beforeLayers);
        }
        setSelectedIds([]);
      } else {
        const info = await api.undoRaster();
        if (info) applyDocInfo(info);
      }
      const next = { entries: current.entries, index: current.index - 1 };
      historyRef.current = next;
      setHistory(next);
      setDirty(true);
    } catch (error) {
      notify(`Не удалось отменить действие: ${String(error)}`);
    }
  }, [applyDocInfo, notify, refreshDocument]);

  const redo = useCallback(async () => {
    const current = historyRef.current;
    if (current.index >= current.entries.length) return;
    const entry = current.entries[current.index];
    try {
      if (entry.type === "vector") {
        itemsRef.current = entry.after;
        setItems(entry.after);
        if (entry.afterGroups) {
          groupsRef.current = entry.afterGroups;
          setGroups(entry.afterGroups);
        }
        if (entry.afterLayers) {
          layerListRef.current = entry.afterLayers;
          setLayerList(entry.afterLayers);
        }
        setSelectedIds([]);
      } else {
        const info = await api.redoRaster();
        if (info) applyDocInfo(info);
      }
      const next = { entries: current.entries, index: current.index + 1 };
      historyRef.current = next;
      setHistory(next);
      setDirty(true);
    } catch (error) {
      notify(`Не удалось повторить действие: ${String(error)}`);
    }
  }, [applyDocInfo, notify, refreshDocument]);

  const primarySelectedId = () =>
    selectedIdsRef.current[selectedIdsRef.current.length - 1] ?? null;

  const deleteSelected = useCallback(() => {
    const ids = selectedIdsRef.current;
    if (!ids.length) {
      notify("Выделите текст или фигуру на холсте");
      return;
    }
    const next = itemsRef.current.filter((item) => !ids.includes(item.id));
    updateItems(next, "Удаление объектов", pruneGroups(groupsRef.current, next));
    setSelectedIds([]);
  }, [notify, updateItems]);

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

  const copySelected = useCallback(() => {
    const ids = selectedIdsRef.current;
    clipboardRef.current = itemsRef.current.filter((item) => ids.includes(item.id));
    if (clipboardRef.current.length) notify(`Скопировано объектов: ${clipboardRef.current.length}`);
  }, [notify]);

  const cutSelected = useCallback(() => {
    if (!selectedIdsRef.current.length) {
      notify("Выделите объекты для вырезания");
      return;
    }
    copySelected();
    deleteSelected();
  }, [copySelected, deleteSelected, notify]);

  const pasteClipboard = useCallback(() => {
    if (!clipboardRef.current.length) return;
    const copies = clipboardRef.current.map((item) => ({
      ...item,
      id: newId(),
      groupId: null,
      x: item.x + 32,
      y: item.y + 32,
    }));
    updateItems([...itemsRef.current, ...copies], "Вставка объектов");
    setSelectedIds(copies.map((item) => item.id));
  }, [updateItems]);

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

  const beginTextEdit = useCallback(
    (item: TextItem, isNew = false, beforeOverride?: Item[]) => {
      textEditBeforeRef.current = beforeOverride ?? itemsRef.current;
      textEditOriginalRef.current = item.text;
      textEditIsNewRef.current = isNew;
      editingTextIdRef.current = item.id;
      setEditingTextId(item.id);
      setSelectedIds([item.id]);
      setMode("text-edit");
    },
    []
  );

  const updateTextDraft = useCallback((id: string, text: string) => {
    const next = itemsRef.current.map((item) =>
      item.id === id ? ({ ...item, text } as Item) : item
    );
    itemsRef.current = next;
    setItems(next);
  }, []);

  const finishTextEdit = useCallback(
    (cancel = false) => {
      const id = editingTextIdRef.current;
      if (!id) return;
      const before = textEditBeforeRef.current ?? itemsRef.current;
      const after = itemsRef.current;
      const item = after.find((entry) => entry.id === id);
      const empty = !item || (item.kind === "text" && item.text.trim().length === 0);
      if (cancel || (textEditIsNewRef.current && empty)) {
        itemsRef.current = before;
        setItems(before);
      } else {
        const final = empty ? after.filter((entry) => entry.id !== id) : after;
        const changed = JSON.stringify(before) !== JSON.stringify(final);
        if (changed) {
          pushHistory({
            type: "vector",
            before,
            after: final,
            beforeGroups: groupsRef.current,
            afterGroups: groupsRef.current,
            label: textEditIsNewRef.current ? "Добавлен текст" : "Изменение текста",
          });
        }
        itemsRef.current = final;
        setItems(final);
        setDirty(true);
      }
      editingTextIdRef.current = null;
      setEditingTextId(null);
      textEditBeforeRef.current = null;
      textEditIsNewRef.current = false;
      setMode("idle");
      if (!cancel) {
        const stillThere = itemsRef.current.find((entry) => entry.id === id);
        if (stillThere) setSelectedIds([id]);
      }
    },
    [pushHistory]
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
    },
    []
  );

  const createTextAt = useCallback(
    (x: number, y: number) => {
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
        text: "",
        ...textStyleRef.current,
        layer: "text",
        layerId: targetLayer,
      };
      const next = [...before, item];
      itemsRef.current = next;
      setItems(next);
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
        setCropRect(selectionRef.current ?? null);
      } else {
        setCropRect(null);
      }
    },
    [finishTextEdit]
  );

  const afterPageOp = useCallback(
    (info: DocInfo, label: string) => {
      applyDocInfo(info);
      pushHistory({ type: "raster", label });
      setDirty(true);
      const hadRegions = ocrRegionsRef.current.length > 0;
      if (hadRegions) {
        setOcrRegions([]);
        setTranslations([]);
        setSelectedRegionId(null);
      }
      notify(
        hadRegions
          ? `${label}: готово. OCR-регионы сброшены, так как изменилась геометрия страниц`
          : `${label}: готово`
      );
    },
    [applyDocInfo, notify, pushHistory]
  );

  const runPageOp = useCallback(
    async (label: string, operation: () => Promise<DocInfo>) => {
      setBusy(`${label}…`);
      try {
        const info = await operation();
        afterPageOp(info, label);
      } catch (error) {
        notify(`${label}: ${String(error)}`);
      } finally {
        setBusy(null);
      }
    },
    [afterPageOp, notify]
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
   * Crop the page the rectangle sits on. The rectangle is a document-space
   * selection, so it is mapped to page-local coordinates first; cropping the
   * whole strip (the old behaviour) deleted every other page of the chapter.
   */
  const applyCropRect = useCallback(
    (rect: Selection, label: string) => {
      const target = cropTargetForRect(pages, activePageRef.current, rect);
      if (!target) {
        notify("Не удалось определить страницу для обрезки");
        return;
      }
      void runPageOp(label, () =>
        api.cropPage(target.pageIndex, target.x, target.y, target.w, target.h)
      );
    },
    [notify, pages, runPageOp]
  );

  const applyCrop = useCallback(() => {
    const rect = activeCropRect();
    if (!rect) {
      notify("Задайте область обрезки на холсте");
      return;
    }
    applyCropRect(rect, "Обрезка области");
  }, [activeCropRect, applyCropRect, notify]);

  const applySelectionCrop = useCallback(() => {
    const rect = activeCropRect();
    if (!rect) {
      notify("Сначала выделите область прямоугольником (R)");
      return;
    }
    applyCropRect(rect, "Обрезка выделения");
  }, [activeCropRect, applyCropRect, notify]);

  const splitActivePage = useCallback(
    (orientation: "horizontal" | "vertical", position: number, gap: number) => {
      void runPageOp("Разрезание страницы", () =>
        api.splitPage(activePageRef.current, orientation, Math.round(position), Math.round(gap))
      );
    },
    [runPageOp]
  );

  const splitActivePageLine = useCallback(
    (x1: number, y1: number, x2: number, y2: number, gap: number) => {
      void runPageOp("Разрезание по линии", () =>
        api.splitPageLine(
          activePageRef.current,
          Math.round(x1),
          Math.round(y1),
          Math.round(x2),
          Math.round(y2),
          Math.round(gap)
        )
      );
    },
    [runPageOp]
  );

  const mergePagesAt = useCallback(
    (indices: number[], gap: number, orientation: "horizontal" | "vertical") => {
      void runPageOp("Объединение страниц", () =>
        api.mergePages(indices, Math.round(gap), orientation)
      );
    },
    [runPageOp]
  );

  const transformActivePage = useCallback(
    (op: "rotate90" | "rotate180" | "rotate270" | "flip-h" | "flip-v" | "trim") => {
      void runPageOp("Преобразование страницы", () => api.transformPage(activePageRef.current, op));
    },
    [runPageOp]
  );

  const resizeDocumentTo = useCallback(
    (width: number, height: number) => {
      void runPageOp("Изменение размера изображения", () => api.resizeDocument(width, height));
    },
    [runPageOp]
  );

  const deletePageAt = useCallback(
    (index: number) => {
      void runPageOp("Удаление страницы", () => api.deletePage(index));
    },
    [runPageOp]
  );

  const movePageTo = useCallback(
    (from: number, to: number) => {
      if (to < 0 || to >= pages.length) return;
      void runPageOp("Перемещение страницы", () => api.movePage(from, to));
    },
    [pages.length, runPageOp]
  );

  const newProject = useCallback(async () => {
    if (dirty && !window.confirm("Текущие изменения не сохранены. Создать новый проект?")) {
      return;
    }
    setBusy("Создаю документ…");
    try {
      const info = await api.newDocument(1200, 1600);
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
      setDirty(false);
      notify("Новый документ создан");
    } catch (error) {
      notify(`Не удалось создать документ: ${String(error)}`);
    } finally {
      setBusy(null);
    }
  }, [dirty, notify]);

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
    () => ({
      ...metaRef.current,
      title: docRef.current?.title ?? metaRef.current.title,
      groups: groupsRef.current,
      layers: layerListRef.current,
      active_layer: activeLayerIdRef.current,
      ocr_regions: ocrRegionsRef.current,
      translations: translationsRef.current,
      glossary: glossaryRef.current,
      versions: versionsRef.current,
    }),
    []
  );

  const openChapterAt = useCallback(
    async (path: string, recursive = recursiveImport) => {
      setBusy("Импортирую страницы…");
      try {
        const info = await api.openChapter(path, recursive);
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
        setMeta({ title: info.title, chapter_dir: path });
        setGroups([]);
        setOcrRegions([]);
        setTranslations([]);
        setGlossary([]);
        setVersions([]);
        setSelectedRegionId(null);
        setDirty(false);
        setSelection(null);
        setMaskPoints([]);
        setRev(0);
        setSelectedIds([]);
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
    [notify, recursiveImport]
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
    await openChapterAt(selected);
  }, [openChapterAt]);

  const openProject = useCallback(async () => {
    const selected = await openDialog({
      directory: true,
      multiple: false,
      title: "Открыть проект .zpproj (выберите папку проекта)",
    });
    if (typeof selected !== "string") return;
    setBusy("Открываю проект…");
    try {
      const info = await api.openProject(selected);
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
      setDirty(false);
      setSelection(null);
      setMaskPoints([]);
      setSelectedIds([]);
      notify(`Проект открыт: ${info.title}`);
    } catch (error) {
      notify(`Не удалось открыть проект: ${String(error)}`);
    } finally {
      setBusy(null);
    }
  }, [notify]);

  const saveProject = useCallback(async (forceNewPath = false) => {
    if (!docRef.current) return;
    let path = forceNewPath ? null : projectPathRef.current;
    if (!path) {
      const selected = await saveDialog({
        defaultPath: `${sanitizeName(docRef.current.title)}.zpproj`,
        filters: [{ name: "Проект «Зато Перевели»", extensions: ["zpproj"] }],
        title: "Сохранить проект",
      });
      if (!selected) return;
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
      setDirty(false);
      notify(`Проект сохранён: ${saved}`);
    } catch (error) {
      notify(`Не удалось сохранить проект: ${String(error)}`);
    } finally {
      setBusy(null);
    }
  }, [collectMeta, notify]);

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
      const maxHeight = overrides?.maxHeight ?? exportRef.current.maxHeight;
      const zip = overrides?.zip ?? exportRef.current.zip;
      const settings = exportRef.current;
      const pageIndex = settings.scope === "page" ? activePageRef.current : null;
      setBusy(
        pageIndex === null
          ? "Рендерю и нарезаю главу…"
          : `Рендерю страницу ${pageIndex + 1}…`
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
            pageWise: settings.scope === "pages",
          },
          itemsRef.current
        );
        setExportResult(result);
        notify(
          pageIndex === null
            ? `Экспорт готов: ${result.pages} файлов`
            : `Страница ${pageIndex + 1} экспортирована: ${result.pages} файл(ов)`
        );
      } catch (error) {
        notify(`Ошибка экспорта: ${String(error)}`);
      } finally {
        setBusy(null);
      }
    },
    [notify]
  );

  const cropTop = useCallback(
    async (pixels: number) => {
      if (!docRef.current || pixels <= 0) return;
      setBusy("Обрезаю ленту…");
      try {
        const info = await api.cropVertical(Math.round(pixels), 0);
        setDoc(info);
        docRef.current = info;
        setRev(info.rev);
        pushHistory({ type: "raster", label: "Обрезка сверху" });
        setDirty(true);
        setSelection(null);
        notify(`Срезано сверху: ${pixels} px. Высота: ${info.height} px`);
      } catch (error) {
        notify(`Не удалось обрезать: ${String(error)}`);
      } finally {
        setBusy(null);
      }
    },
    [notify, pushHistory]
  );

  const cropBottom = useCallback(
    async (pixels: number) => {
      if (!docRef.current || pixels <= 0) return;
      setBusy("Обрезаю ленту…");
      try {
        const info = await api.cropVertical(0, Math.round(pixels));
        setDoc(info);
        docRef.current = info;
        setRev(info.rev);
        pushHistory({ type: "raster", label: "Обрезка снизу" });
        setDirty(true);
        setSelection(null);
        notify(`Срезано снизу: ${pixels} px. Высота: ${info.height} px`);
      } catch (error) {
        notify(`Не удалось обрезать: ${String(error)}`);
      } finally {
        setBusy(null);
      }
    },
    [notify, pushHistory]
  );

  const removeBand = useCallback(async () => {
    const current = selectionRef.current;
    if (!current) {
      notify("Сначала выделите полосу рамкой (R)");
      return;
    }
    setBusy("Удаляю полосу…");
    try {
      const info = await api.removeBand(
        Math.round(current.y),
        Math.round(current.y + current.h)
      );
      setDoc(info);
      docRef.current = info;
      setRev(info.rev);
      pushHistory({ type: "raster", label: "Удаление полосы" });
      setDirty(true);
      setSelection(null);
      notify(`Полоса удалена. Высота: ${info.height} px`);
    } catch (error) {
      notify(`Не удалось удалить полосу: ${String(error)}`);
    } finally {
      setBusy(null);
    }
  }, [notify, pushHistory]);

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
    const item = itemsRef.current.find((entry) => entry.id === selectedIdsRef.current[selectedIdsRef.current.length - 1]);
    if (!item || item.kind !== "text") {
      notify("Выделите текстовый блок на холсте");
      return;
    }
    updateItems(
      itemsRef.current.map((entry) =>
        entry.id === item.id ? { ...(item as TextItem), ...textStyleRef.current } : entry
      ),
      "Стиль текста"
    );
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
      const item = itemsRef.current.find((entry) => entry.id === selectedIdsRef.current[selectedIdsRef.current.length - 1]);
      if (item && item.kind === "text") {
        updateItems(
          itemsRef.current.map((entry) =>
            entry.id === item.id ? { ...(item as TextItem), ...presets[preset] } : entry
          ),
          "Пресет текста"
        );
      }
      notify(`Применён пресет: ${preset === "dialog" ? "Обычный диалог" : preset === "thought" ? "Мысли" : "Звук / Крик"}`);
    },
    [notify, updateItems]
  );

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
      updateItems([...itemsRef.current, item], "Вставка перевода");
      setSelectedIds([item.id]);
      setTool("select");
    },
    [updateItems]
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
          "русский"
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
        if (selection) {
          event.preventDefault();
          setSelection(null);
          setMaskPoints([]);
          return;
        }
        return;
      }

      if (mode === "text-edit") return;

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
          pasteClipboard();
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
        case "view.theme":
          setTheme((value) => (value === "light" ? "dark" : "light"));
          break;
        case "view.grid":
          setShowGrid((value) => !value);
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
    openFolder,
    openProject,
    pasteClipboard,
    redo,
    runExport,
    saveProject,
    selection,
    splitPreview,
    toggleSelectedTextFormat,
    undo,
    ungroupSelected,
  ]);

  useEffect(() => {
    const timer = setInterval(() => {
      const currentDoc = docRef.current;
      if (!currentDoc || !dirty) return;
      api
        .autosaveProject(itemsRef.current, layersRef.current, collectMeta())
        .then((path) => notify(`Автосохранение: ${path}`))
        .catch((error) => console.error("Автосохранение не удалось", error));
    }, 3 * 60 * 1000);
    return () => clearInterval(timer);
  }, [dirty, notify]);

  const translateAbortRef = useRef<AbortController | null>(null);
  const dirtyRef = useRef(dirty);
  dirtyRef.current = dirty;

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

  const mergeRegions = useCallback((incoming: OcrRegion[]) => {
    setOcrRegions((previous) => {
      const map = new Map(previous.map((region) => [region.id, region]));
      incoming.forEach((region) => map.set(region.id, region));
      return Array.from(map.values()).sort(
        (left, right) =>
          left.pageIndex - right.pageIndex || left.order - right.order
      );
    });
    setDirty(true);
  }, []);

  const runOcrPage = useCallback(
    async (language: string) => {
      if (!docRef.current) return;
      setOcrBusy(true);
      try {
        const result = await api.ocrPage(activePage, language);
        mergeRegions(result.regions);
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
        mergeRegions(result.pages.flatMap((page) => page.regions));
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

  const updateRegion = useCallback((id: string, text: string) => {
    setOcrRegions((previous) =>
      previous.map((region) => (region.id === id ? { ...region, text } : region))
    );
    setDirty(true);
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
      updateItems([...itemsRef.current, item], "Текст из OCR");
      setSelectedIds([item.id]);
      setTranslations((previous) =>
        previous.map((translation) =>
          translation.regionId === region.id
            ? { ...translation, itemId: item.id, updatedAt: Date.now() }
            : translation
        )
      );
      notify("Текстовый объект создан");
    },
    [notify, updateItems]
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
      setTranslations((previous) => [...previous, ...additions]);
      setDirty(true);
    }
    return { regions, translations: Array.from(existing.values()) };
  }, []);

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
                "русский",
                glossaryRef.current,
                `Глава: ${docRef.current?.title ?? ""}`,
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
        setTranslations((previous) =>
          previous.map((translation) => {
            if (byId.has(translation.id)) {
              return {
                ...translation,
                target: byId.get(translation.id) as string,
                status: "translated",
                provider: providerRef.current.name,
                model: providerRef.current.model,
                error: undefined,
                updatedAt: Date.now(),
              };
            }
            if (errors.has(translation.id)) {
              return {
                ...translation,
                status: "error",
                error: errors.get(translation.id),
                updatedAt: Date.now(),
              };
            }
            return translation;
          })
        );
        setDirty(true);
        notify(
          `Переведено: ${byId.size} из ${pending.length}${errors.size ? `, ошибок: ${errors.size}` : ""}`
        );
      } finally {
        translateAbortRef.current = null;
        setTranslateBusy(false);
        setTranslateProgress(null);
      }
    },
    [ensureTranslations, notify]
  );

  const cancelTranslation = useCallback(() => {
    translateAbortRef.current?.abort();
  }, []);

  const updateTranslationTarget = useCallback((id: string, target: string) => {
    setTranslations((previous) =>
      previous.map((translation) =>
        translation.id === id
          ? {
              ...translation,
              target,
              status: "edited",
              error: undefined,
              updatedAt: Date.now(),
            }
          : translation
      )
    );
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
      updateItems([...itemsRef.current, item], "Текст из перевода");
      setTranslations((previous) =>
        previous.map((value) =>
          value.id === translation.id
            ? { ...value, itemId: item.id, updatedAt: Date.now() }
            : value
        )
      );
      setSelectedIds([item.id]);
    },
    [updateItems]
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

  const toggleRegionExcluded = useCallback((id: string) => {
    setOcrRegions((previous) =>
      previous.map((region) =>
        region.id === id ? { ...region, excluded: !region.excluded } : region
      )
    );
    setDirty(true);
  }, []);

  const clearOcr = useCallback(() => {
    if (!ocrRegionsRef.current.length) return;
    setOcrRegions([]);
    setTranslations([]);
    setSelectedRegionId(null);
    setDirty(true);
    notify("OCR-данные удалены");
  }, [notify]);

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
      setActiveLayerId(recoveredLayerList[recoveredLayerList.length - 1].id);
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
      setDirty(true);
      setSelectedIds([]);
      setSelectedRegionId(null);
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

  const preferredOcrLanguage =
    ocrStatus?.languages.find((language) => language === "chi_sim+eng") ??
    ocrStatus?.languages[0] ??
    "eng";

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
  const hasDoc = !!doc;
  const textSelected = selectedItem?.kind === "text";

  const toolMenuItems: MenuItem[] = (Object.keys(TOOL_LABELS) as Tool[]).map((id) =>
    menuEntry(TOOL_LABELS[id], () => changeTool(id), {
      shortcut: TOOL_SHORTCUTS[id],
      checked: tool === id,
    })
  );

  const menus: MenuDefinition[] = [
    {
      id: "file",
      label: "Файл",
      items: [
        menuEntry("Новый проект", () => void newProject(), { shortcut: "Ctrl+N" }),
        menuEntry("Открыть главу…", () => void openFolder(), { shortcut: "Ctrl+O" }),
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
      id: "image",
      label: "Изображение",
      items: [
        menuEntry("Инструмент обрезки", () => changeTool("crop"), {
          shortcut: "C",
          disabled: !hasDoc,
        }),
        menuEntry("Обрезать по выделению", applySelectionCrop, { disabled: !hasDoc }),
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

      <div className="flex min-h-0 flex-1">
        <ToolRail
          tool={tool}
          setTool={changeTool}
          color={brush.color}
          setColor={(color) => setBrush({ ...brush, color })}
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

          <div className="relative min-h-0 flex-1">
            {doc && splitView ? (
              <SplitView
                doc={doc}
                rev={rev}
                items={items}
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
                items={items}
                renderItems={renderItems}
                selectableItems={selectableItems}
                layerOpacity={layerOpacity}
                ocrRegions={ocrRegions}
                selectedRegionId={selectedRegionId}
                showOcr={showOcr}
                onSelectRegion={selectRegion}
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
                cropRect={cropRect}
                setCropRect={setCropRect}
                cropAspect={cropAspect}
                splitPreview={splitPreview}
                editingTextId={editingTextId}
                onItemsChange={updateItems}
                onRasterChange={(label) => void afterRaster(label)}
                onTextEdit={openTextEditor}
                onCreateText={createTextAt}
                onShapeCreated={(item) => {
                  // A new shape is white on a white page until the user styles
                  // it. Selecting it (and leaving the shape tool) shows the
                  // transformer outline and the properties panel immediately.
                  setSelectedIds([item.id]);
                  setTool("select");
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
                  setRightTab("pages");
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
                    JPG, PNG, WEBP, GIF, BMP, TIFF, AVIF. Формат определяется по содержимому.
                    Натуральная сортировка: 1, 2, … 109. Повреждённые страницы пропускаются с отчётом.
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
              <div className="grid grid-cols-5 gap-0.5 border-b border-line p-1">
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
                        onApplyCrop={applyCrop}
                        onApplySelectionCrop={applySelectionCrop}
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
                        onResizeDocument={() => undefined}
                        selectedIndices={selectedPageIndicesForOps}
                        onSelectedChange={setSelectedPageIndices}
                        version={rev}
                      />
                    </div>
                  </div>
                )}

                {rightTab === "tools" && (
                  <div className="h-full overflow-y-auto">
                    <ToolsPanel
                      tool={tool}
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
                  />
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

                {rightTab === "export" && (
                  <div className="h-full overflow-y-auto">
                    <ExportPanel
                      settings={exportSettings}
                      setSettings={setExportSettings}
                      onChooseDirectory={chooseExportDirectory}
                      onExport={() => void runExport()}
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
            menuEntry("Обрезать по выделению", applySelectionCrop),
            menuEntry("Вписать по ширине", () => canvasRef.current?.fitWidth()),
          ]}
        />
      )}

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
      {recovery && (
        <RecoveryModal
          info={recovery}
          onRestore={() => void restoreRecovery()}
          onDiscard={() => void discardRecovery()}
          onClose={() => setRecovery(null)}
        />
      )}
      {toast && (
        <div className="pointer-events-none fixed bottom-14 left-1/2 z-[60] -translate-x-1/2 rounded-xl border border-line bg-panel px-4 py-2 text-xs text-body shadow-2xl">
          {toast}
        </div>
      )}
    </div>
  );
}
