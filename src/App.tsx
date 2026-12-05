import { useCallback, useEffect, useMemo, useRef, useState } from "react";
import {
  confirm as confirmDialog,
  open as openDialog,
  save as saveDialog,
} from "@tauri-apps/plugin-dialog";
import { listen } from "@tauri-apps/api/event";
import { Download, FolderOpen, Loader2, Sparkles, Wrench } from "lucide-react";
import CanvasStage, { type CanvasHandle } from "./components/CanvasStage";
import ChatPanel from "./components/ChatPanel";
import ExportPanel, { type ExportSettings } from "./components/ExportPanel";
import {
  ExportResultModal,
  HotkeysModal,
  SettingsModal,
  TextEditModal,
} from "./components/Modals";
import ToolRail from "./components/ToolRail";
import ToolsPanel from "./components/ToolsPanel";
import TopBar from "./components/TopBar";
import PageStrip from "./components/PageStrip";
import ObjectPanel from "./components/ObjectPanel";
import OcrPanel from "./components/OcrPanel";
import TranslationPanel from "./components/TranslationPanel";
import SplitView from "./components/SplitView";
import LayersPanel from "./components/LayersPanel";
import RecoveryModal from "./components/RecoveryModal";
import * as api from "./lib/api";
import { applyTheme, loadTheme, saveTheme } from "./lib/theme";
import { useFps } from "./lib/fps";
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
import { nudgeDelta, toolForShortcut } from "./lib/shortcuts";
import {
  CLEAN_LAYER_ID,
  DEFAULT_LAYERS,
  ORIGINAL_LAYER_ID,
  assignMissingLayers,
  createLayer,
  deleteLayer,
  duplicateLayer,
  itemEditable,
  migrateLayers,
  moveItemsToLayer,
  moveLayer,
  objectCounts,
  renameLayer,
  reorderLayer,
  resolveLayerId,
  setLayerLocked,
  setLayerVisible,
  visibleItems,
} from "./lib/layers";
import {
  type Guide,
  type GridSettings,
  createGuide,
  moveGuide,
  removeGuide,
  snapPoint,
  snapRect,
} from "./lib/positioning";
import { loadSettings, saveSettings, type AppSettings } from "./lib/settings";
import {
  TOOL_LABELS,
  type BrushSettings,
  type ChatMessage,
  type DocInfo,
  type ExportResult,
  type HistoryEntry,
  type HistoryState,
  type Item,
  type Layer,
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
  type ItemGroup,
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
  letterSpacing: 0,
  bgColor: "#ffffff",
  bgAlpha: 0,
};

const DEFAULT_SHAPE_STYLE: ShapeStyle = {
  fill: "#ffffff",
  stroke: "#111111",
  strokeWidth: 3,
  radius: 18,
  opacity: 1,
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
  const [doc, setDoc] = useState<DocInfo | null>(null);
  const [pages, setPages] = useState<PageInfo[]>([]);
  const pagesRef = useRef<PageInfo[]>(pages);
  const [activePage, setActivePage] = useState(0);
  const [recursiveImport, setRecursiveImport] = useState(false);
  const [importErrors, setImportErrors] = useState<string[]>([]);
  const [importWarnings, setImportWarnings] = useState<string[]>([]);
  const [items, setItems] = useState<Item[]>([]);
  const initialSettings = useRef<AppSettings | null>(null);
  if (!initialSettings.current) initialSettings.current = loadSettings();
  const [tool, setTool] = useState<Tool>(initialSettings.current.tool);
  const [brush, setBrush] = useState<BrushSettings>(initialSettings.current!.brush);
  const [fillTolerance, setFillTolerance] = useState(initialSettings.current!.fillTolerance);
  const [textStyle, setTextStyle] = useState<TextStyle>(initialSettings.current!.textStyle);
  const [shapeStyle, setShapeStyle] = useState<ShapeStyle>(DEFAULT_SHAPE_STYLE);
  const [selection, setSelection] = useState<Selection | null>(null);
  const [maskPoints, setMaskPoints] = useState<number[][]>([]);
  const [layersList, setLayersList] = useState<Layer[]>(DEFAULT_LAYERS);
  const [activeLayerId, setActiveLayerId] = useState<string>("layer-text");
  const [guides, setGuides] = useState<Guide[]>([]);
  const [cropRect, setCropRect] = useState<Selection | null>(null);
  const [grid, setGrid] = useState<GridSettings>(initialSettings.current!.grid);
  const layers: LayersState = {
    original: layersList.find((layer) => layer.id === ORIGINAL_LAYER_ID)?.visible !== false,
    clean: layersList.find((layer) => layer.id === CLEAN_LAYER_ID)?.visible !== false,
    shapes: true,
    text: true,
  };
  const layerCounts = objectCounts(items, layersList);
  const [rev, setRev] = useState(0);
  const [zoom, setZoom] = useState(1);
  const [cursor, setCursor] = useState({ x: 0, y: 0 });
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
    "tools" | "objects" | "ocr" | "translate" | "ai" | "export"
  >("tools");
  const [settingsOpen, setSettingsOpen] = useState(false);
  const [hotkeysOpen, setHotkeysOpen] = useState(false);
  const [editingText, setEditingText] = useState<TextItem | null>(null);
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
  const layersListRef = useRef<Layer[]>(layersList);
  const activeLayerRef = useRef<string>(activeLayerId);
  const guidesRef = useRef<Guide[]>(guides);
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

  itemsRef.current = items;
  selectionRef.current = selection;
  maskRef.current = maskPoints;
  historyRef.current = history;
  pagesRef.current = pages;
  providerRef.current = provider;
  agentRef.current = agentMode;
  docRef.current = doc;
  exportRef.current = exportSettings;
  textStyleRef.current = textStyle;
  brushRef.current = brush;
  selectedIdsRef.current = selectedIds;
  groupsRef.current = groups;
  layersListRef.current = layersList;
  activeLayerRef.current = activeLayerId;
  guidesRef.current = guides;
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

  const selectedItem = useMemo(() => {
    const id = selectedIds[selectedIds.length - 1];
    return items.find((item) => item.id === id) ?? null;
  }, [items, selectedIds]);

  const notify = useCallback((text: string) => setToast(text), []);
  const fps = useFps();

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
      const beforeLayers = layersListRef.current;
      const afterGroups = nextGroups ?? beforeGroups;
      const afterLayers = nextLayers ?? beforeLayers;
      pushHistory({
        type: "vector",
        before,
        after: next,
        beforeGroups,
        afterGroups,
        beforeLayers,
        afterLayers,
        label,
      });
      itemsRef.current = next;
      setItems(next);
      if (nextGroups) {
        groupsRef.current = nextGroups;
        setGroups(nextGroups);
      }
      if (nextLayers) {
        layersListRef.current = nextLayers;
        setLayersList(nextLayers);
      }
      setDirty(true);
    },
    [pushHistory]
  );

  const updateLayers = useCallback(
    (next: Layer[], label: string) => {
      const before = layersListRef.current;
      pushHistory({
        type: "vector",
        before: itemsRef.current,
        after: itemsRef.current,
        beforeGroups: groupsRef.current,
        afterGroups: groupsRef.current,
        beforeLayers: before,
        afterLayers: next,
        label,
      });
      layersListRef.current = next;
      setLayersList(next);
      setDirty(true);
    },
    [pushHistory]
  );

  const updateGuides = useCallback(
    (next: Guide[], label: string) => {
      pushHistory({
        type: "vector",
        before: itemsRef.current,
        after: itemsRef.current,
        beforeGroups: groupsRef.current,
        afterGroups: groupsRef.current,
        beforeLayers: layersListRef.current,
        afterLayers: layersListRef.current,
        beforeGuides: guidesRef.current,
        afterGuides: next,
        label,
      });
      guidesRef.current = next;
      setGuides(next);
      setDirty(true);
    },
    [pushHistory]
  );

  const activeLayer =
    layersList.find((layer) => layer.id === activeLayerId) ??
    layersList[layersList.length - 1];
  const activeLayerKind = activeLayer?.kind ?? "custom";

  const handleCreateLayer = useCallback(() => {
    const result = createLayer(layersListRef.current);
    updateLayers(result.layers, "Новый слой");
    setActiveLayerId(result.layer.id);
  }, [updateLayers]);

  const handleRenameLayer = useCallback(
    (id: string, name: string) => {
      updateLayers(renameLayer(layersListRef.current, id, name), "Переименование слоя");
    },
    [updateLayers]
  );

  const handleToggleLayerVisible = useCallback(
    (id: string) => {
      const layer = layersListRef.current.find((entry) => entry.id === id);
      if (!layer) return;
      updateLayers(
        setLayerVisible(layersListRef.current, id, !layer.visible),
        layer.visible ? "Скрыть слой" : "Показать слой"
      );
    },
    [updateLayers]
  );

  const handleToggleLayerLock = useCallback(
    (id: string) => {
      const layer = layersListRef.current.find((entry) => entry.id === id);
      if (!layer) return;
      updateLayers(
        setLayerLocked(layersListRef.current, id, !layer.locked),
        layer.locked ? "Разблокировать слой" : "Заблокировать слой"
      );
    },
    [updateLayers]
  );

  const handleMoveLayer = useCallback(
    (id: string, direction: -1 | 1) => {
      updateLayers(moveLayer(layersListRef.current, id, direction), "Порядок слоёв");
    },
    [updateLayers]
  );

  const handleReorderLayer = useCallback(
    (id: string, targetIndex: number) => {
      updateLayers(reorderLayer(layersListRef.current, id, targetIndex), "Порядок слоёв");
    },
    [updateLayers]
  );

  const handleDuplicateLayer = useCallback(
    (id: string) => {
      const result = duplicateLayer(layersListRef.current, itemsRef.current, id);
      if (!result) return;
      updateItems(result.items, "Дублирование слоя", undefined, result.layers);
      setActiveLayerId(result.layer.id);
    },
    [updateItems]
  );

  const handleDeleteLayer = useCallback(
    async (id: string) => {
      const layer = layersListRef.current.find((entry) => entry.id === id);
      if (!layer) return;
      const accepted = await confirmDialog(
        `Удалить слой «${layer.name}»? Объекты перейдут на другой слой.`,
        { title: "Удаление слоя", kind: "warning" }
      );
      if (!accepted) return;
      const result = deleteLayer(layersListRef.current, itemsRef.current, id);
      if (!result) {
        notify("Базовый слой удалить нельзя");
        return;
      }
      updateItems(result.items, "Удаление слоя", undefined, result.layers);
      if (activeLayerId === id) {
        setActiveLayerId(result.layers[result.layers.length - 1]?.id ?? "layer-text");
      }
    },
    [activeLayerId, notify, updateItems]
  );

  const moveSelectionToLayer = useCallback(
    (layerId: string) => {
      const ids = selectedIdsRef.current;
      if (!ids.length) {
        notify("Выделите объекты, чтобы перенести их на слой");
        return;
      }
      updateItems(moveItemsToLayer(itemsRef.current, ids, layerId), "Перенос на слой");
    },
    [notify, updateItems]
  );

  const addGuide = useCallback(
    (orientation: "vertical" | "horizontal") => {
      const position =
        orientation === "vertical" ? cursor.x : cursor.y;
      const next = [...guidesRef.current, createGuide(orientation, position)];
      updateGuides(next, "Добавлена направляющая");
    },
    [cursor.x, cursor.y, updateGuides]
  );

  const clearGuides = useCallback(() => {
    updateGuides([], "Удалены направляющие");
  }, [updateGuides]);

  const applyCrop = useCallback(async () => {
    if (!cropRect) return;
    const pageIndex = pages.findIndex(
      (page) => cropRect.y >= page.y && cropRect.y < page.y + page.height
    );
    const index = pageIndex >= 0 ? pageIndex : activePage;
    const page = pages[index];
    if (!page) {
      notify("Страница не найдена");
      return;
    }
    const x = Math.max(0, Math.round(cropRect.x));
    const y = Math.max(0, Math.round(cropRect.y - page.y));
    const width = Math.min(page.width - x, Math.round(cropRect.w));
    const height = Math.min(page.height - y, Math.round(cropRect.h));
    if (width < 8 || height < 8) {
      notify("Слишком маленькая область обрезки");
      return;
    }
    setBusy("Обрезаю страницу…");
    try {
      await api.cropPage(index, x, y, width, height);
      const infos = await api.pageInfos();
      setPages(infos);
      setActivePage(Math.min(index, Math.max(0, infos.length - 1)));
      const info = await api.documentInfo();
      docRef.current = info;
      setDoc(info);
      setRev(info.rev);
      pushHistory({ type: "raster", label: "Обрезка страницы" });
      setCropRect(null);
      setTool("select");
      setDirty(true);
      notify(`Страница ${index + 1} обрезана до ${width}×${height}`);
    } catch (error) {
      notify(String(error));
    } finally {
      setBusy(null);
    }
  }, [activePage, cropRect, notify, pages, pushHistory]);

  const refreshDocument = useCallback(async () => {
    const [info, infos] = await Promise.all([
      api.documentInfo(),
      api.pageInfos().catch(() => null),
    ]);
    docRef.current = info;
    setDoc(info);
    setRev(info.rev);
    if (infos) {
      pagesRef.current = infos;
      setPages(infos);
    }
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
          layersListRef.current = entry.beforeLayers;
          setLayersList(entry.beforeLayers);
        }
        if (entry.beforeGuides) {
          guidesRef.current = entry.beforeGuides;
          setGuides(entry.beforeGuides);
        }
        setSelectedIds([]);
      } else {
        await api.undoRaster();
        await refreshDocument();
      }
      const next = { entries: current.entries, index: current.index - 1 };
      historyRef.current = next;
      setHistory(next);
      setDirty(true);
    } catch (error) {
      notify(`Не удалось отменить действие: ${String(error)}`);
    }
  }, [notify, refreshDocument]);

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
          layersListRef.current = entry.afterLayers;
          setLayersList(entry.afterLayers);
        }
        if (entry.afterGuides) {
          guidesRef.current = entry.afterGuides;
          setGuides(entry.afterGuides);
        }
        setSelectedIds([]);
      } else {
        await api.redoRaster();
        await refreshDocument();
      }
      const next = { entries: current.entries, index: current.index + 1 };
      historyRef.current = next;
      setHistory(next);
      setDirty(true);
    } catch (error) {
      notify(`Не удалось повторить действие: ${String(error)}`);
    }
  }, [notify, refreshDocument]);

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

  const nudgeSelected = useCallback(
    (dx: number, dy: number) => {
      const ids = selectedIdsRef.current;
      if (!ids.length) return;
      const next = itemsRef.current.map((item) =>
        ids.includes(item.id) && item.locked !== true
          ? { ...item, x: item.x + dx, y: item.y + dy }
          : item
      );
      updateItems(next, "Перемещение стрелками");
    },
    [updateItems]
  );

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
      ocr_regions: ocrRegionsRef.current,
      translations: translationsRef.current,
      glossary: glossaryRef.current,
      versions: versionsRef.current,
      layers: layersListRef.current,
      activeLayerId: activeLayerRef.current,
      guides: guidesRef.current,
      page_infos: pagesRef.current,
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
        setImportErrors(info.errors ?? []);
        setImportWarnings(info.warnings ?? []);
        setItems([]);
        itemsRef.current = [];
        setLayersList(DEFAULT_LAYERS);
        setActiveLayerId("layer-text");
        setGuides([]);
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
      const loadedPages = await api.pageInfos().catch(() => [] as PageInfo[]);
      pagesRef.current = loadedPages;
      setPages(loadedPages);
      setActivePage(0);
      setImportErrors([]);
      setImportWarnings([]);
      setItems(info.items ?? []);
      itemsRef.current = info.items ?? [];
      const rawMeta = (info.meta ?? {}) as Record<string, unknown>;
      const loadedLayers = migrateLayers({
        layers: Array.isArray(rawMeta.layers) ? (rawMeta.layers as Layer[]) : undefined,
        layersState: (info.layers ?? rawMeta.layersState) as LayersState | undefined,
        activeLayerId: typeof rawMeta.activeLayerId === "string" ? rawMeta.activeLayerId : undefined,
      });
      setLayersList(loadedLayers);
      const restoredActive =
        typeof rawMeta.activeLayerId === "string" &&
        loadedLayers.some((layer) => layer.id === rawMeta.activeLayerId)
          ? (rawMeta.activeLayerId as string)
          : "layer-text";
      setActiveLayerId(restoredActive);
      setGuides(Array.isArray(rawMeta.guides) ? (rawMeta.guides as Guide[]) : []);
      const restoredItems = assignMissingLayers(info.items ?? [], loadedLayers).map((item) =>
        item.kind === "text"
          ? {
              ...item,
              letterSpacing: typeof item.letterSpacing === "number" ? item.letterSpacing : 0,
              direction:
                item.direction === "vertical"
                  ? ("vertical" as const)
                  : ("horizontal" as const),
            }
          : item
      );
      setItems(restoredItems);
      itemsRef.current = restoredItems;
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

  const saveProject = useCallback(async () => {
    if (!docRef.current) return;
    let path = projectPathRef.current;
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
          visibleItems(itemsRef.current, layersListRef.current)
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
  letterSpacing: 0,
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
  letterSpacing: 0,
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
  letterSpacing: 0,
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
    pasteClipboard,
    groupSelected,
    ungroupSelected,
    nudgeSelected,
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
    pasteClipboard,
    groupSelected,
    ungroupSelected,
    nudgeSelected,
    selectAll: () =>
      setSelectedIds(
        itemsRef.current
          .filter((item) => item.visible !== false && item.locked !== true)
          .map((item) => item.id)
      ),
  };

  useEffect(() => {
    const handler = (event: KeyboardEvent) => {
      const target = event.target as HTMLElement | null;
      if (
        target &&
        (target.tagName === "INPUT" ||
          target.tagName === "TEXTAREA" ||
          target.isContentEditable)
      ) {
        return;
      }
      const ctrl = event.ctrlKey || event.metaKey;
      const key = event.key.toLowerCase();
      if (ctrl && key === "o") {
        event.preventDefault();
        void actionsRef.current.openFolder();
        return;
      }
      if (ctrl && key === "s") {
        event.preventDefault();
        void actionsRef.current.saveProject();
        return;
      }
      if (ctrl && key === "e") {
        event.preventDefault();
        void actionsRef.current.runExport();
        return;
      }
      if (ctrl && key === "z") {
        event.preventDefault();
        void actionsRef.current.undo();
        return;
      }
      if (ctrl && (key === "y" || (event.shiftKey && key === "z"))) {
        event.preventDefault();
        void actionsRef.current.redo();
        return;
      }
      if (ctrl && key === "g" && event.shiftKey) {
        event.preventDefault();
        actionsRef.current.ungroupSelected();
        return;
      }
      if (ctrl && key === "g") {
        event.preventDefault();
        actionsRef.current.groupSelected();
        return;
      }
      if (ctrl && event.shiftKey && key === "d") {
        event.preventDefault();
        setSplitView((value) => !value);
        return;
      }
      if (ctrl && event.shiftKey && key === "l") {
        event.preventDefault();
        setTheme((value) => (value === "light" ? "dark" : "light"));
        return;
      }
      if (ctrl && key === "d") {
        event.preventDefault();
        actionsRef.current.duplicateSelected();
        return;
      }
      if (ctrl && key === "c") {
        event.preventDefault();
        actionsRef.current.copySelected();
        return;
      }
      if (ctrl && key === "v") {
        event.preventDefault();
        actionsRef.current.pasteClipboard();
        return;
      }
      if (ctrl && key === "a") {
        event.preventDefault();
        actionsRef.current.selectAll();
        return;
      }
      if (!ctrl && !event.altKey) {
        const move = nudgeDelta(event.key, event.shiftKey);
        if (move && selectedIdsRef.current.length) {
          event.preventDefault();
          actionsRef.current.nudgeSelected(move[0], move[1]);
          return;
        }
      }
      if (event.key === "Delete") {
        event.preventDefault();
        actionsRef.current.deleteSelected();
        return;
      }
      if (event.key === "Escape") {
        setSelection(null);
        setMaskPoints([]);
        return;
      }
      if (!ctrl && !event.altKey) {
        const next = toolForShortcut(key);
        if (next) setTool(next);
      }
    };
    window.addEventListener("keydown", handler);
    return () => window.removeEventListener("keydown", handler);
  }, []);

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
    void api.setDirty(dirty);
  }, [dirty]);

  useEffect(() => {
    saveSettings({
      version: 2,
      tool,
      brush,
      fillTolerance,
      textStyle,
      grid,
      panels: { rightTab, showPageStrip: true },
      theme,
    });
  }, [tool, brush, fillTolerance, textStyle, grid, rightTab, theme]);

  useEffect(() => {
    let dispose: (() => void) | undefined;
    listen("confirm-close", async () => {
      try {
        const accepted = await confirmDialog(
          "Есть несохранённые изменения. Закрыть без сохранения?",
          { title: "Зато Перевели Studio", kind: "warning" }
        );
        if (accepted) await api.closeApp();
      } catch (error) {
        console.error(error);
      }
    }).then((unlisten) => {
      dispose = unlisten;
    });
    return () => dispose?.();
  }, []);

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
      const recoveredPages = await api.pageInfos().catch(() => [] as PageInfo[]);
      pagesRef.current = recoveredPages;
      setPages(recoveredPages);
      setItems(info.items ?? []);
      itemsRef.current = info.items ?? [];
      const loadedMeta = (info.meta ?? {}) as Record<string, unknown>;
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

  const applyItemText = (text: string) => {
    if (!editingText) return;
    updateItems(
      itemsRef.current.map((entry) =>
        entry.id === editingText.id ? { ...(entry as TextItem), text } : entry
      ),
      "Изменение текста"
    );
    setEditingText(null);
  };

  return (
    <div className="flex h-full flex-col bg-ink text-body">
      <TopBar
        title={doc ? `${doc.title} · ${doc.width}×${doc.height} px` : "Откройте главу или проект"}
        dirty={dirty}
        hasDocument={!!doc}
        canUndo={history.index > 0}
        canRedo={history.index < history.entries.length}
        onOpenFolder={openFolder}
        onOpenProject={openProject}
        onSave={saveProject}
        onExport={() => void runExport()}
        onUndo={undo}
        onRedo={redo}
        onZoomIn={() => canvasRef.current?.zoomIn()}
        onZoomOut={() => canvasRef.current?.zoomOut()}
        onFit={() => canvasRef.current?.fitWidth()}
        onActual={() => canvasRef.current?.actualSize()}
        onSettings={() => setSettingsOpen(true)}
        onHelp={() => setHotkeysOpen(true)}
        splitView={splitView}
        onToggleSplit={() => setSplitView((value) => !value)}
        theme={theme}
        onToggleTheme={() =>
          setTheme((value) => (value === "light" ? "dark" : "light"))
        }
      />

      <div className="flex min-h-0 flex-1">
        <ToolRail tool={tool} setTool={setTool} color={brush.color} setColor={(color) => setBrush({ ...brush, color })} />

        {doc && pages.length > 0 && (
          <PageStrip
            pages={pages}
            activeIndex={activePage}
            onSelect={selectPage}
            recursive={recursiveImport}
            onRecursiveChange={setRecursiveImport}
            errors={importErrors}
            warnings={importWarnings}
          />
        )}

        <main className="relative flex min-w-0 flex-1 flex-col">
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
                onEditText={setEditingText}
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
                tool={tool}
                brush={brush}
                textStyle={textStyle}
                shapeStyle={shapeStyle}
                selection={selection}
                setSelection={setSelection}
                maskPoints={maskPoints}
                setMaskPoints={setMaskPoints}
                layers={layers}
                layersList={layersList}
                activeLayerId={activeLayerId}
                grid={grid}
                guides={guides}
                onMoveGuide={(id, position) =>
                  updateGuides(moveGuide(guidesRef.current, id, position), "Направляющая перемещена")
                }
                onRemoveGuide={(id) =>
                  updateGuides(removeGuide(guidesRef.current, id), "Направляющая удалена")
                }
                pages={pages}
                pageMaskColor={theme === "light" ? "#eef1f5" : "#0e1014"}
                cropRect={cropRect}
                onCropRectChange={setCropRect}
                fillTolerance={fillTolerance}
                onItemsChange={updateItems}
                onRasterChange={(label) => void afterRaster(label)}
                onTextEdit={setEditingText}
                onToolChange={setTool}
                onColorPicked={(color) => {
                  setBrush((previous) => ({ ...previous, color }));
                  notify(`Цвет: ${color.toUpperCase()}`);
                }}
                onZoomChange={setZoom}
                onCursorChange={(x, y) => setCursor({ x, y })}
                onSelectionChange={setSelection}
                onMessage={notify}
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
                    Склейка главы, очистка, векторные фигуры и текст, локальный ИИ-перевод
                    и умный экспорт для ReadManga.
                  </p>
                  <div className="mt-6 flex flex-col gap-2">
                    <button className="btn btn-primary h-11" onClick={openFolder}>
                      <FolderOpen size={18} /> Открыть папку с главой
                    </button>
                    <button className="btn h-11" onClick={openProject}>
                      <Download size={18} /> Открыть проект .zpproj
                    </button>
                    <button className="btn h-11" onClick={() => setSettingsOpen(true)}>
                      <Sparkles size={18} /> Настроить ИИ-провайдеров
                    </button>
                  </div>
                  <p className="mt-5 text-[11px] text-muted">
                    Поддерживаются JPG, JPEG, PNG, WEBP, GIF, BMP, TIFF и AVIF.
                    Формат определяется по содержимому файла. Натуральная сортировка:
                    1, 2, … 109. Повреждённые страницы пропускаются с отчётом.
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

          <footer className="flex h-8 shrink-0 items-center gap-4 border-t border-line bg-surface px-3 text-[11px] text-muted">
            <span>
              Лента: {doc ? `${doc.width}×${doc.height} px` : "—"}
              {doc ? ` · ${doc.pages} файлов` : ""}
            </span>
            <span>Масштаб: {Math.round(zoom * 100)}%</span>
            <span>
              x: {cursor.x}, y: {cursor.y}
            </span>
            <span>Инструмент: {TOOL_LABELS[tool]}</span>
            <span title="Кадры в секунду веб-интерфейса">FPS: {fps}</span>
            <span className="ml-auto">
              ИИ: {provider.name} · {provider.model || "модель не выбрана"}
            </span>
          </footer>
        </main>

        <aside className="flex w-[380px] shrink-0 flex-col border-l border-line bg-surface">
          <div className="border-b border-line px-3 py-2">
            <div className="mb-1.5 flex items-center gap-2">
              <div className="panel-title">Слои</div>
              <button className="btn h-6 px-1.5 text-[10px]" onClick={saveVersion} title="Сохранить снимок версии перевода">
                + Версия
              </button>
              {versions.length > 0 && (
                <select
                  className="ml-auto h-6 max-w-[120px] rounded border border-line bg-field px-1 text-[10px] text-body"
                  value=""
                  onChange={(event) => {
                    if (event.target.value) deleteVersion(event.target.value);
                  }}
                  title="Удалить версию"
                >
                  <option value="">Удалить версию…</option>
                  {versions.map((version) => (
                    <option key={version.id} value={version.id}>
                      {version.name}
                    </option>
                  ))}
                </select>
              )}
            </div>
            <LayersPanel
              layers={layersList}
              activeLayerId={activeLayerId}
              counts={layerCounts}
              onSelect={setActiveLayerId}
              onToggleVisible={handleToggleLayerVisible}
              onToggleLock={handleToggleLayerLock}
              onRename={handleRenameLayer}
              onReorder={handleReorderLayer}
              onMove={handleMoveLayer}
              onCreate={handleCreateLayer}
              onDuplicate={handleDuplicateLayer}
              onDelete={(id) => void handleDeleteLayer(id)}
            />
            <div className="flex items-center gap-1 px-2 pb-1 text-[10px] text-muted">
              <span>Активный:</span>
              <span className="truncate text-body">{activeLayer?.name ?? "—"}</span>
            </div>
            {selectedIds.length > 0 && (
              <div className="px-2 pb-1">
                <select
                  className="w-full rounded border border-line bg-field px-1 py-0.5 text-[10px] text-body"
                  value=""
                  onChange={(event) => {
                    if (event.target.value) moveSelectionToLayer(event.target.value);
                  }}
                  title="Перенести выбранные объекты на слой"
                >
                  <option value="">Перенести в слой…</option>
                  {layersList
                    .filter((layer) => layer.kind !== "image" && layer.kind !== "raster")
                    .map((layer) => (
                      <option key={layer.id} value={layer.id}>
                        {layer.name}
                      </option>
                    ))}
                </select>
              </div>
            )}
          </div>

          <div className="flex border-b border-line">
            {(
              [
                ["tools", "Инстр.", Wrench],
                ["objects", "Объекты", Wrench],
                ["ocr", "OCR", Wrench],
                ["translate", "Перевод", Sparkles],
                ["ai", "ИИ", Sparkles],
                ["export", "Экспорт", Download],
              ] as const
            ).map(([key, label, Icon]) => (
              <button
                key={key}
                className={`flex flex-1 items-center justify-center gap-1 px-1 py-2 text-[10px] transition ${
                  rightTab === key
                    ? "border-b-2 border-accent text-body"
                    : "text-muted hover:text-body"
                }`}
                onClick={() => setRightTab(key)}
                title={label}
              >
                <Icon size={13} />
                {label}
              </button>
            ))}
          </div>

          <div className="min-h-0 flex-1 overflow-hidden">
            {rightTab === "objects" ? (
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
            ) : rightTab === "ocr" ? (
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
            ) : rightTab === "translate" ? (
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
            ) : rightTab === "ai" ? (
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
            ) : (
              <div className="h-full overflow-y-auto">
                {rightTab === "tools" ? (
                  <ToolsPanel
                    tool={tool}
                    setTool={setTool}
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
                    onCreateText={() => setTool("text")}
                    onResetClean={resetClean}
                    busy={!!busy}
                    grid={grid}
                    setGrid={setGrid}
                    guides={guides}
                    onAddGuide={addGuide}
                    onClearGuides={clearGuides}
                    cropRect={cropRect}
                    onApplyCrop={() => void applyCrop()}
                    onCancelCrop={() => setCropRect(null)}
                    fillTolerance={fillTolerance}
                    setFillTolerance={setFillTolerance}
                  />
                ) : (
                  <ExportPanel
                    settings={exportSettings}
                    setSettings={setExportSettings}
                    onChooseDirectory={chooseExportDirectory}
                    onExport={() => void runExport()}
                    busy={!!busy}
                    pageCount={pages.length}
                    activePage={activePage}
                  />
                )}
              </div>
            )}
          </div>
        </aside>
      </div>

      {editingText && (
        <TextEditModal
          item={editingText}
          onSave={applyItemText}
          onClose={() => setEditingText(null)}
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
