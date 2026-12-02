import { Download, FolderOpen, Loader2 } from "lucide-react";

export interface ExportSettings {
  directory: string;
  maxHeight: number;
  quality: number;
  zip: boolean;
}

interface Props {
  settings: ExportSettings;
  setSettings: (settings: ExportSettings) => void;
  onChooseDirectory: () => void;
  onExport: () => void;
  busy: boolean;
}

export default function ExportPanel({
  settings,
  setSettings,
  onChooseDirectory,
  onExport,
  busy,
}: Props) {
  return (
    <div className="space-y-3 p-3">
      <section className="space-y-3 rounded-xl border border-line bg-panel/70 p-3">
        <div className="flex items-center gap-2 text-slate-200">
          <Download size={15} className="text-accent" />
          <span className="text-xs font-semibold uppercase tracking-widest">
            Экспорт для ReadManga
          </span>
        </div>
        <p className="text-[11px] leading-relaxed text-muted">
          Лента нарезается по однотонным горизонтальным пробелам между кадрами, чтобы не
          разрезать лица и реплики. Файлы нумеруются как 001.jpg, 002.jpg, … и при
          необходимости упаковываются в ZIP.
        </p>

        <label className="block space-y-1">
          <span className="label">Папка экспорта</span>
          <div className="flex gap-2">
            <input
              className="field"
              value={settings.directory}
              onChange={(event) =>
                setSettings({ ...settings, directory: event.target.value })
              }
              placeholder="Выберите папку…"
            />
            <button className="btn" onClick={onChooseDirectory} title="Выбрать папку">
              <FolderOpen size={15} />
            </button>
          </div>
        </label>

        <div className="grid grid-cols-2 gap-2">
          <label className="block space-y-1">
            <span className="label">Макс. высота, px</span>
            <input
              type="number"
              min={800}
              max={12000}
              step={100}
              className="field"
              value={settings.maxHeight}
              onChange={(event) =>
                setSettings({ ...settings, maxHeight: Number(event.target.value) })
              }
            />
          </label>
          <label className="block space-y-1">
            <span className="label">Качество JPEG</span>
            <input
              type="number"
              min={50}
              max={100}
              className="field"
              value={settings.quality}
              onChange={(event) =>
                setSettings({ ...settings, quality: Number(event.target.value) })
              }
            />
          </label>
        </div>

        <label className="flex items-center gap-2 text-xs text-slate-300">
          <input
            type="checkbox"
            checked={settings.zip}
            onChange={(event) => setSettings({ ...settings, zip: event.target.checked })}
            className="accent-[#7c9cff]"
          />
          Упаковать готовые страницы в .zip
        </label>

        <button className="btn btn-primary w-full" onClick={onExport} disabled={busy}>
          {busy ? <Loader2 size={16} className="animate-spin" /> : <Download size={16} />}
          Экспортировать главу
        </button>

        <div className="rounded-lg border border-line bg-[#11141b] p-3 text-[11px] text-muted">
          <div className="font-medium text-slate-300">Как работает нарезка</div>
          <div>
            Для каждой строки считается дисперсия яркости. Разрез ставится в середину
            длинного однотонного промежутка, поэтому кадры, лица и реплики остаются целыми.
          </div>
        </div>
      </section>
    </div>
  );
}
