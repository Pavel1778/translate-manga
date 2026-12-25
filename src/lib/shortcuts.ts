import type { Tool } from "../types";

export type ShortcutId =
  | "file.new"
  | "file.open"
  | "file.openArchive"
  | "file.openProject"
  | "file.save"
  | "file.saveAs"
  | "file.export"
  | "edit.undo"
  | "edit.redo"
  | "edit.cut"
  | "edit.copy"
  | "edit.paste"
  | "edit.selectAll"
  | "edit.duplicate"
  | "edit.group"
  | "edit.ungroup"
  | "edit.delete"
  | "edit.bold"
  | "edit.italic"
  | "edit.underline"
  | "view.split"
  | "view.theme"
  | "view.fit"
  | "view.actual"
  | "view.zoomIn"
  | "view.zoomOut"
  | "view.grid"
  | "view.compare"
  | "window.new"
  | "window.page"
  | "window.original"
  | "window.translation"
  | "window.close"
  | "window.next"
  | "window.syncZoom"
  | "window.syncPan"
  | "help.shortcuts"
  | `tool.${Tool}`;

const TOOL_KEYS: Record<string, Tool> = {
  v: "select",
  h: "hand",
  i: "pipette",
  b: "brush",
  e: "eraser",
  s: "stamp",
  j: "restore",
  g: "fill",
  r: "rect",
  l: "lasso",
  c: "crop",
  k: "split",
  o: "ocr",
  t: "text",
  u: "shape-rect",
  "1": "shape-rect",
  "2": "shape-round",
  "3": "shape-ellipse",
  "4": "line",
};

/** Any element that owns text input must never receive editor commands. */
export function isTypingTarget(target: EventTarget | null): boolean {
  const element = target as HTMLElement | null;
  if (!element) return false;
  const tag = element.tagName;
  const editableAttribute = element.getAttribute("contenteditable");
  return (
    tag === "INPUT" ||
    tag === "TEXTAREA" ||
    tag === "SELECT" ||
    element.isContentEditable === true ||
    editableAttribute === "true" ||
    editableAttribute === ""
  );
}

/**
 * Physical-key (US-layout) letter for an event, independent of the active
 * keyboard layout. `event.key` reflects the *produced character*, so on a
 * Russian layout Ctrl+Z arrives as key "я" and every letter shortcut would
 * silently fail. `event.code` is the *physical* key ("KeyZ"), so it maps back
 * to "z" regardless of layout. Falls back to `event.key` when `code` is absent
 * (synthetic events, some IMEs).
 */
export function physicalLetter(event: KeyboardEvent): string | null {
  const code = event.code;
  if (code && /^Key[A-Z]$/.test(code)) return code.slice(3).toLowerCase();
  if (code && /^Digit[0-9]$/.test(code)) return code.slice(5);
  const key = event.key;
  if (key.length === 1) return key.toLowerCase();
  return null;
}

/**
 * Resolve the character a shortcut should match. Shortcuts are bound to
 * *physical* keys, so Ctrl+Z, Ctrl+Y, Ctrl+S, tool keys (U/Г, B/И, …) and
 * Shift+R / Shift+E all work on the Russian layout and any other layout that
 * reuses the US key positions. Punctuation (\, =, +, -) has no physical letter
 * code and falls back to the produced character.
 */
function shortcutKey(event: KeyboardEvent): string {
  const physical = physicalLetter(event);
  return physical ?? event.key.toLowerCase();
}

/**
 * Central keyboard mapping. Returns `null` for keys the editor should ignore
 * (plain typing, browser shortcuts, modifier-only presses).
 */
export function shortcutFor(event: KeyboardEvent): ShortcutId | null {
  // AltGr arrives as Ctrl+Alt on many layouts; never treat it as an editor
  // shortcut, otherwise typing a special character outside a text field can
  // trigger Import/Undo/Save.
  if (event.altKey) return null;
  const ctrl = event.ctrlKey || event.metaKey;
  const key = shortcutKey(event);

  if (ctrl && !event.shiftKey && key === "n") return "file.new";
  if (ctrl && !event.shiftKey && key === "o") return "file.open";
  if (ctrl && event.shiftKey && key === "i") return "file.openArchive";
  if (ctrl && event.shiftKey && key === "o") return "file.openProject";
  if (ctrl && event.shiftKey && key === "s") return "file.saveAs";
  if (ctrl && !event.shiftKey && key === "s") return "file.save";
  if (ctrl && !event.shiftKey && key === "e") return "file.export";
  if (ctrl && event.shiftKey && key === "z") return "edit.redo";
  if (ctrl && !event.shiftKey && key === "z") return "edit.undo";
  if (ctrl && key === "y") return "edit.redo";
  if (ctrl && key === "x") return "edit.cut";
  if (ctrl && key === "c") return "edit.copy";
  if (ctrl && key === "v") return "edit.paste";
  if (ctrl && key === "a") return "edit.selectAll";
  if (ctrl && event.shiftKey && key === "d") return "view.split";
  if (ctrl && !event.shiftKey && key === "d") return "edit.duplicate";
  if (ctrl && key === "b") return "edit.bold";
  if (ctrl && key === "i") return "edit.italic";
  if (ctrl && key === "u") return "edit.underline";
  if (ctrl && event.shiftKey && key === "g") return "edit.ungroup";
  if (ctrl && !event.shiftKey && key === "g") return "edit.group";
  if (ctrl && event.shiftKey && key === "l") return "view.theme";
  if (ctrl && event.shiftKey && key === "h") return "help.shortcuts";
  // Window commands deliberately avoid Ctrl+Shift+D/G (Split View and
  // ungroup) and every plain Ctrl shortcut used by the editor.
  if (ctrl && event.shiftKey && key === "n") return "window.new";
  if (ctrl && event.shiftKey && key === "p") return "window.page";
  if (ctrl && event.shiftKey && key === "m") return "window.original";
  if (ctrl && event.shiftKey && key === "t") return "window.translation";
  if (ctrl && event.shiftKey && key === "w") return "window.close";
  if (ctrl && !event.shiftKey && event.key === "Tab") return "window.next";
  if (ctrl && event.shiftKey && key === "0") return "window.syncZoom";
  if (ctrl && event.shiftKey && key === "9") return "window.syncPan";
  if (ctrl && (key === "=" || key === "+")) return "view.zoomIn";
  if (ctrl && key === "-") return "view.zoomOut";
  if (ctrl && key === "0") return "view.fit";
  if (ctrl && key === "1") return "view.actual";
  if (ctrl && key === "'") return "view.grid";

  if (event.key === "Delete" || event.key === "Backspace") return "edit.delete";
  if (event.key === "F1") return "help.shortcuts";

  if (!ctrl && !event.altKey && !event.metaKey) {
    if (!event.shiftKey && event.key === "\\") return "view.compare";
    if (event.shiftKey && key === "e") return "tool.inpaint";
    if (event.shiftKey && key === "r") return "tool.ellipse-select";
    const tool = TOOL_KEYS[key];
    if (tool) return `tool.${tool}` as ShortcutId;
  }
  return null;
}

export interface ShortcutDescription {
  keys: string;
  label: string;
}

export const SHORTCUT_REFERENCE: ShortcutDescription[] = [
  { keys: "Ctrl+Shift+D", label: "Split View: оригинал и результат" },
  { keys: "Ctrl+Shift+N", label: "Открыть сравнение в новом окне" },
  { keys: "Ctrl+Shift+P", label: "Открыть текущую страницу в новом окне" },
  { keys: "Ctrl+Shift+M", label: "Открыть оригинал в новом окне" },
  { keys: "Ctrl+Shift+T", label: "Открыть перевод в новом окне" },
  { keys: "Ctrl+Shift+W", label: "Закрыть активное дополнительное окно" },
  { keys: "Ctrl+Tab", label: "Переключить активное окно" },
  { keys: "Ctrl+Shift+0 / Ctrl+Shift+9", label: "Синхронизация масштаба / панорамирования" },
  { keys: "Ctrl+Z", label: "Отменить" },
  { keys: "Ctrl+Shift+Z / Ctrl+Y", label: "Повторить" },
  { keys: "Ctrl+X / Ctrl+C / Ctrl+V", label: "Вырезать / копировать / вставить" },
  { keys: "Ctrl+A", label: "Выделить всё (вне текстового поля)" },
  { keys: "Ctrl+D", label: "Дублировать объект" },
  { keys: "Ctrl+G / Ctrl+Shift+G", label: "Группировать / разгруппировать" },
  { keys: "Ctrl+S / Ctrl+Shift+S", label: "Сохранить / сохранить как" },
  { keys: "Ctrl+O / Ctrl+Shift+O", label: "Открыть папку главы / проект" },
  { keys: "Ctrl+Shift+I", label: "Импорт главы из ZIP/CBZ" },
  { keys: "Ctrl+N", label: "Новый проект" },
  { keys: "Ctrl+E", label: "Экспорт" },
  { keys: "Ctrl+0 / Ctrl+1", label: "Вписать по ширине / 100%" },
  { keys: "\\", label: "Сравнить оригинал и результат" },
  { keys: "Ctrl+= / Ctrl+-", label: "Приблизить / отдалить" },
  { keys: "Space + мышь", label: "Панорамирование холста" },
  { keys: "Ctrl + колесо", label: "Масштаб под курсором" },
  { keys: "Delete", label: "Удалить выбранные объекты" },
  { keys: "Escape", label: "Отменить текущее действие" },
  { keys: "V", label: "Выбор и перемещение" },
  { keys: "H", label: "Рука" },
  { keys: "B / E / J", label: "Кисть / ластик / восстанавливающая кисть" },
  { keys: "S / G / I", label: "Штамп / заливка / пипетка" },
  { keys: "R / Shift+R / L", label: "Прямоугольник / эллипс / лассо" },
  { keys: "C / K", label: "Обрезка / разрезание" },
  { keys: "T", label: "Текст" },
  { keys: "U / 2 / 3 / 4", label: "Фигуры: прямоугольник / плашка / овал / линия" },
];
