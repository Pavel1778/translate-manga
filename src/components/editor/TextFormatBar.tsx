import { useEffect, useState } from "react";
import {
  AlignCenter,
  AlignLeft,
  AlignRight,
  Bold,
  Check,
  Italic,
  Underline,
} from "lucide-react";
import type { TextItem } from "../../types";

interface Props {
  item: TextItem;
  fonts: string[];
  editing: boolean;
  onPatch: (patch: Partial<TextItem>, label: string) => void;
  onToggleFormat: (kind: "bold" | "italic" | "underline") => void;
  onDone: () => void;
}

function NumberBox({
  value,
  min,
  max,
  onCommit,
  title,
  className = "",
}: {
  value: number;
  min: number;
  max: number;
  onCommit: (value: number) => void;
  title: string;
  className?: string;
}) {
  const [draft, setDraft] = useState(String(value));
  useEffect(() => setDraft(String(value)), [value]);
  const commit = () => {
    const parsed = Number(draft.replace(",", "."));
    if (Number.isFinite(parsed)) {
      onCommit(Math.min(max, Math.max(min, parsed)));
      setDraft(String(Math.min(max, Math.max(min, parsed))));
    } else {
      setDraft(String(value));
    }
  };
  return (
    <input
      className={`field h-6 px-1 py-0 text-right text-[11px] ${className}`}
      inputMode="decimal"
      value={draft}
      title={title}
      onChange={(event) => setDraft(event.target.value)}
      onBlur={commit}
      onKeyDown={(event) => {
        event.stopPropagation();
        if (event.key === "Enter") commit();
        if (event.key === "Escape") setDraft(String(value));
      }}
    />
  );
}

export default function TextFormatBar({
  item,
  fonts,
  editing,
  onPatch,
  onToggleFormat,
  onDone,
}: Props) {
  return (
    <div
      data-text-toolbar="true"
      onKeyDown={(event) => event.stopPropagation()}
      className="flex flex-wrap items-center gap-1 border-b border-line bg-panel px-2 py-1 text-[11px] shadow-sm"
    >
      <span className="mr-1 rounded bg-accent/15 px-1.5 py-0.5 text-[10px] text-accent">
        {editing ? "Ввод текста" : "Текст"}
      </span>
      <select
        className="field h-6 max-w-[130px] px-1 py-0 text-[11px]"
        value={item.fontFamily}
        onChange={(event) => onPatch({ fontFamily: event.target.value }, "Шрифт")}
        title="Гарнитура"
      >
        {fonts.map((font) => (
          <option key={font} value={font}>
            {font}
          </option>
        ))}
      </select>
      <NumberBox
        value={item.fontSize}
        min={6}
        max={240}
        onCommit={(value) => onPatch({ fontSize: value }, "Размер шрифта")}
        title="Размер шрифта"
        className="w-12"
      />
      {(
        [
          ["bold", Bold, item.bold, "Жирный"],
          ["italic", Italic, item.italic, "Курсив"],
          ["underline", Underline, item.underline === true, "Подчёркивание"],
        ] as const
      ).map(([key, Icon, active, title]) => (
        <button
          key={key}
          className={`icon-btn h-6 w-6 ${active ? "icon-btn-active" : ""}`}
          title={title}
          onClick={() => onToggleFormat(key)}
        >
          <Icon size={13} />
        </button>
      ))}
      <div className="mx-0.5 h-4 w-px bg-line" />
      {(
        [
          ["left", AlignLeft, "По левому краю"],
          ["center", AlignCenter, "По центру"],
          ["right", AlignRight, "По правому краю"],
        ] as const
      ).map(([align, Icon, title]) => (
        <button
          key={align}
          className={`icon-btn h-6 w-6 ${item.align === align ? "icon-btn-active" : ""}`}
          title={title}
          onClick={() => onPatch({ align }, "Выравнивание")}
        >
          <Icon size={13} />
        </button>
      ))}
      <div className="mx-0.5 h-4 w-px bg-line" />
      <label className="flex items-center gap-1" title="Цвет текста">
        <span className="text-muted">A</span>
        <input
          type="color"
          value={item.color}
          onChange={(event) => onPatch({ color: event.target.value }, "Цвет текста")}
          className="h-5 w-6 cursor-pointer rounded border border-line bg-transparent"
        />
      </label>
      <label className="flex items-center gap-1" title="Цвет обводки">
        <span className="text-muted">O</span>
        <input
          type="color"
          value={item.strokeColor}
          onChange={(event) => onPatch({ strokeColor: event.target.value }, "Цвет обводки")}
          className="h-5 w-6 cursor-pointer rounded border border-line bg-transparent"
        />
      </label>
      <NumberBox
        value={item.strokeWidth}
        min={0}
        max={40}
        onCommit={(value) => onPatch({ strokeWidth: value }, "Толщина обводки")}
        title="Толщина обводки"
        className="w-10"
      />
      <label className="flex items-center gap-1" title="Цвет фона блока">
        <span className="text-muted">Фон</span>
        <input
          type="color"
          value={item.bgColor}
          onChange={(event) => onPatch({ bgColor: event.target.value }, "Цвет фона")}
          className="h-5 w-6 cursor-pointer rounded border border-line bg-transparent"
        />
      </label>
      <input
        type="range"
        min={0}
        max={255}
        value={item.bgAlpha}
        onChange={(event) =>
          onPatch({ bgAlpha: Number(event.target.value) }, "Прозрачность фона")
        }
        className="w-16 accent-[#7c9cff]"
        title="Непрозрачность фона"
      />
      <input
        type="range"
        min={0}
        max={1}
        step={0.01}
        value={item.opacity ?? 1}
        onChange={(event) =>
          onPatch({ opacity: Number(event.target.value) }, "Прозрачность текста")
        }
        className="w-16 accent-[#7c9cff]"
        title="Прозрачность текста"
      />
      <label className="flex items-center gap-1" title="Подгонять текст под блок">
        <input
          type="checkbox"
          checked={item.autoFit !== false}
          onChange={(event) => onPatch({ autoFit: event.target.checked }, "Автоподгонка")}
          className="accent-[#7c9cff]"
        />
        авто
      </label>
      {editing && (
        <button className="btn btn-primary ml-auto h-6 px-2 text-[10px]" onClick={onDone}>
          <Check size={12} /> Готово
        </button>
      )}
    </div>
  );
}
