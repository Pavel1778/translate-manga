import { useCallback, useEffect, useMemo, useRef, useState } from "react";
import { open as openDialog, save as saveDialog } from "@tauri-apps/plugin-dialog";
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
import * as api from "./lib/api";
import { checkForUpdates } from "./lib/updater";
import {
  TOOL_LABELS,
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
  const [activePage, setActivePage] = useState(0);
  const [recursiveImport, setRecursiveImport] = useState(false);
  const [importErrors, setImportErrors] = useState<string[]>([]);
  const [importWarnings, setImportWarnings] = useState<string[]>([]);
  const [items, setItems] = useState<Item[]>([]);
  const [tool, setTool] = useState<Tool>("select");
  const [brush, setBrush] = useState<BrushSettings>({
    size: 28,
    hardness: 0.75,
    opacity: 1,
    color: "#ffffff",
    stampSize: 60,
    inpaintRadius: 5,
    inpaintMethod: "telea",
    smartMask: true,
  });
  const [textStyle, setTextStyle] = useState<TextStyle>(DEFAULT_TEXT_STYLE);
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
  const [cursor, setCursor] = useState({ x: 0, y: 0 });
  const [history, setHistory] = useState<HistoryState>({ entries: [], index: 0 });
  const [selectedId, setSelectedId] = useState<string | null>(null);
  const [projectPath, setProjectPath] = useState<string | null>(null);
  const [meta, setMeta] = useState<Record<string, unknown>>({});
  const [dirty, setDirty] = useState(false);
  const [busy, setBusy] = useState<string | null>(null);
  const [toast, setToast] = useState<string | null>(null);
  const [rightTab, setRightTab] = useState<"tools" | "ai" | "export">("tools");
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
    zip: true,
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
  const selectedIdRef = useRef(selectedId);
  const projectPathRef = useRef(projectPath);
  const lastTranslationRef = useRef(lastTranslation);
  const lastTranslationRectRef = useRef(lastTranslationRect);
  const messagesRef = useRef(messages);
  const layersRef = useRef(layers);
  const metaRef = useRef(meta);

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
  selectedIdRef.current = selectedId;
  projectPathRef.current = projectPath;
  lastTranslationRef.current = lastTranslation;
  lastTranslationRectRef.current = lastTranslationRect;
  messagesRef.current = messages;
  layersRef.current = layers;
  metaRef.current = meta;

  const selectedItem = useMemo(
    () => items.find((item) => item.id === selectedId) ?? null,
    [items, selectedId]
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
    api
      .startupPath()
      .then((path) => {
        if (path) void openChapterAt(path);
      })
      .catch(() => undefined);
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
    (next: Item[], label: string) => {
      const before = itemsRef.current;
      pushHistory({ type: "vector", before, after: next, label });
      itemsRef.current = next;
      setItems(next);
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

  const undo = useCallback(async () => {
    const current = historyRef.current;
    if (current.index === 0) return;
    const entry = current.entries[current.index - 1];
    try {
      if (entry.type === "vector") {
        itemsRef.current = entry.before;
        setItems(entry.before);
        setSelectedId(null);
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
        setSelectedId(null);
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

  const deleteSelected = useCallback(() => {
    const id = selectedIdRef.current;
    if (!id) {
      notify("Выделите текст или фигуру на холсте");
      return;
    }
    updateItems(
      itemsRef.current.filter((item) => item.id !== id),
      "Удаление объекта"
    );
    setSelectedId(null);
  }, [notify, updateItems]);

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
        setLayers({ original: true, clean: true, shapes: true, text: true });
        setHistory({ entries: [], index: 0 });
        historyRef.current = { entries: [], index: 0 };
        setProjectPath(null);
        setMeta({ title: info.title, chapter_dir: path });
        setDirty(false);
        setSelection(null);
        setMaskPoints([]);
        setRev(0);
        setSelectedId(null);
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
      setItems(info.items ?? []);
      itemsRef.current = info.items ?? [];
      const loadedLayers = info.layers ?? ({} as Partial<LayersState>);
      setLayers({
        original: loadedLayers.original ?? true,
        clean: loadedLayers.clean ?? true,
        shapes: loadedLayers.shapes ?? true,
        text: loadedLayers.text ?? true,
      });
      setMeta(info.meta ?? {});
      setProjectPath(info.path);
      setHistory({ entries: [], index: 0 });
      historyRef.current = { entries: [], index: 0 };
      setRev(info.rev);
      setDirty(false);
      setSelection(null);
      setMaskPoints([]);
      setSelectedId(null);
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
        metaRef.current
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
  }, [notify]);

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
    async (overrides?: { maxHeight?: number; zip?: boolean }) => {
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
      setBusy("Рендерю и нарезаю главу…");
      try {
        const result = await api.exportChapter(
          directory,
          maxHeight,
          exportRef.current.quality,
          zip,
          itemsRef.current,
          sanitizeName(docRef.current.title)
        );
        setExportResult(result);
        notify(`Экспорт готов: ${result.pages} страниц`);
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
    const item = itemsRef.current.find((entry) => entry.id === selectedIdRef.current);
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
    const item = itemsRef.current.find((entry) => entry.id === selectedIdRef.current);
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
      const item = itemsRef.current.find((entry) => entry.id === selectedIdRef.current);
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
      setSelectedId(item.id);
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
  });
  actionsRef.current = {
    openFolder,
    openProject,
    saveProject,
    runExport,
    undo,
    redo,
    deleteSelected,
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
        const map: Record<string, Tool> = {
          v: "select",
          i: "pipette",
          b: "brush",
          s: "stamp",
          e: "inpaint",
          r: "rect",
          t: "text",
          "1": "shape-rect",
          "2": "shape-round",
          "3": "shape-ellipse",
          "4": "line",
        };
        const next = map[key];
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
        .autosaveProject(itemsRef.current, layersRef.current, metaRef.current)
        .then((path) => notify(`Автосохранение: ${path}`))
        .catch((error) => console.error("Автосохранение не удалось", error));
    }, 3 * 60 * 1000);
    return () => clearInterval(timer);
  }, [dirty, notify]);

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
    <div className="flex h-full flex-col bg-ink text-slate-100">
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
            {doc ? (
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
                selectedId={selectedId}
                setSelectedId={setSelectedId}
              />
            ) : (
              <div className="flex h-full items-center justify-center p-8">
                <div className="w-full max-w-xl rounded-2xl border border-line bg-panel/80 p-8 text-center shadow-2xl">
                  <div className="mx-auto mb-4 flex h-16 w-16 items-center justify-center rounded-2xl bg-gradient-to-br from-[#5f86f7] via-[#7c5cff] to-[#ff6b9d] text-xl font-bold text-white">
                    ЗП
                  </div>
                  <h1 className="text-2xl font-semibold text-white">Зато Перевели Studio</h1>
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
                <div className="flex items-center gap-3 rounded-xl border border-line bg-panel px-4 py-3 text-sm text-slate-200 shadow-2xl">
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
            <span className="ml-auto">
              ИИ: {provider.name} · {provider.model || "модель не выбрана"}
            </span>
          </footer>
        </main>

        <aside className="flex w-[380px] shrink-0 flex-col border-l border-line bg-surface">
          <div className="border-b border-line px-3 py-2">
            <div className="panel-title mb-1.5">Слои</div>
            <div className="grid grid-cols-2 gap-1 text-[11px] text-slate-300">
              {(
                [
                  ["original", "Оригинал"],
                  ["clean", "Клин"],
                  ["shapes", "Фигуры"],
                  ["text", "Текст"],
                ] as Array<[keyof LayersState, string]>
              ).map(([key, label]) => (
                <label key={key} className="flex items-center gap-1.5">
                  <input
                    type="checkbox"
                    checked={layers[key]}
                    onChange={(event) =>
                      setLayers({ ...layers, [key]: event.target.checked })
                    }
                    className="accent-[#7c9cff]"
                  />
                  {label}
                </label>
              ))}
            </div>
          </div>

          <div className="flex border-b border-line">
            {(
              [
                ["tools", "Инструменты", Wrench],
                ["ai", "ИИ-ассистент", Sparkles],
                ["export", "Экспорт", Download],
              ] as const
            ).map(([key, label, Icon]) => (
              <button
                key={key}
                className={`flex flex-1 items-center justify-center gap-1.5 px-2 py-2 text-[11px] transition ${
                  rightTab === key
                    ? "border-b-2 border-accent text-white"
                    : "text-muted hover:text-slate-200"
                }`}
                onClick={() => setRightTab(key)}
              >
                <Icon size={14} />
                {label}
              </button>
            ))}
          </div>

          <div className="min-h-0 flex-1 overflow-hidden">
            {rightTab === "ai" ? (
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
                  />
                ) : (
                  <ExportPanel
                    settings={exportSettings}
                    setSettings={setExportSettings}
                    onChooseDirectory={chooseExportDirectory}
                    onExport={() => void runExport()}
                    busy={!!busy}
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

      {toast && (
        <div className="pointer-events-none fixed bottom-14 left-1/2 z-[60] -translate-x-1/2 rounded-xl border border-line bg-panel px-4 py-2 text-xs text-slate-100 shadow-2xl">
          {toast}
        </div>
      )}
    </div>
  );
}
