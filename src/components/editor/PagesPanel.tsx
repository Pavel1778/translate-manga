import { useMemo } from "react";
import {
  ArrowDown,
  ArrowUp,
  Crop,
  FlipHorizontal2,
  FlipVertical2,
  Merge,
  RotateCcw,
  RotateCw,
  Scissors,
  Trash2,
} from "lucide-react";
import type { PageInfo } from "../../types";
import { PageThumb } from "../PageStrip";

interface Props {
  pages: PageInfo[];
  activeIndex: number;
  busy?: boolean;
  onSelect: (index: number) => void;
  onRotate: (index: number, direction: "cw" | "ccw") => void;
  onFlip: (index: number, direction: "h" | "v") => void;
  onTrim: (index: number) => void;
  onDelete: (index: number) => void;
  onMove: (from: number, to: number) => void;
  onSplit: (index: number) => void;
  onMerge: (indices: number[]) => void;
  selectedIndices: number[];
  onSelectedChange: (indices: number[]) => void;
  version?: number;
  recursive?: boolean;
  onRecursiveChange?: (value: boolean) => void;
  errors?: string[];
  warnings?: string[];
}

export default function PagesPanel({
  pages,
  activeIndex,
  busy,
  onSelect,
  onRotate,
  onFlip,
  onTrim,
  onDelete,
  onMove,
  onSplit,
  onMerge,
  selectedIndices,
  onSelectedChange,
  version,
  recursive = false,
  onRecursiveChange,
  errors = [],
  warnings = [],
}: Props) {
  const active = pages[activeIndex];
  const orderedChecked = useMemo(
    () => selectedIndices.filter((index) => index < pages.length).sort((a, b) => a - b),
    [selectedIndices, pages.length]
  );

  const toggle = (index: number) => {
    onSelectedChange(
      orderedChecked.includes(index)
        ? orderedChecked.filter((value) => value !== index)
        : [...orderedChecked, index]
    );
  };

  return (
    <div className="flex h-full flex-col text-[11px]">
      <div className="space-y-1 border-b border-line px-2 py-1.5">
        <div className="flex items-center gap-1">
          <span className="panel-title">Страницы</span>
          <span className="text-[10px] text-muted">{pages.length}</span>
          <span className="ml-auto text-[10px] text-muted">
            {active ? `${activeIndex + 1} / ${pages.length}` : "—"}
          </span>
        </div>
        <div className="flex flex-wrap gap-1">
          <button
            className="btn h-7 px-1.5"
            disabled={!active || busy}
            onClick={() => onRotate(activeIndex, "ccw")}
            title="Повернуть против часовой"
          >
            <RotateCcw size={12} />
          </button>
          <button
            className="btn h-7 px-1.5"
            disabled={!active || busy}
            onClick={() => onRotate(activeIndex, "cw")}
            title="Повернуть по часовой"
          >
            <RotateCw size={12} />
          </button>
          <button
            className="btn h-7 px-1.5"
            disabled={!active || busy}
            onClick={() => onFlip(activeIndex, "h")}
            title="Отразить по горизонтали"
          >
            <FlipHorizontal2 size={12} />
          </button>
          <button
            className="btn h-7 px-1.5"
            disabled={!active || busy}
            onClick={() => onFlip(activeIndex, "v")}
            title="Отразить по вертикали"
          >
            <FlipVertical2 size={12} />
          </button>
          <button
            className="btn h-7 px-1.5"
            disabled={!active || busy}
            onClick={() => onTrim(activeIndex)}
            title="Удалить пустые поля страницы"
          >
            <Crop size={12} />
          </button>
          <button
            className="btn h-7 px-1.5"
            disabled={!active || busy}
            onClick={() => onSplit(activeIndex)}
            title="Разрезать страницу"
          >
            <Scissors size={12} />
          </button>
          <button
            className="btn h-7 px-1.5"
            disabled={orderedChecked.length < 2 || busy}
            onClick={() => onMerge(orderedChecked)}
            title="Объединить выбранные страницы"
          >
            <Merge size={12} /> {orderedChecked.length || ""}
          </button>
          <button
            className="btn h-7 px-1.5"
            disabled={!active || pages.length < 2 || busy}
            onClick={() => onDelete(activeIndex)}
            title="Удалить страницу"
          >
            <Trash2 size={12} />
          </button>
          <button
            className="btn h-7 px-1.5"
            disabled={!active || pages.length < 2 || busy}
            onClick={() => onMove(activeIndex, activeIndex - 1)}
            title="Переместить страницу выше"
          >
            <ArrowUp size={12} />
          </button>
          <button
            className="btn h-7 px-1.5"
            disabled={!active || pages.length < 2 || busy}
            onClick={() => onMove(activeIndex, activeIndex + 1)}
            title="Переместить страницу ниже"
          >
            <ArrowDown size={12} />
          </button>
        </div>
        <div className="text-[10px] text-muted">
          Отметьте 2+ страницы галочками, чтобы объединить их.
        </div>
        <label className="flex items-center gap-1 text-[10px] text-muted">
          <input
            type="checkbox"
            checked={recursive}
            onChange={(event) => onRecursiveChange?.(event.target.checked)}
            disabled={!onRecursiveChange}
            className="accent-[#7c9cff]"
          />
          Импортировать подпапки
        </label>
        {(errors.length > 0 || warnings.length > 0) && (
          <div className="max-h-24 space-y-0.5 overflow-y-auto rounded border border-line/60 bg-panel2/40 p-1 text-[10px]">
            {errors.map((message, index) => (
              <div key={`error-${index}`} className="text-rose-400" title={message}>
                {message}
              </div>
            ))}
            {warnings.map((message, index) => (
              <div key={`warning-${index}`} className="text-amber-400" title={message}>
                {message}
              </div>
            ))}
          </div>
        )}
      </div>

      <div className="min-h-0 flex-1 space-y-1.5 overflow-y-auto p-1.5">
        {pages.map((page, index) => (
          <div key={`${page.index}-${page.path}-${index}`} className="flex items-start gap-1.5">
            <input
              type="checkbox"
              className="mt-2 accent-[#7c9cff]"
              checked={orderedChecked.includes(index)}
              onChange={() => toggle(index)}
              title="Выбрать для объединения"
            />
            <div className="min-w-0 flex-1">
              <PageThumb
                page={page}
                active={index === activeIndex}
                version={version}
                onSelect={() => onSelect(index)}
              />
            </div>
          </div>
        ))}
        {pages.length === 0 && (
          <div className="p-3 text-center text-muted">
            Откройте главу или проект, чтобы увидеть страницы.
          </div>
        )}
      </div>
    </div>
  );
}
