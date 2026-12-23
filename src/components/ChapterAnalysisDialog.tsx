import { useState } from "react";
import { open as openDialog } from "@tauri-apps/plugin-dialog";
import { Loader2, X } from "lucide-react";
import { analyzeChapter, type ChapterAnalysis } from "../lib/api";

interface Props {
  onClose: () => void;
}

/**
 * Read-only chapter analysis: page kinds, chapter map validity and smart-crop
 * proposals. Nothing is applied or written; the panel is deliberately explicit
 * that crop protection is unknown before OCR runs.
 */
export default function ChapterAnalysisDialog({ onClose }: Props) {
  const [folder, setFolder] = useState("");
  const [report, setReport] = useState<ChapterAnalysis | null>(null);
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState<string | null>(null);

  const choose = async () => {
    const picked = await openDialog({ directory: true, multiple: false });
    if (typeof picked === "string") setFolder(picked);
  };

  const run = async () => {
    if (!folder.trim()) return;
    setBusy(true);
    setError(null);
    try {
      setReport(await analyzeChapter(folder.trim()));
    } catch (reason) {
      setError(String(reason));
    } finally {
      setBusy(false);
    }
  };

  return (
    <div className="fixed inset-0 z-50 flex items-center justify-center bg-black/60">
      <div className="flex max-h-[85vh] w-[820px] flex-col rounded-xl border border-line bg-panel p-4 text-body shadow-2xl">
        <div className="mb-3 flex items-center justify-between">
          <div className="text-sm font-semibold">Анализ главы</div>
          <button className="icon-btn h-7 w-7" title="Закрыть" onClick={onClose}>
            <X size={14} />
          </button>
        </div>

        <div className="mb-3 flex items-center gap-2">
          <input
            className="min-w-0 flex-1 rounded border border-line bg-field px-2 py-1 text-xs"
            placeholder="Папка с главой"
            value={folder}
            onChange={(event) => setFolder(event.target.value)}
          />
          <button className="rounded border border-line px-2 py-1 text-xs" onClick={() => void choose()}>
            Выбрать…
          </button>
          <button
            className="flex items-center gap-1 rounded border border-accent bg-accent/10 px-2 py-1 text-xs disabled:opacity-50"
            disabled={busy || !folder.trim()}
            onClick={() => void run()}
          >
            {busy && <Loader2 size={12} className="animate-spin" />}
            Анализировать
          </button>
        </div>

        {error && <div className="mb-2 text-xs text-red-400">{error}</div>}

        {report && (
          <div className="flex min-h-0 flex-col">
            <div className="mb-2 grid grid-cols-4 gap-2 text-xs">
              <Stat label="Страниц" value={String(report.pages)} />
              <Stat label="Карта главы" value={report.chapterMapValid ? "корректна" : "ошибка"} />
              <Stat label="Предложений обрезки" value={String(report.proposals)} />
              <Stat
                label="Типы"
                value={Object.entries(report.kinds)
                  .map(([kind, count]) => `${kind}: ${count}`)
                  .join(", ")}
              />
            </div>
            {report.chapterMapError && (
              <div className="mb-2 text-xs text-amber-400">
                Карта главы: {report.chapterMapError}
              </div>
            )}
            <div className="mb-2 rounded border border-line bg-field/40 p-2 text-[11px] text-muted">
              {report.note}
            </div>
            <div className="min-h-0 flex-1 overflow-auto rounded border border-line">
              <table className="w-full text-[11px]">
                <thead className="sticky top-0 bg-panel">
                  <tr className="text-left text-muted">
                    <th className="px-2 py-1">#</th>
                    <th className="px-2 py-1">Файл</th>
                    <th className="px-2 py-1">Тип</th>
                    <th className="px-2 py-1">Обрезка</th>
                    <th className="px-2 py-1">Удалено</th>
                    <th className="px-2 py-1">Confidence</th>
                  </tr>
                </thead>
                <tbody>
                  {report.pagesDetail.map((page) => (
                    <tr key={page.index} className="border-t border-line/60">
                      <td className="px-2 py-1">{page.index + 1}</td>
                      <td className="px-2 py-1">{page.name}</td>
                      <td className="px-2 py-1">
                        {page.kind}
                        <span className="text-muted"> ({page.kindConfidence.toFixed(2)})</span>
                      </td>
                      <td className="px-2 py-1">
                        {page.crop
                          ? `${page.crop.x},${page.crop.y} ${page.crop.w}×${page.crop.h}`
                          : `— ${page.cropReason}`}
                      </td>
                      <td className="px-2 py-1">
                        {page.crop ? `${(page.crop.removedFraction * 100).toFixed(1)}%` : "—"}
                      </td>
                      <td className="px-2 py-1">{page.cropConfidence.toFixed(2)}</td>
                    </tr>
                  ))}
                </tbody>
              </table>
            </div>
          </div>
        )}
      </div>
    </div>
  );
}

function Stat({ label, value }: { label: string; value: string }) {
  return (
    <div className="rounded border border-line bg-field/40 px-2 py-1">
      <div className="text-[10px] text-muted">{label}</div>
      <div className="truncate" title={value}>
        {value}
      </div>
    </div>
  );
}
