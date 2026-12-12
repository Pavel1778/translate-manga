import { useMemo, useState } from "react";
import {
  ClipboardCopy,
  Languages,
  Plus,
  RefreshCw,
  Type as TypeIcon,
  X,
} from "lucide-react";
import type { OcrRegionResult, OcrStatus } from "../../types";

interface Props {
  status: OcrStatus | null;
  /** Current selection box in page pixels, or null when nothing is selected. */
  hasSelection: boolean;
  /** Last recognition result for the current selection. */
  result: OcrRegionResult | null;
  busy: boolean;
  error: string | null;
  language: string;
  onLanguageChange: (language: string) => void;
  onRun: () => void;
  onClear: () => void;
  /** Called whenever the user edits the recognised text. */
  onTextChange: (text: string) => void;
  /** Copy helper: returns a promise so the panel can show feedback. */
  onCopy: (text: string) => void;
  /** Insert the (possibly edited) text as a text block on the page. */
  onInsertText: (text: string) => void;
  /** Persist the recognised text as an OCR region for the current selection. */
  onAddRegion: (text: string) => void;
  /** Ask the translator panel to translate this text. */
  onTranslate: (text: string) => void;
  notify: (message: string) => void;
  /** Editable recognised text, owned by the editor so it survives tab switches. */
  text: string;
}

// Languages the OCR tool offers, in the order they are most useful for manga.
// `+eng` is appended when a language benefits from Latin mixed in.
const OCR_LANGUAGES: Array<{ code: string; label: string }> = [
  { code: "chi_auto+eng", label: "Китайский (авто: упр./трад.) + англ." },
  { code: "chi_sim+eng", label: "Китайский (упр.) + англ." },
  { code: "chi_tra+eng", label: "Китайский (трад.) + англ." },
  { code: "jpn+eng", label: "Японский + англ." },
  { code: "kor+eng", label: "Корейский + англ." },
  { code: "rus+eng", label: "Русский + англ." },
  { code: "eng", label: "Английский" },
  { code: "chi_sim", label: "Китайский (упр.)" },
  { code: "jpn", label: "Японский" },
  { code: "kor", label: "Корейский" },
  { code: "rus", label: "Русский" },
  { code: "jpn_vert", label: "Японский (вертикальный)" },
  { code: "chi_sim_vert", label: "Китайский упр. (вертикальный)" },
  { code: "chi_tra_vert", label: "Китайский трад. (вертикальный)" },
  { code: "kor_vert", label: "Корейский (вертикальный)" },
];

export default function OcrToolPanel({
  status,
  hasSelection,
  result,
  busy,
  error,
  language,
  text,
  onLanguageChange,
  onRun,
  onClear,
  onTextChange,
  onCopy,
  onInsertText,
  onAddRegion,
  onTranslate,
  notify,
}: Props) {
  const [copied, setCopied] = useState(false);

  const languages = useMemo(() => {
    const available = new Set(status?.languages ?? []);
    return OCR_LANGUAGES.map((entry) => {
      const primary = entry.code.split("+")[0];
      const ok =
        available.size === 0 ||
        available.has(primary) ||
        (primary === "chi_auto" && (available.has("chi_sim") || available.has("chi_tra")));
      return { ...entry, available: ok };
    });
  }, [status]);

  const copy = async () => {
    if (!text.trim()) return;
    onCopy(text);
    setCopied(true);
    notify("Текст скопирован");
    window.setTimeout(() => setCopied(false), 1200);
  };

  return (
    <div className="flex h-full min-h-0 flex-col overflow-y-auto text-[11px]">
      <div className="space-y-1.5 border-b border-line p-2">
        <div className="flex items-center gap-1.5">
          <Languages size={13} className="text-muted" />
          <select
            className="field h-7 flex-1 py-0"
            value={language}
            onChange={(event) => onLanguageChange(event.target.value)}
          >
            {languages.map((entry) => (
              <option key={entry.code} value={entry.code} disabled={!entry.available}>
                {entry.label}
                {entry.available ? "" : " — нет пакета"}
              </option>
            ))}
          </select>
        </div>
        {!status?.available && (
          <div className="rounded-lg border border-rose-500/40 bg-rose-500/10 p-2 text-rose-300">
            Tesseract не найден. Установите tesseract-ocr и языковые пакеты
            (chi_sim, jpn, kor, rus, eng).
          </div>
        )}
        <div className="flex flex-wrap gap-1">
          <button
            className="btn btn-primary h-7 px-2"
            disabled={busy || !hasSelection}
            onClick={() => {
              const edited = Boolean(result) && text.trim().length > 0 && text !== result?.text;
              if (
                edited &&
                !window.confirm("Заменить отредактированный текст новым распознаванием?")
              ) {
                return;
              }
              onRun();
            }}
            title="Распознать выделенную область"
          >
            <RefreshCw size={13} /> {result ? "Распознать снова" : "Распознать"}
          </button>
          <button className="btn h-7 px-2" disabled={!hasSelection && !result} onClick={onClear}>
            <X size={13} /> Сброс
          </button>
        </div>
        {!hasSelection && !result && (
          <div className="text-muted">
            Выберите инструмент OCR (O) и протяните рамку по тексту на странице.
          </div>
        )}
        {busy && <div className="text-accent">Распознаю выделенную область…</div>}
        {error && <div className="text-rose-300">{error}</div>}
        {result && (
          <div className="flex items-center justify-between text-muted">
            <span>Уверенность: {Math.round(result.confidence)}%</span>
            <span>
              {result.width}×{result.height} · {result.elapsedMs} мс
            </span>
          </div>
        )}
      </div>

      <div className="flex flex-col gap-1.5 p-2">
        <div className="flex items-center justify-between text-muted">
          <span>Распознанный текст (можно править)</span>
          <span>{text.length} симв.</span>
        </div>
        <textarea
          className="field h-[160px] resize-y py-1 font-mono text-[11px]"
          value={text}
          placeholder="Здесь появится распознанный текст"
          onChange={(event) => {
            onTextChange(event.target.value);
          }}
        />
        <div className="flex flex-wrap gap-1 border-t border-line pt-1.5">
          <button className="btn h-7 px-2" disabled={!text.trim()} onClick={() => void copy()}>
            <ClipboardCopy size={13} /> {copied ? "Скопировано" : "Копировать"}
          </button>
          <button
            className="btn h-7 px-2"
            disabled={!text.trim()}
            onClick={() => onInsertText(text)}
          >
            <TypeIcon size={13} /> Вставить на страницу
          </button>
          <button
            className="btn h-7 px-2"
            disabled={!text.trim() || !hasSelection}
            onClick={() => onAddRegion(text)}
            title="Сохранить текст как OCR-регион для этой области"
          >
            <Plus size={13} /> В регионы
          </button>
          <button
            className="btn h-7 px-2"
            disabled={!text.trim()}
            onClick={() => onTranslate(text)}
          >
            <Languages size={13} /> Перевести
          </button>
        </div>
      </div>
    </div>
  );
}
