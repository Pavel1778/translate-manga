import { useEffect, useState } from "react";
import {
  Crop,
  FlipHorizontal2,
  FlipVertical2,
  Maximize,
  Merge,
  RotateCcw,
  RotateCw,
  Scissors,
} from "lucide-react";
import type { PageInfo, Selection } from "../../types";

interface Props {
  docSize: { width: number; height: number } | null;
  page: PageInfo | undefined;
  activeIndex: number;
  cropRect: Selection | null;
  setCropRect: (rect: Selection | null) => void;
  cropAspect: number;
  setCropAspect: (value: number) => void;
  onApplySelectionCrop: () => void;
  onApplyStripCrop: () => void;
  onDeleteSelection: () => void;
  onClearSelection?: () => void;
  onSplit: (orientation: "horizontal" | "vertical", position: number, gap: number) => void;
  onSplitLine: (x1: number, y1: number, x2: number, y2: number, gap: number) => void;
  onPreviewSplit: (preview: { orientation: "horizontal" | "vertical"; position: number } | null) => void;
  onMerge: (indices: number[], gap: number, orientation: "horizontal" | "vertical") => void;
  selectedPageIndices: number[];
  onResizeDocument: (width: number, height: number) => void;
  onTransform: (op: "rotate90" | "rotate180" | "rotate270" | "flip-h" | "flip-v" | "trim") => void;
  busy?: boolean;
}

const ASPECTS: Array<[string, number]> = [
  ["Свободно", 0],
  ["1:1", 1],
  ["4:5", 4 / 5],
  ["2:3", 2 / 3],
  ["3:4", 3 / 4],
  ["16:9", 16 / 9],
];

function Num({
  label,
  value,
  onChange,
  min,
  max,
}: {
  label: string;
  value: number;
  onChange: (value: number) => void;
  min?: number;
  max?: number;
}) {
  const [draft, setDraft] = useState(String(value));
  useEffect(() => setDraft(String(value)), [value]);
  const commit = () => {
    const parsed = Number(draft);
    if (Number.isFinite(parsed)) {
      onChange(Math.min(max ?? Number.MAX_SAFE_INTEGER, Math.max(min ?? 0, parsed)));
    } else {
      setDraft(String(value));
    }
  };
  return (
    <label className="flex items-center justify-between gap-1 text-[11px]">
      <span className="text-muted">{label}</span>
      <input
        className="field h-6 w-[72px] px-1 py-0 text-right text-[11px]"
        value={draft}
        inputMode="numeric"
        onChange={(event) => setDraft(event.target.value)}
        onBlur={commit}
        onKeyDown={(event) => {
          event.stopPropagation();
          if (event.key === "Enter") commit();
        }}
      />
    </label>
  );
}

function Block({
  icon,
  title,
  children,
  defaultOpen = false,
}: {
  icon: React.ReactNode;
  title: string;
  children: React.ReactNode;
  defaultOpen?: boolean;
}) {
  return (
    <details open={defaultOpen} className="group border-b border-line">
      <summary className="flex cursor-pointer list-none items-center gap-1.5 px-2.5 py-2 text-[11px] font-medium text-body hover:bg-panel2/50">
        <span className="text-accent">{icon}</span>
        {title}
        <span className="ml-auto text-[10px] text-muted transition group-open:rotate-90">›</span>
      </summary>
      <div className="space-y-1.5 px-2.5 pb-2.5">{children}</div>
    </details>
  );
}

export default function PageOpsPanel({
  docSize,
  page,
  activeIndex,
  cropRect,
  setCropRect,
  cropAspect,
  setCropAspect,
  onApplySelectionCrop,
  onApplyStripCrop,
  onDeleteSelection,
  onClearSelection,
  onSplit,
  onSplitLine,
  onPreviewSplit,
  onMerge,
  selectedPageIndices,
  onResizeDocument,
  onTransform,
  busy,
}: Props) {
  const [orientation, setOrientation] = useState<"horizontal" | "vertical">("horizontal");
  const [position, setPosition] = useState(0);
  const [gap, setGap] = useState(0);
  const [lineMode, setLineMode] = useState(false);
  const [x1, setX1] = useState(0);
  const [y1, setY1] = useState(0);
  const [x2, setX2] = useState(100);
  const [y2, setY2] = useState(100);
  const [mergeOrientation, setMergeOrientation] = useState<"horizontal" | "vertical">("vertical");
  const [resizeWidth, setResizeWidth] = useState(docSize?.width ?? 0);
  const [resizeHeight, setResizeHeight] = useState(docSize?.height ?? 0);

  useEffect(() => {
    if (docSize) {
      setResizeWidth(docSize.width);
      setResizeHeight(docSize.height);
    }
  }, [docSize?.width, docSize?.height]);

  useEffect(() => {
    if (!page) return;
    setPosition(Math.round(page.height / 2));
    setX1(0);
    setY1(0);
    setX2(Math.round(page.width / 2));
    setY2(page.height);
  }, [page?.y, page?.height, page?.width]);

  return (
    <div className="h-full overflow-y-auto text-[11px]">
      <Block icon={<Crop size={12} />} title="Обрезка" defaultOpen>
        <div className="grid grid-cols-2 gap-1.5">
          <Num
            label="X"
            value={Math.round(cropRect?.x ?? 0)}
            onChange={(value) =>
              setCropRect({ x: value, y: cropRect?.y ?? 0, w: cropRect?.w ?? 0, h: cropRect?.h ?? 0 })
            }
          />
          <Num
            label="Y"
            value={Math.round(cropRect?.y ?? 0)}
            onChange={(value) =>
              setCropRect({ x: cropRect?.x ?? 0, y: value, w: cropRect?.w ?? 0, h: cropRect?.h ?? 0 })
            }
          />
          <Num
            label="Ш"
            value={Math.round(cropRect?.w ?? 0)}
            onChange={(value) =>
              setCropRect({ x: cropRect?.x ?? 0, y: cropRect?.y ?? 0, w: value, h: cropRect?.h ?? 0 })
            }
          />
          <Num
            label="В"
            value={Math.round(cropRect?.h ?? 0)}
            onChange={(value) =>
              setCropRect({ x: cropRect?.x ?? 0, y: cropRect?.y ?? 0, w: cropRect?.w ?? 0, h: value })
            }
          />
        </div>
        <label className="flex items-center justify-between gap-1">
          <span className="text-muted">Пропорции</span>
          <select
            className="field h-6 px-1 py-0 text-[11px]"
            value={String(cropAspect)}
            onChange={(event) => setCropAspect(Number(event.target.value))}
          >
            {ASPECTS.map(([label, value]) => (
              <option key={label} value={value}>
                {label}
              </option>
            ))}
          </select>
        </label>
        <div className="flex gap-1">
          <button
            className="btn btn-primary h-7 flex-1 text-[10px]"
            disabled={!cropRect || busy}
            onClick={onApplySelectionCrop}
            title="Оставить выделенное: внутри страницы — обрезать страницу, через страницы — обрезать ленту"
          >
            Оставить выделенное
          </button>
          <button
            className="btn h-7 px-2 text-[10px]"
            disabled={busy || !cropRect || cropRect.w < 4 || cropRect.h < 4}
            onClick={onDeleteSelection}
            title="Удалить выделенную полосу; если выделена вся страница — удалить страницу"
          >
            Удалить выделенное
          </button>
        </div>
        <button
          className="btn h-6 w-full text-[10px]"
          disabled={!cropRect || busy}
          onClick={onApplyStripCrop}
          title="Обрезать всю ленту по выделению: всё вне рамки удаляется, размер и место — любые"
        >
          Обрезать ленту (удалить остальное)
        </button>
        <button
          className="btn h-6 w-full text-[10px]"
          onClick={() => {
            setCropRect(null);
            onClearSelection?.();
          }}
        >
          Сбросить рамку
        </button>
      </Block>

      <Block icon={<Scissors size={12} />} title="Разрезание">
        <label className="flex items-center justify-between gap-1">
          <span className="text-muted">Режим</span>
          <select
            className="field h-6 px-1 py-0 text-[11px]"
            value={lineMode ? "line" : orientation}
            onChange={(event) => {
              const value = event.target.value;
              if (value === "line") {
                setLineMode(true);
              } else {
                setLineMode(false);
                setOrientation(value as "horizontal" | "vertical");
              }
            }}
          >
            <option value="horizontal">Горизонтально</option>
            <option value="vertical">Вертикально</option>
            <option value="line">По линии</option>
          </select>
        </label>
        {lineMode ? (
          <div className="grid grid-cols-2 gap-1.5">
            <Num label="X1" value={x1} onChange={setX1} />
            <Num label="Y1" value={y1} onChange={setY1} />
            <Num label="X2" value={x2} onChange={setX2} />
            <Num label="Y2" value={y2} onChange={setY2} />
          </div>
        ) : (
          <Num
            label={orientation === "horizontal" ? "Смещение сверху" : "Смещение слева"}
            value={position}
            onChange={(value) => {
              setPosition(value);
              onPreviewSplit({ orientation, position: (page?.y ?? 0) + value });
            }}
          />
        )}
        <Num label="Отступ, px" value={gap} onChange={setGap} />
        <div className="flex gap-1">
          <button
            className="btn h-7 flex-1 text-[10px]"
            disabled={!page || busy}
            onClick={() => {
              if (lineMode) onSplitLine(x1, y1, x2, y2, gap);
              else onSplit(orientation, position, gap);
            }}
          >
            {lineMode ? "Разрезать по линии" : "Разрезать"}
          </button>
          <button
            className="btn h-7 px-2 text-[10px]"
            disabled={!page}
            onClick={() =>
              lineMode ? onPreviewSplit(null) : onPreviewSplit({ orientation, position: (page?.y ?? 0) + position })
            }
            title="Показать линию разреза на холсте"
          >
            Линия
          </button>
        </div>
        <div className="text-[10px] leading-relaxed text-muted">
          Горизонтальный разрез делит страницу на верхнюю и нижнюю. Вертикальный —
          на левую и правую, каждая растягивается до ширины ленты.
        </div>
      </Block>

      <Block icon={<Merge size={12} />} title="Объединение">
        <label className="flex items-center justify-between gap-1">
          <span className="text-muted">Склейка</span>
          <select
            className="field h-6 px-1 py-0 text-[11px]"
            value={mergeOrientation}
            onChange={(event) => setMergeOrientation(event.target.value as "horizontal" | "vertical")}
          >
            <option value="vertical">Вертикально</option>
            <option value="horizontal">Горизонтально</option>
          </select>
        </label>
        <Num label="Отступ, px" value={gap} onChange={setGap} />
        <button
          className="btn btn-primary h-7 w-full text-[10px]"
          disabled={selectedPageIndices.length < 2 || busy}
          onClick={() => onMerge(selectedPageIndices, gap, mergeOrientation)}
        >
          Объединить ({selectedPageIndices.length || 0})
        </button>
        <div className="text-[10px] leading-relaxed text-muted">
          Отметьте соседние страницы галочками во вкладке «Страницы». Несоседние
          страницы сначала переместите рядом.
        </div>
      </Block>

      <Block icon={<Maximize size={12} />} title="Страница и изображение">
        <div className="flex flex-wrap gap-1">
          <button className="btn h-7 px-1.5" disabled={!page || busy} onClick={() => onTransform("rotate90")} title="Повернуть 90°">
            <RotateCw size={12} /> 90
          </button>
          <button className="btn h-7 px-1.5" disabled={!page || busy} onClick={() => onTransform("rotate180")} title="Повернуть 180°">
            <RotateCw size={12} /> 180
          </button>
          <button className="btn h-7 px-1.5" disabled={!page || busy} onClick={() => onTransform("rotate270")} title="Повернуть 270°">
            <RotateCcw size={12} /> 270
          </button>
          <button className="btn h-7 px-1.5" disabled={!page || busy} onClick={() => onTransform("flip-h")} title="Отразить по горизонтали">
            <FlipHorizontal2 size={12} />
          </button>
          <button className="btn h-7 px-1.5" disabled={!page || busy} onClick={() => onTransform("flip-v")} title="Отразить по вертикали">
            <FlipVertical2 size={12} />
          </button>
          <button className="btn h-7 px-1.5" disabled={!page || busy} onClick={() => onTransform("trim")} title="Удалить пустые поля страницы">
            <Crop size={12} /> Поля
          </button>
        </div>
        <div className="grid grid-cols-2 gap-1.5">
          <Num label="Ширина" value={resizeWidth} onChange={setResizeWidth} min={16} />
          <Num label="Высота" value={resizeHeight} onChange={setResizeHeight} min={16} />
        </div>
        <button
          className="btn h-7 w-full text-[10px]"
          disabled={busy || resizeWidth < 16 || resizeHeight < 16}
          onClick={() => onResizeDocument(resizeWidth, resizeHeight)}
        >
          Изменить размер изображения
        </button>
        <div className="text-[10px] text-muted">Активная страница: {activeIndex + 1}</div>
      </Block>
    </div>
  );
}
