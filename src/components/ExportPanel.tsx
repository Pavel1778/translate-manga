import { Download, FolderOpen, Loader2 } from "lucide-react";

export type ExportFormat =
  | "jpg-parts"
  | "jpg-long"
  | "png"
  | "zip"
  | "cbz"
  | "mobile"
  | "folder"
  | "psd"
  | "webp"
  | "pdf";

export interface ExportSettings {
  directory: string;
  maxHeight: number;
  quality: number;
  zip: boolean;
  format: ExportFormat;
  scale: number;
  scope: "chapter" | "pages" | "page" | "range";
  pageFrom: number;
  pageTo: number;
}

export const EXPORT_FORMATS: Array<[ExportFormat, string]> = [
  ["jpg-parts", "JPEG, части"],
  ["jpg-long", "JPEG, одна длинная"],
  ["png", "PNG, части"],
  ["zip", "JPEG + ZIP"],
  ["cbz", "CBZ"],
  ["mobile", "Мобильная версия"],
  ["folder", "Только папка"],
  ["psd", "PSD со слоями"],
  ["webp", "WebP (lossless)"],
  ["pdf", "PDF"],
];

interface Props {
  settings: ExportSettings;
  setSettings: (settings: ExportSettings) => void;
  onChooseDirectory: () => void;
  onExport: () => void;
  onCancel?: () => void;
  busy: boolean;
  pageCount: number;
  activePage: number;
}

export default function ExportPanel({
  settings,
  setSettings,
  onChooseDirectory,
  onExport,
  onCancel,
  busy,
  pageCount,
  activePage,
}: Props) {
  return (
    <div className="space-y-3 p-3">
      <section className="space-y-3 rounded-xl border border-line bg-panel/70 p-3">
        <div className="flex items-center gap-2 text-body">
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

        <label className="block space-y-1">
          <span className="label">Область экспорта</span>
          <select
            className="field"
            value={settings.scope}
            onChange={(event) =>
              setSettings({
                ...settings,
                scope: event.target.value as
                  | "chapter"
                  | "pages"
                  | "page"
                  | "range",
              })
            }
          >
            <option value="chapter">Вся глава лентой ({pageCount || "—"} стр.)</option>
            <option value="pages" disabled={pageCount === 0}>
              Глава по страницам ({pageCount || "—"} файлов)
            </option>
            <option value="page" disabled={pageCount === 0}>
              Текущая страница ({activePage + 1})
            </option>
            <option value="range" disabled={pageCount === 0}>
              Диапазон страниц
            </option>
          </select>
        </label>

        {settings.scope === "range" && (
          <div className="grid grid-cols-2 gap-2">
            <label className="block space-y-1">
              <span className="label">С страницы</span>
              <input
                type="number"
                min={1}
                max={Math.max(1, pageCount)}
                className="field"
                value={settings.pageFrom}
                onChange={(event) => {
                  const pageFrom = Math.max(1, Math.min(pageCount, Number(event.target.value)));
                  setSettings({
                    ...settings,
                    pageFrom,
                    pageTo: Math.max(pageFrom, settings.pageTo),
                  });
                }}
              />
            </label>
            <label className="block space-y-1">
              <span className="label">По страницу</span>
              <input
                type="number"
                min={1}
                max={Math.max(1, pageCount)}
                className="field"
                value={settings.pageTo}
                onChange={(event) => {
                  const pageTo = Math.max(1, Math.min(pageCount, Number(event.target.value)));
                  setSettings({
                    ...settings,
                    pageTo,
                    pageFrom: Math.min(settings.pageFrom, pageTo),
                  });
                }}
              />
            </label>
          </div>
        )}

        <label className="block space-y-1">
          <span className="label">Формат</span>
          <select
            className="field"
            value={settings.format}
            onChange={(event) =>
              setSettings({ ...settings, format: event.target.value as ExportFormat })
            }
          >
            {EXPORT_FORMATS.map(([value, label]) => (
              <option key={value} value={value}>
                {label}
              </option>
            ))}
          </select>
        </label>

        {settings.format === "psd" && (
          <p className="rounded-lg border border-line bg-field p-2 text-[10px] leading-relaxed text-muted">
            PSD сохраняется по страницам: фон и отдельный растровый слой для каждого
            текстового блока и фигуры. Текст в PSD не остаётся редактируемым.
          </p>
        )}

        {settings.format === "pdf" && (
          <p className="rounded-lg border border-line bg-field p-2 text-[10px] leading-relaxed text-muted">
            PDF: одна страница PDF на страницу манги, внутри JPEG без перекодирования.
            Страницы выше 14400 px режутся на несколько PDF-страниц (лимит формата).
          </p>
        )}

        <div
          className={
            settings.format === "pdf"
              ? "grid grid-cols-1 gap-2"
              : settings.format === "psd"
              ? "grid grid-cols-2 gap-2"
              : "grid grid-cols-3 gap-2"
          }
        >
          {settings.format !== "pdf" && (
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
          )}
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
          {settings.format !== "psd" && settings.format !== "pdf" && (
            <label className="block space-y-1">
              <span className="label">Масштаб, %</span>
              <input
                type="number"
                min={10}
                max={200}
                step={5}
                className="field"
                value={Math.round(settings.scale * 100)}
                onChange={(event) =>
                  setSettings({ ...settings, scale: Number(event.target.value) / 100 })
                }
              />
            </label>
          )}
        </div>

        <button className="btn btn-primary w-full" onClick={onExport} disabled={busy}>
          {busy ? <Loader2 size={16} className="animate-spin" /> : <Download size={16} />}
          {settings.scope === "page"
            ? `Экспортировать страницу ${activePage + 1}`
            : settings.scope === "range"
            ? `Экспортировать страницы ${settings.pageFrom}–${settings.pageTo}`
            : settings.scope === "pages"
            ? "Экспортировать по страницам"
            : "Экспортировать главу"}
        </button>
        {busy && onCancel && (
          <button className="btn w-full text-rose-300" onClick={onCancel}>
            Отменить экспорт
          </button>
        )}

        {settings.format !== "psd" && settings.format !== "pdf" && (
          <div className="rounded-lg border border-line bg-field p-3 text-[11px] text-muted">
            <div className="font-medium text-body">Как работает нарезка</div>
            <div>
              Для каждой строки считается дисперсия яркости. Разрез ставится в середину
              длинного однотонного промежутка, поэтому кадры, лица и реплики остаются целыми.
            </div>
          </div>
        )}
      </section>
    </div>
  );
}
