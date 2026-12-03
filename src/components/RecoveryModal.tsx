import { AlertTriangle, RotateCcw, Trash2 } from "lucide-react";
import type { RecoveryInfo } from "../types";

interface Props {
  info: RecoveryInfo;
  onRestore: () => void;
  onDiscard: () => void;
  onClose: () => void;
}

const formatDate = (value: number | null) => {
  if (!value) return "неизвестно";
  try {
    return new Date(value * 1000).toLocaleString("ru-RU");
  } catch {
    return "неизвестно";
  }
};

export default function RecoveryModal({ info, onRestore, onDiscard, onClose }: Props) {
  return (
    <div className="fixed inset-0 z-50 flex items-center justify-center bg-black/60 p-4">
      <div className="w-full max-w-md rounded-2xl border border-line bg-panel p-5 shadow-2xl">
        <div className="mb-3 flex items-center gap-2 text-amber-400">
          <AlertTriangle size={20} />
          <h2 className="text-base font-semibold text-body">Найдено автосохранение</h2>
        </div>
        <p className="text-xs text-muted">
          Предыдущая сессия завершилась некорректно. Можно восстановить последнее
          автосохранение. Исходный проект не будет изменён до явного сохранения.
        </p>
        <dl className="mt-3 space-y-1 rounded-lg border border-line bg-panel2/50 p-2 text-[11px]">
          <div className="flex justify-between gap-2">
            <dt className="text-muted">Автосохранение</dt>
            <dd className="max-w-[240px] truncate text-body" title={info.autosavePath ?? ""}>
              {info.autosavePath ?? "—"}
            </dd>
          </div>
          <div className="flex justify-between gap-2">
            <dt className="text-muted">Проект</dt>
            <dd className="max-w-[240px] truncate text-body" title={info.projectPath ?? ""}>
              {info.projectPath ?? "не связан"}
            </dd>
          </div>
          <div className="flex justify-between gap-2">
            <dt className="text-muted">Сохранено</dt>
            <dd className="text-body">{formatDate(info.savedAt)}</dd>
          </div>
          <div className="flex justify-between gap-2">
            <dt className="text-muted">Размер</dt>
            <dd className="text-body">
              {info.width && info.height ? `${info.width}×${info.height}` : "—"}
            </dd>
          </div>
          <div className="flex justify-between gap-2">
            <dt className="text-muted">Целостность</dt>
            <dd className={info.valid ? "text-emerald-400" : "text-rose-400"}>
              {info.valid ? "проверено" : info.reason ?? "повреждено"}
            </dd>
          </div>
        </dl>
        <div className="mt-4 flex justify-end gap-2">
          <button className="btn" onClick={onClose}>
            Позже
          </button>
          <button className="btn" onClick={onDiscard}>
            <Trash2 size={14} /> Удалить
          </button>
          <button className="btn btn-primary" onClick={onRestore} disabled={!info.valid}>
            <RotateCcw size={14} /> Восстановить
          </button>
        </div>
      </div>
    </div>
  );
}
