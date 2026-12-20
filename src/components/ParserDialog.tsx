import { useEffect, useState } from "react";
import { listen } from "@tauri-apps/api/event";
import { open as openDialog } from "@tauri-apps/plugin-dialog";
import { Download, Loader2, X } from "lucide-react";
import {
  parserCancel,
  parserDownload,
  type ParserProgress,
  type ParserReport,
} from "../lib/api";

interface Props {
  onClose: () => void;
  onFinished: (report: ParserReport) => void;
}

export default function ParserDialog({ onClose, onFinished }: Props) {
  const [mode, setMode] = useState<"slug" | "url">("slug");
  const [slug, setSlug] = useState("");
  const [url, setUrl] = useState("");
  const [chapters, setChapters] = useState("latest:5");
  const [outDir, setOutDir] = useState("");
  const [headed, setHeaded] = useState(true);
  const [splitTall, setSplitTall] = useState(true);
  const [mergeFull, setMergeFull] = useState(false);
  const [workers, setWorkers] = useState(6);
  const [busy, setBusy] = useState(false);
  const [progress, setProgress] = useState<ParserProgress | null>(null);
  const [preview, setPreview] = useState<number[] | null>(null);
  const [error, setError] = useState<string | null>(null);

  useEffect(() => {
    let unlisten: (() => void) | undefined;
    let active = true;
    void listen<ParserProgress>("parser-progress", (event) => {
      if (active) setProgress(event.payload);
    }).then((off) => {
      if (active) unlisten = off;
      else off();
    });
    return () => {
      active = false;
      unlisten?.();
    };
  }, []);

  const valid =
    outDir.trim().length > 0 &&
    (mode === "slug"
      ? slug.trim().length > 0 && chapters.trim().length > 0
      : url.trim().length > 0);

  const chooseDirectory = async () => {
    const picked = await openDialog({ directory: true, multiple: false });
    if (typeof picked === "string") setOutDir(picked);
  };

  const run = async (dryRun: boolean) => {
    setBusy(true);
    setError(null);
    setProgress(null);
    setPreview(null);
    try {
      const report = await parserDownload({
        slug: mode === "slug" ? slug.trim() : null,
        url: mode === "url" ? url.trim() : null,
        chapters: mode === "slug" ? chapters.trim() : null,
        outDir,
        headed,
        workers,
        splitTall,
        maxHeight: 4000,
        mergeFull,
        dryRun,
      });
      if (report.dryRun) {
        setPreview(report.chapters);
        return;
      }
      onFinished(report);
      onClose();
    } catch (failure) {
      setError(String(failure));
    } finally {
      setBusy(false);
    }
  };

  return (
    <div
      className="fixed inset-0 z-50 flex items-center justify-center bg-black/60 p-6"
      role="dialog"
      aria-modal="true"
      aria-label="Скачать главу"
    >
      <div className="w-[460px] space-y-3 rounded-xl border border-line bg-panel p-4 text-body shadow-2xl">
        <div className="flex items-center justify-between">
          <div className="text-sm font-semibold">Скачать главу</div>
          <button className="btn px-2 py-1" onClick={onClose} aria-label="Закрыть">
            <X size={14} />
          </button>
        </div>

        <div className="flex gap-1 text-xs">
          <button
            className={`btn flex-1 ${mode === "slug" ? "btn-primary" : ""}`}
            onClick={() => setMode("slug")}
          >
            По slug
          </button>
          <button
            className={`btn flex-1 ${mode === "url" ? "btn-primary" : ""}`}
            onClick={() => setMode("url")}
          >
            По URL главы
          </button>
        </div>

        {mode === "slug" ? (
          <>
            <label className="block space-y-1">
              <span className="label">Slug или страница манги</span>
              <input
                className="field"
                value={slug}
                placeholder="shaoshuaimeitianduzaichicu-bianyuewenhua"
                onChange={(event) => setSlug(event.target.value)}
              />
            </label>
            <label className="block space-y-1">
              <span className="label">Главы</span>
              <input
                className="field"
                value={chapters}
                placeholder="70-80,85 или latest:5"
                onChange={(event) => setChapters(event.target.value)}
              />
            </label>
          </>
        ) : (
          <label className="block space-y-1">
            <span className="label">URL главы</span>
            <input
              className="field"
              value={url}
              placeholder="https://www.twmanga.com/comic/chapter/…/0_70.html"
              onChange={(event) => setUrl(event.target.value)}
            />
          </label>
        )}

        <div className="flex gap-2">
          <input
            className="field flex-1"
            value={outDir}
            placeholder="Папка загрузки"
            onChange={(event) => setOutDir(event.target.value)}
          />
          <button className="btn" onClick={() => void chooseDirectory()}>
            Выбрать…
          </button>
        </div>

        <div className="grid grid-cols-2 gap-2 text-xs">
          <label className="flex items-center gap-2">
            <input
              type="checkbox"
              checked={headed}
              onChange={(event) => setHeaded(event.target.checked)}
            />
            Видимый браузер (логин/капча)
          </label>
          <label className="flex items-center gap-2">
            <input
              type="checkbox"
              checked={splitTall}
              onChange={(event) => setSplitTall(event.target.checked)}
            />
            Резать длинные страницы
          </label>
          <label className="flex items-center gap-2">
            <input
              type="checkbox"
              checked={mergeFull}
              onChange={(event) => setMergeFull(event.target.checked)}
            />
            Склеить главу
          </label>
          <label className="flex items-center gap-2">
            <span className="text-muted">Потоков</span>
            <input
              type="number"
              min={1}
              max={16}
              className="field w-16"
              value={workers}
              onChange={(event) => setWorkers(Math.max(1, Number(event.target.value) || 1))}
            />
          </label>
        </div>

        {progress && (
          <div className="rounded-lg border border-line bg-field p-2 text-[11px] text-muted">
            <div>{progress.message}</div>
            {progress.total > 0 && (
              <div className="mt-1 h-1 overflow-hidden rounded bg-line">
                <div
                  className="h-full bg-accent transition-all"
                  style={{
                    width: `${Math.round((progress.done / progress.total) * 100)}%`,
                  }}
                />
              </div>
            )}
          </div>
        )}

        {preview && (
          <div className="rounded-lg border border-line bg-field p-2 text-[11px]">
            Найдено глав: {preview.length}
            {preview.length > 0 && ` — ${preview.join(", ")}`}
          </div>
        )}

        {error && (
          <div className="rounded-lg border border-rose-500/40 bg-rose-500/10 p-2 text-[11px] text-rose-300">
            {error}
          </div>
        )}

        <div className="flex justify-end gap-2">
          {busy ? (
            <button className="btn text-rose-300" onClick={() => void parserCancel()}>
              Отменить
            </button>
          ) : (
            <button className="btn" onClick={() => void run(true)} disabled={!valid}>
              Проверить
            </button>
          )}
          <button
            className="btn btn-primary"
            onClick={() => void run(false)}
            disabled={!valid || busy}
          >
            {busy ? <Loader2 size={14} className="animate-spin" /> : <Download size={14} />}
            Скачать
          </button>
        </div>
      </div>
    </div>
  );
}
