import {
  Columns2,
  FileImage,
  Languages,
  Monitor,
  Pencil,
  Plus,
  RotateCcw,
  Save,
  Trash2,
  X,
} from "lucide-react";
import type {
  ViewerKind,
  WindowDescriptor,
  WindowKind,
  Workspace,
} from "../../lib/windowModel";

interface Props {
  windows: WindowDescriptor[];
  activeWindowId: string;
  workspaces: Workspace[];
  activeWorkspaceId: string | null;
  onClose: () => void;
  onFocus: (id: string) => void;
  onCloseWindow: (id: string) => void;
  onCloseAll: () => void;
  onOpenWindow: (kind: ViewerKind) => void;
  onSaveWorkspace: () => void;
  onRestoreWorkspace: (id: string) => void;
  onRenameWorkspace: (id: string) => void;
  onDeleteWorkspace: (id: string) => void;
}

const kindIcon = (kind: WindowKind) => {
  if (kind === "original") return <FileImage size={14} />;
  if (kind === "translation") return <Languages size={14} />;
  if (kind === "compare") return <Columns2 size={14} />;
  return <Monitor size={14} />;
};

export default function WindowsPanel({
  windows,
  activeWindowId,
  workspaces,
  activeWorkspaceId,
  onClose,
  onFocus,
  onCloseWindow,
  onCloseAll,
  onOpenWindow,
  onSaveWorkspace,
  onRestoreWorkspace,
  onRenameWorkspace,
  onDeleteWorkspace,
}: Props) {
  return (
    <div
      className="fixed inset-0 z-50 flex items-center justify-center bg-black/60 p-6 backdrop-blur-sm"
      onMouseDown={(event) => {
        if (event.target === event.currentTarget) onClose();
      }}
    >
      <div className="flex max-h-[85vh] w-full max-w-3xl flex-col overflow-hidden rounded-2xl border border-line bg-panel shadow-2xl">
        <div className="flex items-center justify-between border-b border-line px-4 py-3">
          <div className="text-sm font-semibold text-body">Окна и рабочие пространства</div>
          <button className="icon-btn h-8 w-8" title="Закрыть" onClick={onClose}>
            <X size={16} />
          </button>
        </div>

        <div className="min-h-0 flex-1 space-y-5 overflow-y-auto p-4 text-xs">
          <section className="space-y-2">
            <div className="flex items-center justify-between">
              <div className="panel-title">Открытые окна</div>
              <div className="flex items-center gap-1">
                <button className="btn h-7" onClick={() => onOpenWindow("original")}>
                  <FileImage size={12} /> Оригинал
                </button>
                <button className="btn h-7" onClick={() => onOpenWindow("translation")}>
                  <Languages size={12} /> Перевод
                </button>
                <button className="btn h-7" onClick={() => onOpenWindow("compare")}>
                  <Columns2 size={12} /> Сравнение
                </button>
                <button className="btn h-7" onClick={() => onOpenWindow("page")}>
                  <Plus size={12} /> Страница
                </button>
              </div>
            </div>

            <div className="space-y-1">
              <div
                className={`flex items-center gap-2 rounded-lg border px-2.5 py-2 ${
                  activeWindowId === "main"
                    ? "border-accent bg-accent/10"
                    : "border-line bg-panel2/40"
                }`}
              >
                <Monitor size={14} className="text-accent" />
                <button className="min-w-0 flex-1 truncate text-left" onClick={() => onFocus("main")}>
                  Основное окно — Редактор
                </button>
                <span className="rounded border border-line px-1.5 py-0.5 text-[10px] text-muted">
                  активно
                </span>
              </div>

              {windows.length === 0 && (
                <div className="rounded-lg border border-dashed border-line px-3 py-3 text-center text-muted">
                  Дополнительных окон нет. Откройте оригинал, перевод или сравнение.
                </div>
              )}

              {windows.map((window) => (
                <div
                  key={window.id}
                  className={`flex items-center gap-2 rounded-lg border px-2.5 py-2 ${
                    activeWindowId === window.id
                      ? "border-accent bg-accent/10"
                      : "border-line bg-panel2/40"
                  }`}
                >
                  <span className="text-accent">{kindIcon(window.kind)}</span>
                  <button
                    className="min-w-0 flex-1 truncate text-left"
                    title={window.title}
                    onClick={() => onFocus(window.id)}
                  >
                    {window.title}
                  </button>
                  <span className="text-[10px] text-muted">
                    {window.width}×{window.height}
                  </span>
                  <button
                    className="icon-btn h-7 w-7"
                    title="Закрыть окно"
                    onClick={() => onCloseWindow(window.id)}
                  >
                    <X size={13} />
                  </button>
                </div>
              ))}
            </div>

            {windows.length > 0 && (
              <button className="btn h-7" onClick={onCloseAll}>
                Закрыть все дополнительные окна
              </button>
            )}
          </section>

          <section className="space-y-2">
            <div className="flex items-center justify-between">
              <div className="panel-title">Рабочие пространства</div>
              <button className="btn h-7" onClick={onSaveWorkspace}>
                <Save size={12} /> Сохранить текущее
              </button>
            </div>

            {workspaces.length === 0 && (
              <div className="rounded-lg border border-dashed border-line px-3 py-3 text-center text-muted">
                Нет сохранённых рабочих пространств.
              </div>
            )}

            <div className="space-y-1">
              {workspaces.map((workspace) => (
                <div
                  key={workspace.id}
                  className={`flex items-center gap-2 rounded-lg border px-2.5 py-2 ${
                    activeWorkspaceId === workspace.id
                      ? "border-accent bg-accent/10"
                      : "border-line bg-panel2/40"
                  }`}
                >
                  <div className="min-w-0 flex-1">
                    <div className="truncate font-medium text-body">{workspace.name}</div>
                    <div className="truncate text-[10px] text-muted">
                      {workspace.documentTitle || "без документа"} · окон: {workspace.windows.length}
                      {workspace.view.splitLayout === "vertical" ? " · сверху/снизу" : " · рядом"}
                    </div>
                  </div>
                  <button
                    className="btn h-7"
                    title="Восстановить рабочее пространство"
                    onClick={() => onRestoreWorkspace(workspace.id)}
                  >
                    <RotateCcw size={12} /> Открыть
                  </button>
                  <button
                    className="icon-btn h-7 w-7"
                    title="Переименовать"
                    onClick={() => onRenameWorkspace(workspace.id)}
                  >
                    <Pencil size={12} />
                  </button>
                  <button
                    className="icon-btn h-7 w-7"
                    title="Удалить"
                    onClick={() => onDeleteWorkspace(workspace.id)}
                  >
                    <Trash2 size={12} />
                  </button>
                </div>
              ))}
            </div>
          </section>
        </div>
      </div>
    </div>
  );
}
