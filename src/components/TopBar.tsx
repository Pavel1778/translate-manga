import {
  CircleHelp,
  Download,
  FileArchive,
  FolderOpen,
  Maximize,
  Moon,
  Redo2,
  Save,
  Scan,
  Settings,
  SplitSquareHorizontal,
  Sun,
  Undo2,
  ZoomIn,
  ZoomOut,
} from "lucide-react";

interface Props {
  title: string;
  dirty: boolean;
  hasDocument: boolean;
  canUndo: boolean;
  canRedo: boolean;
  onOpenFolder: () => void;
  onOpenProject: () => void;
  onSave: () => void;
  onExport: () => void;
  onUndo: () => void;
  onRedo: () => void;
  onZoomIn: () => void;
  onZoomOut: () => void;
  onFit: () => void;
  onActual: () => void;
  onSettings: () => void;
  onHelp: () => void;
  splitView: boolean;
  onToggleSplit: () => void;
  theme: "dark" | "light" | "system";
  onToggleTheme: () => void;
}

export default function TopBar({
  title,
  dirty,
  hasDocument,
  canUndo,
  canRedo,
  onOpenFolder,
  onOpenProject,
  onSave,
  onExport,
  onUndo,
  onRedo,
  onZoomIn,
  onZoomOut,
  onFit,
  onActual,
  onSettings,
  onHelp,
  splitView,
  onToggleSplit,
  theme,
  onToggleTheme,
}: Props) {
  return (
    <header className="flex h-14 shrink-0 items-center gap-3 border-b border-line bg-surface px-3">
      <div className="flex items-center gap-2.5 pr-2">
        <div className="flex h-9 w-9 items-center justify-center rounded-xl bg-gradient-to-br from-[#5f86f7] via-[#7c5cff] to-[#ff6b9d] text-sm font-bold text-white shadow-lg shadow-accent/20">
          ЗП
        </div>
        <div className="leading-tight">
          <div className="text-sm font-semibold text-body">Зато Перевели Studio</div>
          <div className="max-w-[320px] truncate text-[11px] text-muted">
            {title}
            {dirty ? " •" : ""}
          </div>
        </div>
      </div>

      <div className="h-6 w-px bg-line" />

      <div className="flex items-center gap-1">
        <button className="btn" onClick={onOpenFolder} title="Открыть папку с главой (Ctrl+O)">
          <FolderOpen size={16} /> Глава
        </button>
        <button className="btn" onClick={onOpenProject} title="Открыть проект .zpproj">
          <FileArchive size={16} /> Проект
        </button>
        <button
          className="btn"
          onClick={onSave}
          disabled={!hasDocument}
          title="Сохранить проект (Ctrl+S)"
        >
          <Save size={16} /> Сохранить
        </button>
        <button
          className="btn btn-primary"
          onClick={onExport}
          disabled={!hasDocument}
          title="Экспортировать главу (Ctrl+E)"
        >
          <Download size={16} /> Экспорт
        </button>
      </div>

      <div className="h-6 w-px bg-line" />

      <div className="flex items-center gap-1">
        <button
          className="icon-btn"
          onClick={onUndo}
          disabled={!canUndo}
          title="Отменить (Ctrl+Z)"
        >
          <Undo2 size={17} />
        </button>
        <button
          className="icon-btn"
          onClick={onRedo}
          disabled={!canRedo}
          title="Повторить (Ctrl+Y)"
        >
          <Redo2 size={17} />
        </button>
      </div>

      <div className="h-6 w-px bg-line" />

      <div className="flex items-center gap-1">
        <button className="icon-btn" onClick={onZoomOut} title="Отдалить (Ctrl+-)">
          <ZoomOut size={17} />
        </button>
        <button className="icon-btn" onClick={onZoomIn} title="Приблизить (Ctrl++)">
          <ZoomIn size={17} />
        </button>
        <button className="icon-btn" onClick={onFit} title="Вписать по ширине (Ctrl+0)">
          <Scan size={17} />
        </button>
        <button className="icon-btn" onClick={onActual} title="Реальный размер (Ctrl+1)">
          <Maximize size={17} />
        </button>
      </div>

      <div className="ml-auto flex items-center gap-1">
        <button
          className={`icon-btn ${splitView ? "icon-btn-active" : ""}`}
          onClick={onToggleSplit}
          disabled={!hasDocument}
          title="Split View: оригинал и результат"
        >
          <SplitSquareHorizontal size={17} />
        </button>
        <button
          className="icon-btn"
          onClick={onToggleTheme}
          title={theme === "light" ? "Тёмная тема" : "Светлая тема"}
        >
          {theme === "light" ? <Moon size={17} /> : <Sun size={17} />}
        </button>
        <button className="icon-btn" onClick={onSettings} title="Настройки ИИ">
          <Settings size={17} />
        </button>
        <button className="icon-btn" onClick={onHelp} title="Горячие клавиши (F1)">
          <CircleHelp size={17} />
        </button>
      </div>
    </header>
  );
}
