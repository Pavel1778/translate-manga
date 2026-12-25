import { useEffect, useState, type ReactNode } from "react";
import {
  AlignCenter,
  AlignLeft,
  AlignRight,
  Bold,
  Italic,
  SlidersHorizontal,
  Underline,
} from "lucide-react";
import { cursorStore } from "../../lib/readouts";
import { DEFAULT_GRADIENT, sanitizeGradient } from "../../lib/gradient";
import type { Item, ShapeStyle, TextItem, TextStyle } from "../../types";

interface Props {
  selectedItem: Item | null;
  selectedCount: number;
  fonts: string[];
  textStyle: TextStyle;
  setTextStyle: (style: TextStyle) => void;
  shapeStyle: ShapeStyle;
  setShapeStyle: (style: ShapeStyle) => void;
  onPatch: (id: string, patch: Record<string, unknown>, label: string) => void;
  docSize: { width: number; height: number } | null;
  pageCount: number;
  activePage: number;
  zoom: number;
  selection: { x: number; y: number; w: number; h: number } | null;
}

function Section({ title, children }: { title: string; children: ReactNode }) {
  return (
    <section className="space-y-2 border-b border-line px-2.5 py-2.5">
      <div className="panel-title">{title}</div>
      {children}
    </section>
  );
}

function Row({ label, children }: { label: string; children: ReactNode }) {
  return (
    <label className="flex items-center justify-between gap-2 text-[11px]">
      <span className="shrink-0 text-muted">{label}</span>
      <span className="flex min-w-0 flex-1 items-center justify-end gap-1">{children}</span>
    </label>
  );
}

function NumberField({
  value,
  onCommit,
  min,
  max,
  step = 1,
  suffix,
}: {
  value: number;
  onCommit: (value: number) => void;
  min?: number;
  max?: number;
  step?: number;
  suffix?: string;
}) {
  const [draft, setDraft] = useState(String(Math.round(value * 10) / 10));
  useEffect(() => {
    setDraft(String(Math.round(value * 10) / 10));
  }, [value]);
  const commit = () => {
    const parsed = Number(draft.replace(",", "."));
    if (Number.isFinite(parsed)) {
      onCommit(Math.min(max ?? Number.MAX_SAFE_INTEGER, Math.max(min ?? -Number.MAX_SAFE_INTEGER, parsed)));
    } else {
      setDraft(String(value));
    }
  };
  return (
    <span className="flex items-center gap-1">
      <input
        className="field h-6 w-[74px] px-1.5 py-0 text-right text-[11px]"
        value={draft}
        inputMode="decimal"
        step={step}
        onChange={(event) => setDraft(event.target.value)}
        onBlur={commit}
        onKeyDown={(event) => {
          event.stopPropagation();
          if (event.key === "Enter") commit();
          if (event.key === "Escape") setDraft(String(value));
        }}
      />
      {suffix ? <span className="text-[10px] text-muted">{suffix}</span> : null}
    </span>
  );
}

function ColorField({
  value,
  onChange,
}: {
  value: string;
  onChange: (value: string) => void;
}) {
  return (
    <span className="flex items-center gap-1">
      <input
        type="color"
        value={value}
        onChange={(event) => onChange(event.target.value)}
        className="h-6 w-8 cursor-pointer rounded border border-line bg-transparent"
      />
      <span className="font-mono text-[10px] uppercase text-muted">{value}</span>
    </span>
  );
}

function RangeField({
  value,
  onChange,
  min = 0,
  max = 1,
  step = 0.01,
}: {
  value: number;
  onChange: (value: number) => void;
  min?: number;
  max?: number;
  step?: number;
}) {
  const [draft, setDraft] = useState(value);
  useEffect(() => setDraft(value), [value]);
  return (
    <span className="flex flex-1 items-center gap-1">
      <input
        type="range"
        min={min}
        max={max}
        step={step}
        value={draft}
        onChange={(event) => setDraft(Number(event.target.value))}
        onPointerUp={() => onChange(draft)}
        onKeyUp={() => onChange(draft)}
        className="flex-1 accent-[#7c9cff]"
      />
      <span className="w-9 text-right text-[10px] text-muted">
        {Math.round(draft * 100)}%
      </span>
    </span>
  );
}

export default function PropertiesPanel({
  selectedItem,
  selectedCount,
  fonts,
  textStyle,
  setTextStyle,
  shapeStyle,
  setShapeStyle,
  onPatch,
  docSize,
  pageCount,
  activePage,
  zoom,
  selection,
}: Props) {
  const cursor = cursorStore.useValue();
  // Gradient controls only make sense for shapes; both are derived from the
  // current item so switching selection never shows stale values.
  const currentGradient =
    selectedItem && selectedItem.kind !== "text"
      ? sanitizeGradient(selectedItem.gradient)
      : null;
  const gradientEnabled = currentGradient !== null;
  const gradientAngle = currentGradient?.angle ?? DEFAULT_GRADIENT.angle;

  if (!selectedItem) {
    return (
      <div className="h-full overflow-y-auto text-[11px]">
        <Section title="Документ">
          <Row label="Размер">
            <span className="font-mono text-[11px] text-body">
              {docSize ? `${docSize.width} × ${docSize.height} px` : "—"}
            </span>
          </Row>
          <Row label="Страницы">
            <span className="text-body">{pageCount || "—"}</span>
          </Row>
          <Row label="Активная">
            <span className="text-body">{pageCount ? `${activePage + 1} / ${pageCount}` : "—"}</span>
          </Row>
          <Row label="Масштаб">
            <span className="text-body">{Math.round(zoom * 100)}%</span>
          </Row>
          <Row label="Курсор">
            <span className="font-mono text-body">
              {cursor.x}, {cursor.y}
            </span>
          </Row>
          {selection ? (
            <Row label="Выделение">
              <span className="font-mono text-body">
                {Math.round(selection.w)} × {Math.round(selection.h)}
              </span>
            </Row>
          ) : null}
        </Section>
        <Section title="Инструмент">
          <div className="text-[11px] leading-relaxed text-muted">
            Выберите объект на холсте, чтобы увидеть его свойства. Настройки инструмента —
            во вкладке «Инструмент».
          </div>
        </Section>
      </div>
    );
  }

  const isText = selectedItem.kind === "text";
  const text = selectedItem as TextItem;
  const patch = (value: Record<string, unknown>, label: string) =>
    onPatch(selectedItem.id, value, label);

  return (
    <div className="h-full overflow-y-auto text-[11px]">
      <Section title={isText ? "Текстовый блок" : "Фигура"}>
        <div className="flex items-center gap-1.5">
          <SlidersHorizontal size={12} className="text-accent" />
          <span className="truncate text-body">
            {selectedItem.name || (isText ? text.text.slice(0, 40) || "Текст" : selectedItem.kind)}
          </span>
          {selectedCount > 1 && (
            <span className="ml-auto rounded bg-accent/15 px-1 text-[9px] text-accent">
              +{selectedCount - 1}
            </span>
          )}
        </div>
        <div className="grid grid-cols-2 gap-1.5">
          <Row label="X">
            <NumberField value={selectedItem.x} onCommit={(value) => patch({ x: value }, "Позиция")} />
          </Row>
          <Row label="Y">
            <NumberField value={selectedItem.y} onCommit={(value) => patch({ y: value }, "Позиция")} />
          </Row>
          <Row label="Ш">
            <NumberField value={selectedItem.w} min={4} onCommit={(value) => patch({ w: value }, "Размер")} />
          </Row>
          <Row label="В">
            <NumberField value={selectedItem.h} min={4} onCommit={(value) => patch({ h: value }, "Размер")} />
          </Row>
          <Row label="Поворот">
            <NumberField
              value={selectedItem.rotation}
              onCommit={(value) => patch({ rotation: value }, "Поворот")}
              suffix="°"
            />
          </Row>
          <Row label="Прозр.">
            <RangeField
              value={selectedItem.opacity ?? 1}
              onChange={(value) => patch({ opacity: value }, "Прозрачность")}
            />
          </Row>
        </div>
      </Section>

      {isText ? (
        <>
          <Section title="Текст">
            <Row label="Шрифт">
              <select
                className="field h-6 min-w-0 flex-1 px-1 py-0 text-[11px]"
                value={text.fontFamily}
                onChange={(event) => patch({ fontFamily: event.target.value }, "Шрифт")}
              >
                {fonts.map((font) => (
                  <option key={font} value={font}>
                    {font}
                  </option>
                ))}
              </select>
            </Row>
            <Row label="Размер">
              <NumberField
                value={text.fontSize}
                min={6}
                max={240}
                onCommit={(value) => patch({ fontSize: value }, "Размер шрифта")}
                suffix="pt"
              />
            </Row>
            <div className="flex items-center gap-1">
              {(
                [
                  ["bold", Bold, "Жирный (Ctrl+B)"],
                  ["italic", Italic, "Курсив (Ctrl+I)"],
                  ["underline", Underline, "Подчёркивание (Ctrl+U)"],
                ] as const
              ).map(([key, Icon, title]) => {
                const value = key === "underline" ? text.underline === true : text[key] === true;
                return (
                  <button
                    key={key}
                    className={`icon-btn h-7 w-7 ${value ? "icon-btn-active" : ""}`}
                    title={title}
                    onClick={() => patch({ [key]: !value }, "Формат текста")}
                  >
                    <Icon size={14} />
                  </button>
                );
              })}
              <div className="mx-1 h-5 w-px bg-line" />
              {(
                [
                  ["left", AlignLeft, "По левому краю"],
                  ["center", AlignCenter, "По центру"],
                  ["right", AlignRight, "По правому краю"],
                ] as const
              ).map(([align, Icon, title]) => (
                <button
                  key={align}
                  className={`icon-btn h-7 w-7 ${text.align === align ? "icon-btn-active" : ""}`}
                  title={title}
                  onClick={() => patch({ align }, "Выравнивание")}
                >
                  <Icon size={14} />
                </button>
              ))}
              <div className="mx-1 h-5 w-px bg-line" />
              <button
                className={`icon-btn h-7 px-2 text-[11px] ${
                  (text.direction ?? "horizontal") === "horizontal" ? "icon-btn-active" : ""
                }`}
                title="Горизонтальный текст"
                onClick={() => {
                  patch({ direction: "horizontal" }, "Направление текста");
                  setTextStyle({ ...textStyle, direction: "horizontal" });
                }}
              >
                Г
              </button>
              <button
                className={`icon-btn h-7 px-2 text-[11px] ${
                  text.direction === "vertical" ? "icon-btn-active" : ""
                }`}
                title="Вертикальный текст"
                onClick={() => {
                  patch({ direction: "vertical" }, "Направление текста");
                  setTextStyle({ ...textStyle, direction: "vertical" });
                }}
              >
                В
              </button>
            </div>
            <Row label="Цвет">
              <ColorField value={text.color} onChange={(value) => patch({ color: value }, "Цвет текста")} />
            </Row>
            <Row label="Обводка">
              <ColorField
                value={text.strokeColor}
                onChange={(value) => patch({ strokeColor: value }, "Цвет обводки")}
              />
            </Row>
            <Row label="Толщина">
              <NumberField
                value={text.strokeWidth}
                min={0}
                max={40}
                onCommit={(value) => patch({ strokeWidth: value }, "Толщина обводки")}
                suffix="px"
              />
            </Row>
            <Row label="Фон">
              <ColorField value={text.bgColor} onChange={(value) => patch({ bgColor: value }, "Цвет фона")} />
            </Row>
            <Row label="Прозр. фона">
              <RangeField
                value={text.bgAlpha / 255}
                onChange={(value) => patch({ bgAlpha: Math.round(value * 255) }, "Прозрачность фона")}
              />
            </Row>
            <Row label="Отступ">
              <NumberField
                value={text.padding ?? 10}
                min={0}
                max={80}
                onCommit={(value) => patch({ padding: value }, "Внутренний отступ")}
                suffix="px"
              />
            </Row>
            <Row label="Межстроч.">
              <NumberField
                value={text.lineSpacing}
                min={0.6}
                max={3}
                step={0.05}
                onCommit={(value) => patch({ lineSpacing: value }, "Межстрочный интервал")}
              />
            </Row>
            <Row label="Трекинг">
              <NumberField
                value={text.letterSpacing ?? 0}
                min={-5}
                max={20}
                onCommit={(value) => patch({ letterSpacing: value }, "Межбуквенное расстояние")}
              />
            </Row>
            <Row label="Верт. выр.">
              <select
                className="field h-6 px-1 py-0 text-[11px]"
                value={text.verticalAlign ?? "middle"}
                onChange={(event) =>
                  patch({ verticalAlign: event.target.value }, "Вертикальное выравнивание")
                }
              >
                <option value="top">Сверху</option>
                <option value="middle">По центру</option>
                <option value="bottom">Снизу</option>
              </select>
            </Row>
            <label className="flex items-center gap-2 text-[11px] text-body">
              <input
                type="checkbox"
                checked={text.autoFit !== false}
                onChange={(event) => patch({ autoFit: event.target.checked }, "Автоподгонка")}
                className="accent-[#7c9cff]"
              />
              Автоматически подгонять текст под блок
            </label>
          </Section>
          <Section title="Стиль по умолчанию">
            <div className="text-[10px] leading-relaxed text-muted">
              Кнопка ниже применяет текущий стиль панели «Инструмент» ко всем новым блокам.
            </div>
            <button
              className="btn h-7 w-full text-[10px]"
              onClick={() => setTextStyle({ ...textStyle, fontFamily: text.fontFamily, fontSize: text.fontSize })}
            >
              Взять шрифт из выделения
            </button>
          </Section>
        </>
      ) : (
        <Section title="Фигура">
          <Row label="Заливка">
            <ColorField value={shapeStyle.fill} onChange={(value) => setShapeStyle({ ...shapeStyle, fill: value })} />
          </Row>
          <Row label="Градиент">
            <div className="flex items-center gap-1">
              <button
                className={`btn h-6 px-2 text-[10px] ${gradientEnabled ? "btn-primary" : ""}`}
                onClick={() =>
                  onPatch(
                    selectedItem.id,
                    { gradient: gradientEnabled ? null : DEFAULT_GRADIENT },
                    "Градиент фигуры"
                  )
                }
              >
                {gradientEnabled ? "Выключить" : "Включить"}
              </button>
              <input
                type="number"
                className="field h-6 w-14 px-1 text-right text-[10px]"
                disabled={!gradientEnabled}
                value={Math.round(gradientAngle)}
                onChange={(event) =>
                  onPatch(
                    selectedItem.id,
                    {
                      gradient: {
                        ...(gradientEnabled ? currentGradient! : DEFAULT_GRADIENT),
                        angle: Number(event.target.value) || 0,
                      },
                    },
                    "Угол градиента"
                  )
                }
              />
              <span className="text-[10px] text-muted">°</span>
            </div>
          </Row>
          {gradientEnabled && currentGradient && (
            <>
              <Row label="От">
                <ColorField
                  value={currentGradient.stops[0]?.color ?? "#ffffff"}
                  onChange={(color) =>
                    onPatch(
                      selectedItem.id,
                      {
                        gradient: {
                          ...currentGradient,
                          stops: currentGradient.stops.map((stop, index) =>
                            index === 0 ? { ...stop, color } : stop
                          ),
                        },
                      },
                      "Цвет градиента"
                    )
                  }
                />
              </Row>
              <Row label="До">
                <ColorField
                  value={currentGradient.stops[currentGradient.stops.length - 1]?.color ?? "#000000"}
                  onChange={(color) =>
                    onPatch(
                      selectedItem.id,
                      {
                        gradient: {
                          ...currentGradient,
                          stops: currentGradient.stops.map((stop, index) =>
                            index === currentGradient.stops.length - 1
                              ? { ...stop, color }
                              : stop
                          ),
                        },
                      },
                      "Цвет градиента"
                    )
                  }
                />
              </Row>
            </>
          )}
          <Row label="Обводка">
            <ColorField
              value={shapeStyle.stroke}
              onChange={(value) => setShapeStyle({ ...shapeStyle, stroke: value })}
            />
          </Row>
          <Row label="Толщина">
            <NumberField
              value={shapeStyle.strokeWidth}
              min={0}
              max={60}
              onCommit={(value) => setShapeStyle({ ...shapeStyle, strokeWidth: value })}
            />
          </Row>
          <Row label="Радиус">
            <NumberField
              value={shapeStyle.radius}
              min={0}
              max={200}
              onCommit={(value) => setShapeStyle({ ...shapeStyle, radius: value })}
            />
          </Row>
          <button
            className="btn h-7 w-full text-[10px]"
            onClick={() =>
              patch(
                {
                  fill: shapeStyle.fill,
                  stroke: shapeStyle.stroke,
                  strokeWidth: shapeStyle.strokeWidth,
                  radius: shapeStyle.radius,
                },
                "Стиль фигуры"
              )
            }
          >
            Применить стиль к фигуре
          </button>
        </Section>
      )}
    </div>
  );
}
