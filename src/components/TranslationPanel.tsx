import { useMemo, useState } from "react";
import { Ban, BookMarked, Languages, Plus, Trash2, Type } from "lucide-react";
import type { GlossaryEntry, OcrRegion, TranslationItem } from "../types";

interface Props {
  translations: TranslationItem[];
  regions: OcrRegion[];
  glossary: GlossaryEntry[];
  pageIndex: number;
  busy: boolean;
  progress: { done: number; total: number } | null;
  onTranslate: (ids: string[]) => void;
  onCancel: () => void;
  onUpdateTarget: (id: string, target: string) => void;
  onGlossaryChange: (next: GlossaryEntry[]) => void;
  onInsertText: (translation: TranslationItem) => void;
  onOpenOcr: () => void;
}

const statusLabel: Record<string, string> = {
  pending: "ожидает",
  translated: "переведено",
  edited: "правка",
  error: "ошибка",
};

const statusClass: Record<string, string> = {
  pending: "text-muted",
  translated: "text-emerald-400",
  edited: "text-amber-400",
  error: "text-rose-400",
};

export default function TranslationPanel({
  translations,
  regions,
  glossary,
  pageIndex,
  busy,
  progress,
  onTranslate,
  onCancel,
  onUpdateTarget,
  onGlossaryChange,
  onInsertText,
  onOpenOcr,
}: Props) {
  const [scope, setScope] = useState<"page" | "all" | "pending">("page");
  const [source, setSource] = useState("");
  const [target, setTarget] = useState("");

  const regionById = useMemo(
    () => new Map(regions.map((region) => [region.id, region])),
    [regions]
  );

  const visible = useMemo(() => {
    if (scope === "all") return translations;
    if (scope === "pending") return translations.filter((item) => item.status === "pending");
    return translations.filter(
      (item) => regionById.get(item.regionId ?? "")?.pageIndex === pageIndex
    );
  }, [translations, scope, pageIndex, regionById]);

  // Translation ids are not OCR region ids: the translation queue works on regions.
  const pendingRegionIds = Array.from(
    new Set(
      translations
        .filter((item) => item.status === "pending" || item.status === "error")
        .map((item) => item.regionId)
        .filter((value): value is string => !!value)
        .filter((id) => {
          const region = regionById.get(id);
          return !!region && !region.excluded;
        })
    )
  );

  const addGlossary = () => {
    if (!source.trim() || !target.trim()) return;
    onGlossaryChange([...glossary, { source: source.trim(), target: target.trim() }]);
    setSource("");
    setTarget("");
  };

  return (
    <div className="flex h-full flex-col text-[11px]">
      <div className="space-y-1.5 border-b border-line p-2">
        <div className="flex flex-wrap gap-1">
          <button
            className="btn h-7 px-2"
            disabled={busy || !pendingRegionIds.length}
            onClick={() => onTranslate(pendingRegionIds)}
          >
            <Languages size={13} /> Перевести ожидающие ({pendingRegionIds.length})
          </button>
          <button className="btn h-7 px-2" disabled={!busy} onClick={onCancel}>
            <Ban size={13} /> Отмена
          </button>
        </div>
        <div className="flex items-center gap-1">
          {(
            [
              ["page", "Страница"],
              ["all", "Все"],
              ["pending", "Ожидают"],
            ] as const
          ).map(([key, label]) => (
            <button
              key={key}
              className={`chip ${scope === key ? "border-accent text-body" : ""}`}
              onClick={() => setScope(key)}
            >
              {label}
            </button>
          ))}
          <span className="ml-auto text-muted">
            {progress ? `${progress.done}/${progress.total}` : `Всего: ${translations.length}`}
          </span>
        </div>
        {progress && progress.total > 0 && (
          <div className="h-1.5 w-full overflow-hidden rounded bg-panel2">
            <div
              className="h-full bg-accent2 transition-all"
              style={{ width: `${Math.round((progress.done / progress.total) * 100)}%` }}
            />
          </div>
        )}
        {translations.length === 0 && (
          <button className="btn h-7 w-full px-2" onClick={onOpenOcr}>
            Сначала распознайте текст на вкладке OCR
          </button>
        )}
      </div>

      <div className="min-h-0 flex-1 overflow-y-auto">
        {visible.map((item) => {
          const region = regionById.get(item.regionId ?? "");
          return (
            <div key={item.id} className="border-b border-line/60 p-2">
              <div className="mb-1 flex items-center gap-1.5 text-muted">
                <span>стр. {(region?.pageIndex ?? 0) + 1}</span>
                <span className={statusClass[item.status]}>{statusLabel[item.status]}</span>
                <span className="ml-auto">{item.model || ""}</span>
              </div>
              <div className="mb-1 rounded bg-panel2/60 px-1.5 py-1 text-muted">
                {item.source || "—"}
              </div>
              <textarea
                className="field min-h-[40px] w-full resize-y py-1 text-[11px]"
                value={item.target}
                onChange={(event) => onUpdateTarget(item.id, event.target.value)}
                placeholder="Перевод…"
              />
              {item.error ? (
                <div className="mt-0.5 text-rose-400">{item.error}</div>
              ) : null}
              <div className="mt-1 flex gap-1">
                <button
                  className="btn h-6 px-1.5"
                  disabled={!item.target}
                  onClick={() => onInsertText(item)}
                >
                  <Type size={11} /> В текст
                </button>
              </div>
            </div>
          );
        })}
        {visible.length === 0 && translations.length > 0 && (
          <div className="p-3 text-center text-muted">В этой области переводов нет</div>
        )}
      </div>

      <div className="max-h-52 overflow-y-auto border-t border-line p-2">
        <div className="mb-1 flex items-center gap-1 font-semibold text-body">
          <BookMarked size={13} /> Глоссарий
        </div>
        {glossary.map((entry, index) => (
          <div key={`${entry.source}-${index}`} className="flex items-center gap-1 py-0.5">
            <span className="flex-1 truncate">{entry.source}</span>
            <span className="text-muted">→</span>
            <span className="flex-1 truncate">{entry.target}</span>
            <button
              className="icon-btn h-5 w-5"
              onClick={() => onGlossaryChange(glossary.filter((_, i) => i !== index))}
            >
              <Trash2 size={10} />
            </button>
          </div>
        ))}
        <div className="mt-1 flex gap-1">
          <input
            className="field h-6 flex-1 py-0"
            placeholder="Оригинал"
            value={source}
            onChange={(event) => setSource(event.target.value)}
          />
          <input
            className="field h-6 flex-1 py-0"
            placeholder="Перевод"
            value={target}
            onChange={(event) => setTarget(event.target.value)}
          />
          <button
            className="btn h-6 w-6 px-0"
            onClick={addGlossary}
            title="Добавить в глоссарий"
          >
            <Plus size={11} />
          </button>
        </div>
      </div>
    </div>
  );
}
