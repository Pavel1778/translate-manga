import { useEffect, useState } from "react";
import { Download, HardDriveDownload, Trash2 } from "lucide-react";
import * as api from "../../lib/api";

interface Props {
  /** Called after a model is installed or removed so the panel can refresh. */
  onChanged?: () => void;
  onMessage?: (text: string) => void;
}

const formatMb = (bytes: number | null) =>
  bytes ? `${(bytes / 1024 / 1024).toFixed(0)} МБ` : "?";

/**
 * Model manager for offline translation: lists published Argos models, shows
 * which are installed, downloads with live progress and removes them. Models
 * are downloaded on demand and then work without any network.
 */
export default function OfflineModels({ onChanged, onMessage }: Props) {
  const [models, setModels] = useState<api.OfflineModelInfo[]>([]);
  const [status, setStatus] = useState<api.OfflineMtStatus | null>(null);
  const [loading, setLoading] = useState(false);
  const [error, setError] = useState<string | null>(null);
  const [busyPair, setBusyPair] = useState<string | null>(null);
  const [progress, setProgress] = useState<Record<string, number>>({});

  const refresh = async () => {
    setLoading(true);
    setError(null);
    try {
      const [list, st] = await Promise.all([api.offlineMtAvailable(), api.offlineMtStatus()]);
      setModels(list);
      setStatus(st);
    } catch (cause) {
      setError(String(cause));
    } finally {
      setLoading(false);
    }
  };

  useEffect(() => {
    void refresh();
  }, []);

  const install = async (model: api.OfflineModelInfo) => {
    const key = `${model.fromCode}_${model.toCode}`;
    setBusyPair(key);
    setError(null);
    setProgress((previous) => ({ ...previous, [key]: 0 }));
    try {
      await api.offlineMtInstall(model.fromCode, model.toCode, model.downloadUrl);
      onMessage?.(`Модель ${model.fromName} → ${model.toName} установлена`);
      await refresh();
      onChanged?.();
    } catch (cause) {
      setError(String(cause));
    } finally {
      setBusyPair(null);
      setProgress((previous) => {
        const next = { ...previous };
        delete next[key];
        return next;
      });
    }
  };

  const remove = async (model: api.OfflineModelInfo) => {
    try {
      await api.offlineMtRemove(model.fromCode, model.toCode);
      await refresh();
      onChanged?.();
    } catch (cause) {
      setError(String(cause));
    }
  };

  // Listen for download progress events emitted by the backend.
  useEffect(() => {
    let unlisten: (() => void) | undefined;
    void (async () => {
      const { listen } = await import("@tauri-apps/api/event");
      unlisten = await listen<api.OfflineDownloadProgress>("offline-mt-progress", (event) => {
        const { fromCode, toCode, received, total } = event.payload;
        const key = `${fromCode}_${toCode}`;
        setProgress((previous) => ({
          ...previous,
          [key]: total ? Math.min(100, Math.round((received / total) * 100)) : 0,
        }));
      });
    })();
    return () => unlisten?.();
  }, []);

  const required = ["zh", "ja", "ko", "en"];
  const zhEn = models.find((model) => model.fromCode === "zh" && model.toCode === "en");
  const enRu = models.find((model) => model.fromCode === "en" && model.toCode === "ru");
  const quickReady = Boolean(zhEn?.installed && enRu?.installed);
  const quickSize = (zhEn?.sizeBytes ?? 0) + (enRu?.sizeBytes ?? 0);

  const installChineseRussian = async () => {
    if (zhEn && !zhEn.installed) await install(zhEn);
    if (enRu && !enRu.installed) await install(enRu);
  };
  const highlighted = models.filter(
    (model) => required.includes(model.fromCode) || required.includes(model.toCode)
  );
  const others = models.filter((model) => !highlighted.includes(model));

  const renderRow = (model: api.OfflineModelInfo) => {
    const key = `${model.fromCode}_${model.toCode}`;
    const pct = progress[key];
    return (
      <div key={key} className="flex items-center gap-1.5 border-b border-line/50 py-1">
        <span className="flex-1 truncate">
          {model.fromName} → {model.toName}
          {model.pivotsViaEnglish && !model.installed ? (
            <span className="ml-1 text-[9px] text-muted">(через англ.)</span>
          ) : null}
        </span>
        <span className="text-[9px] text-muted">{formatMb(model.sizeBytes)}</span>
        {model.installed ? (
          <button
            className="icon-btn h-6 w-6"
            title="Удалить модель"
            onClick={() => void remove(model)}
          >
            <Trash2 size={12} />
          </button>
        ) : busyPair === key ? (
          <span className="text-[9px] text-accent">{pct != null ? `${pct}%` : "…"}</span>
        ) : (
          <button
            className="icon-btn h-6 w-6"
            title="Скачать модель"
            disabled={busyPair !== null}
            onClick={() => void install(model)}
          >
            <Download size={12} />
          </button>
        )}
      </div>
    );
  };

  return (
    <details className="rounded border border-line bg-panel2/40 p-1.5">
      <summary className="flex cursor-pointer items-center gap-1.5 text-[10px] uppercase tracking-wide text-muted">
        <HardDriveDownload size={12} />
        <span className="flex-1">Модели для офлайн-перевода</span>
        {status ? <span>{status.installedPairs.length} уст.</span> : null}
      </summary>
      <div className="mt-1 space-y-1">
        <div className="text-[9px] text-muted">
          Бесплатно и без API-ключа. Модели работают офлайн после загрузки.
        </div>
        {zhEn && enRu && !quickReady ? (
          <button
            className="btn h-7 w-full text-[10px]"
            disabled={busyPair !== null}
            onClick={() => void installChineseRussian()}
          >
            <Download size={12} /> Китайский → русский через англ.
            {quickSize ? ` (${formatMb(quickSize)})` : ""}
          </button>
        ) : null}
        {quickReady ? (
          <div className="rounded border border-emerald-500/30 bg-emerald-500/10 px-2 py-1 text-[9px] text-emerald-300">
            Китайский → русский готов: zh→en + en→ru установлены.
          </div>
        ) : null}
        {loading && <div className="text-[10px] text-muted">Загрузка списка…</div>}
        {error && (
          <div className="rounded border border-red-500/40 bg-red-500/10 px-2 py-1 text-[10px] text-red-300">
            {error}
          </div>
        )}
        {highlighted.length > 0 && (
          <div>
            <div className="text-[9px] text-muted">Нужные для манги</div>
            {highlighted.map(renderRow)}
          </div>
        )}
        {others.length > 0 && (
          <details>
            <summary className="cursor-pointer text-[9px] text-muted">
              Другие модели ({others.length})
            </summary>
            {others.map(renderRow)}
          </details>
        )}
        {status && status.readyPairs.length > 0 && (
          <div className="text-[9px] text-muted">
            Готовы пары: {status.readyPairs.slice(0, 12).join(", ")}
            {status.readyPairs.length > 12 ? "…" : ""}
          </div>
        )}
      </div>
    </details>
  );
}
