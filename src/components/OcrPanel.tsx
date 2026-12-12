import { useMemo, useState } from "react";
import { Ban, FileScan, Languages, Sparkles, Trash2, Wand2 } from "lucide-react";
import type { OcrProgress, OcrRegion, OcrStatus } from "../types";

interface Props {
  regions: OcrRegion[];
  pageIndex: number;
  status: OcrStatus | null;
  busy: boolean;
  progress: OcrProgress | null;
  onRunPage: (language: string) => void;
  onRunChapter: (language: string, skipExisting: boolean) => void;
  onCancel: () => void;
  onUpdateRegion: (id: string, text: string) => void;
  onToggleExcluded: (id: string) => void;
  cleanProgress: { done: number; total: number } | null;
  onSelectRegion: (region: OcrRegion | null) => void;
  selectedRegionId: string | null;
  onTranslate: (ids: string[]) => void;
  onCreateText: (region: OcrRegion) => void;
  onClean: (ids: string[]) => void;
  onClear: () => void;
  onRecognizeRegions: (ids: string[]) => void;
  onDeleteRegion: (id: string) => void;
  recognizeBusy: boolean;
  recognizeProgress: { done: number; total: number } | null;
  onCancelRecognize: () => void;
}

const confidenceClass = (value: number) =>
  value >= 80 ? "text-emerald-400" : value >= 55 ? "text-amber-400" : "text-rose-400";

export default function OcrPanel({
  regions,
  pageIndex,
  status,
  busy,
  progress,
  onRunPage,
  onRunChapter,
  onCancel,
  onUpdateRegion,
  onToggleExcluded,
  cleanProgress,
  onSelectRegion,
  selectedRegionId,
  onTranslate,
  onCreateText,
  onClean,
  onClear,
  onRecognizeRegions,
  onDeleteRegion,
  recognizeBusy,
  recognizeProgress,
  onCancelRecognize,
}: Props) {
  const [language, setLanguage] = useState("chi_auto+eng");
  const [wholeChapter, setWholeChapter] = useState(false);
  const [skipExisting, setSkipExisting] = useState(true);
  const [picked, setPicked] = useState<string[]>([]);

  const visible = useMemo(
    () =>
      wholeChapter
        ? regions
        : regions.filter((region) => region.pageIndex === pageIndex),
    [regions, pageIndex, wholeChapter]
  );

  const lowConfidence = visible.filter((region) => region.confidence < 60).length;

  const toggle = (id: string) =>
    setPicked((previous) =>
      previous.includes(id) ? previous.filter((value) => value !== id) : [...previous, id]
    );

  return (
    <div className="flex h-full flex-col text-[11px]">
      <div className="space-y-1.5 border-b border-line p-2">
        {!status?.available ? (
          <div className="rounded-lg border border-rose-500/40 bg-rose-500/10 p-2 text-rose-300">
            Tesseract не найден. Установите tesseract-ocr и языковые пакеты
            (jpn, chi_sim, rus, eng).
            {status?.error ? <div className="mt-1 opacity-80">{status.error}</div> : null}
          </div>
        ) : (
          <>
            <div className="flex items-center gap-1.5">
              <Languages size={13} className="text-muted" />
              <select
                className="field h-7 flex-1 py-0"
                value={language}
                onChange={(event) => setLanguage(event.target.value)}
              >
                {[
                  "chi_auto+eng",
                  "chi_sim+eng",
                  "chi_tra+eng",
                  "jpn+eng",
                  "chi_auto",
                  "chi_sim",
                  "chi_tra",
                  "jpn",
                  "eng",
                  "rus",
                ].map((code) => {
                  const primary = code.split("+")[0];
                  const available =
                    primary === "chi_auto"
                      ? status.languages.includes("chi_sim") || status.languages.includes("chi_tra")
                      : status.languages.includes(primary);
                  return (
                    <option key={code} value={code} disabled={!available}>
                      {code}
                    </option>
                  );
                })}
              </select>
              <span className="text-muted">{status.version ?? ""}</span>
            </div>
            <label className="flex items-center gap-1.5 text-muted">
              <input
                type="checkbox"
                checked={wholeChapter}
                onChange={(event) => setWholeChapter(event.target.checked)}
              />
              Показывать всю главу
            </label>
            <label className="flex items-center gap-1.5 text-muted">
              <input
                type="checkbox"
                checked={skipExisting}
                onChange={(event) => setSkipExisting(event.target.checked)}
              />
              Пропускать уже распознанные страницы
            </label>
            <div className="flex flex-wrap gap-1">
              <button
                className="btn h-7 px-2"
                disabled={busy}
                onClick={() => onRunPage(language)}
              >
                <FileScan size={13} /> OCR страницы
              </button>
              <button
                className="btn btn-primary h-7 px-2"
                disabled={busy}
                onClick={() => onRunChapter(language, skipExisting)}
              >
                <Sparkles size={13} /> OCR главы
              </button>
              <button className="btn h-7 px-2" disabled={!busy} onClick={onCancel}>
                <Ban size={13} /> Отмена
              </button>
              <button
                className="btn h-7 px-2"
                disabled={!visible.length}
                onClick={onClear}
                title="Удалить все OCR-регионы"
              >
                <Trash2 size={13} />
              </button>
            </div>
            <div className="flex flex-wrap gap-1">
              <button
                className="chip"
                onClick={() =>
                  setPicked(
                    regions
                      .filter((region) => region.pageIndex === pageIndex)
                      .map((region) => region.id)
                  )
                }
              >
                Выбрать страницу
              </button>
              <button
                className="chip"
                onClick={() => setPicked(regions.map((region) => region.id))}
              >
                Выбрать главу
              </button>
            </div>
            <div className="flex flex-wrap gap-1">
              <button
                className="btn h-7 px-2"
                disabled={busy || !regions.some((region) => region.pageIndex === pageIndex && !region.excluded)}
                onClick={() =>
                  onClean(
                    regions
                      .filter((region) => region.pageIndex === pageIndex && !region.excluded)
                      .map((region) => region.id)
                  )
                }
              >
                <Wand2 size={13} /> Очистить страницу
              </button>
              <button
                className="btn h-7 px-2"
                disabled={busy || !regions.some((region) => !region.excluded)}
                onClick={() =>
                  onClean(
                    regions.filter((region) => !region.excluded).map((region) => region.id)
                  )
                }
              >
                <Wand2 size={13} /> Очистить главу
              </button>
            </div>
            <div className="flex items-center justify-between text-muted">
              <span>
                Регионов: {visible.length} · низкая точность: {lowConfidence}
              </span>
              <span>
                {progress
                  ? `${progress.done}/${progress.total} · стр. ${progress.page + 1}`
                  : `Страница ${pageIndex + 1}`}
              </span>
            </div>
            {recognizeProgress && (
              <div className="flex items-center gap-2 text-[10px] text-muted">
                <span>
                  Распознавание регионов: {recognizeProgress.done}/
                  {recognizeProgress.total}
                </span>
                <button className="btn h-6 px-2" onClick={onCancelRecognize}>
                  Отмена
                </button>
              </div>
            )}
            {progress && progress.total > 0 && (
              <div className="h-1.5 w-full overflow-hidden rounded bg-panel2">
                <div
                  className="h-full bg-accent transition-all"
                  style={{ width: `${Math.round((progress.done / progress.total) * 100)}%` }}
                />
              </div>
            )}
            {cleanProgress && (
              <div className="text-muted">
                Очистка: {cleanProgress.done}/{cleanProgress.total}
              </div>
            )}
            {picked.length > 0 && (
              <div className="flex flex-wrap gap-1">
                <button
                  className="btn h-7 px-2"
                  disabled={recognizeBusy}
                  onClick={() => onRecognizeRegions(picked)}
                >
                  <FileScan size={13} /> Распознать ({picked.length})
                </button>
                <button className="btn h-7 px-2" onClick={() => onTranslate(picked)}>
                  <Languages size={13} /> Перевести ({picked.length})
                </button>
                <button className="btn h-7 px-2" onClick={() => onClean(picked)}>
                  <Wand2 size={13} /> Очистить ({picked.length})
                </button>
                <button className="btn h-7 px-2" onClick={() => setPicked([])}>
                  Сбросить выбор
                </button>
              </div>
            )}
          </>
        )}
      </div>

      <div className="min-h-0 flex-1 overflow-y-auto">
        {visible.length === 0 && (
          <div className="p-3 text-center text-muted">
            Нет OCR-регионов. Запустите распознавание страницы или главы.
          </div>
        )}
        {visible.map((region) => (
          <div
            key={region.id}
            className={`border-b border-line/60 p-2 ${
              selectedRegionId === region.id ? "bg-accent/15" : "hover:bg-panel2/50"
            }`}
            onClick={() => onSelectRegion(region)}
          >
            <div className="mb-1 flex items-center gap-1.5">
              <input
                type="checkbox"
                checked={picked.includes(region.id)}
                onClick={(event) => event.stopPropagation()}
                onChange={() => toggle(region.id)}
              />
              <span className="text-muted">стр. {region.pageIndex + 1}</span>
              <label
                className="ml-auto flex items-center gap-1 text-[10px] text-muted"
                title="Не очищать эту область"
                onClick={(event) => event.stopPropagation()}
              >
                <input
                  type="checkbox"
                  checked={region.excluded === true}
                  onChange={() => onToggleExcluded(region.id)}
                />
                искл.
              </label>
              <span className={`font-medium ${confidenceClass(region.confidence)}`}>
                {Math.round(region.confidence)}%
              </span>
              <span className="text-muted">
                {Math.round(region.w)}×{Math.round(region.h)}
              </span>
            </div>
            <textarea
              className="field min-h-[44px] w-full resize-y py-1 text-[11px]"
              value={region.text}
              onChange={(event) => onUpdateRegion(region.id, event.target.value)}
              onClick={(event) => event.stopPropagation()}
            />
            <div className="mt-1 flex gap-1">
              <button
                className="btn h-6 px-1.5"
                onClick={(event) => {
                  event.stopPropagation();
                  onCreateText(region);
                }}
              >
                В текст
              </button>
              <button
                className="btn h-6 px-1.5"
                onClick={(event) => {
                  event.stopPropagation();
                  onTranslate([region.id]);
                }}
              >
                Перевести
              </button>
              <button
                className="btn h-6 px-1.5"
                onClick={(event) => {
                  event.stopPropagation();
                  onRecognizeRegions([region.id]);
                }}
                title="Распознать только эту рамку"
              >
                <FileScan size={12} /> Распознать
              </button>
              <button
                className="btn h-6 px-1.5"
                onClick={(event) => {
                  event.stopPropagation();
                  onClean([region.id]);
                }}
              >
                Очистить
              </button>
              <button
                className="btn h-6 px-1.5 text-rose-300"
                onClick={(event) => {
                  event.stopPropagation();
                  onDeleteRegion(region.id);
                }}
                title="Удалить эту рамку (изображение не меняется)"
              >
                <Trash2 size={12} />
              </button>
            </div>
          </div>
        ))}
      </div>
    </div>
  );
}
