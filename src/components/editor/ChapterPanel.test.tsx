import { fireEvent, render, screen } from "@testing-library/react";
import { describe, expect, it, vi } from "vitest";
import ChapterPanel from "./ChapterPanel";
import type {
  GlossaryEntry,
  Item,
  OcrRegion,
  PageInfo,
  TextItem,
  TranslationItem,
} from "../../types";
import { BASE_TEXT_STYLE, BUILTIN_TEXT_PRESETS } from "../../lib/textPresets";

const pages: PageInfo[] = [
  {
    index: 0,
    name: "001.png",
    path: "/p/001.png",
    width: 800,
    height: 1200,
    y: 0,
    format: "png",
    extension_mismatch: false,
  },
];

const textItem: TextItem = {
  id: "item-1",
  kind: "text",
  x: 10,
  y: 20,
  w: 200,
  h: 80,
  rotation: 0,
  text: "Наруто вернулся",
  fontFamily: "DejaVu Sans",
  fontSize: 20,
  bold: false,
  italic: false,
  color: "#111111",
  strokeColor: "#ffffff",
  strokeWidth: 0,
  shadow: false,
  align: "center",
  lineSpacing: 1.2,
  bgColor: "#ffffff",
  bgAlpha: 0,
  layer: "text",
};

const items: Item[] = [textItem];

const regions: OcrRegion[] = [
  {
    id: "r1",
    pageIndex: 0,
    x: 0,
    y: 0,
    w: 100,
    h: 100,
    text: "Naruto",
    confidence: 90,
    language: "eng",
    order: 0,
  },
];

const translations: TranslationItem[] = [
  {
    id: "t1",
    regionId: "r1",
    itemId: null,
    source: "Naruto",
    target: "Наруто",
    status: "translated",
    updatedAt: 1,
  },
];

const glossary: GlossaryEntry[] = [{ source: "Naruto", target: "Наруто" }];

const setup = (overrides: Partial<Parameters<typeof ChapterPanel>[0]> = {}) => {
  const props = {
    items,
    pages,
    activePage: 0,
    selectedIds: ["item-1"],
    translations,
    regions,
    glossary,
    textStyle: BASE_TEXT_STYLE,
    presets: BUILTIN_TEXT_PRESETS,
    onFocusItem: vi.fn(),
    onFocusTranslation: vi.fn(),
    onFocusRegion: vi.fn(),
    onReplace: vi.fn(() => 2),
    onApplyStyle: vi.fn(() => 1),
    onApplyPreset: vi.fn(() => 1),
    onSavePreset: vi.fn((name: string) => ({
      id: "custom:test",
      name,
      style: BASE_TEXT_STYLE,
    })),
    onDeletePreset: vi.fn(),
    onApplyGlossary: vi.fn(() => 1),
    onInsertAllTranslations: vi.fn(() => 1),
    onGoToPage: vi.fn(),
    ...overrides,
  };
  render(<ChapterPanel {...props} />);
  return props;
};

describe("ChapterPanel", () => {
  it("shows chapter readiness and text statistics", () => {
    setup();
    expect(screen.getByText(/Переведено 1 из 1/)).toBeTruthy();
    expect(screen.getAllByText("100%").length).toBeGreaterThan(0);
    expect(screen.getByText("Текстовых блоков: 1")).toBeTruthy();
    expect(screen.getByText("Вставлено в текст: 0")).toBeTruthy();
  });

  it("searches text items and focuses a result", () => {
    const props = setup();
    fireEvent.change(screen.getByPlaceholderText("Найти…"), {
      target: { value: "Наруто" },
    });
    const snippet = screen.getByText(/Наруто вернулся/);
    fireEvent.click(snippet);
    expect(props.onFocusItem).toHaveBeenCalledWith("item-1");
  });

  it("passes replace options and reports the count", () => {
    const props = setup();
    fireEvent.change(screen.getByPlaceholderText("Найти…"), {
      target: { value: "Наруто" },
    });
    fireEvent.change(screen.getByPlaceholderText("Заменить на…"), {
      target: { value: "Naruto" },
    });
    fireEvent.click(screen.getByTitle("Заменить все совпадения"));
    expect(props.onReplace).toHaveBeenCalledWith(
      "Наруто",
      "Naruto",
      "all",
      { caseSensitive: false, wholeWord: false },
      false
    );
    expect(screen.getByText("Заменено вхождений: 2")).toBeTruthy();
  });

  it("can include the OCR source in replacement", () => {
    const props = setup();
    fireEvent.change(screen.getByPlaceholderText("Найти…"), {
      target: { value: "Naruto" },
    });
    fireEvent.click(screen.getByLabelText("Оригинал"));
    fireEvent.click(screen.getByTitle("Заменить все совпадения"));
    expect(props.onReplace).toHaveBeenCalledWith(
      "Naruto",
      "",
      "all",
      { caseSensitive: false, wholeWord: false },
      true
    );
  });

  it("applies the selected preset to the chosen scope", () => {
    const props = setup();
    fireEvent.click(screen.getByText("Глава"));
    fireEvent.click(screen.getByRole("button", { name: "Применить" }));
    expect(props.onApplyPreset).toHaveBeenCalledWith(
      BUILTIN_TEXT_PRESETS[0],
      "chapter"
    );
  });

  it("saves the current style as a named preset", () => {
    const props = setup();
    fireEvent.change(screen.getByPlaceholderText("Имя нового пресета"), {
      target: { value: "Мой стиль" },
    });
    fireEvent.click(screen.getByTitle("Сохранить текущий стиль как пресет"));
    expect(props.onSavePreset).toHaveBeenCalledWith("Мой стиль", BASE_TEXT_STYLE);
  });

  it("inserts all ready translations and shows their count", () => {
    const props = setup();
    fireEvent.click(screen.getByText(/Вставить готовые переводы \(1\)/));
    expect(props.onInsertAllTranslations).toHaveBeenCalled();
    expect(screen.getByText("Вставлено переводов: 1")).toBeTruthy();
  });

  it("applies the glossary and navigates to a page", () => {
    const props = setup();
    fireEvent.click(screen.getByText(/Применить глоссарий ко всем переводам/));
    expect(props.onApplyGlossary).toHaveBeenCalled();
    fireEvent.click(screen.getByTitle("Страница 1: 1/1"));
    expect(props.onGoToPage).toHaveBeenCalledWith(0);
  });
});


describe("chapter review", () => {
  it("shows an actionable warning for a missing translation", () => {
    const props = setup({ translations: [] });
    expect(screen.getByText(/нет перевода/)).toBeTruthy();
    fireEvent.click(screen.getByRole("button", { name: /нет перевода/ }));
    expect(props.onFocusRegion).toHaveBeenCalledWith("r1");
  });

  it("paginates long review lists and can navigate to the next region", () => {
    const manyRegions = Array.from({ length: 51 }, (_, index) => ({ ...regions[0], id: `r${index}`, order: index, text: `bubble ${index}` }));
    const props = setup({ regions: manyRegions, translations: [] });
    expect(screen.queryByText("bubble 50")).toBeNull();
    fireEvent.click(screen.getByRole("button", { name: "Далее" }));
    fireEvent.click(screen.getByText("bubble 50"));
    expect(props.onFocusRegion).toHaveBeenCalledWith("r50");
  });

  it("does not claim a chapter without OCR is verified", () => {
    setup({ regions: [], translations: [] });
    expect(screen.getByText("Нет областей для проверки")).toBeTruthy();
  });
});
