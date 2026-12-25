import { fireEvent, render, screen } from "@testing-library/react";
import { describe, expect, it, vi } from "vitest";
import type { OcrRegion, TranslationItem } from "../types";
import TranslationPanel from "./TranslationPanel";

const region: OcrRegion = {
  id: "r1",
  pageIndex: 0,
  x: 0,
  y: 0,
  w: 100,
  h: 40,
  text: "你好",
  confidence: 90,
  language: "chi_sim",
  order: 0,
};

const translation: TranslationItem = {
  id: "t1",
  regionId: "r1",
  itemId: null,
  source: "你好",
  target: "Привет",
  status: "translated",
  updatedAt: 0,
};

const setup = (overrides: Partial<Parameters<typeof TranslationPanel>[0]> = {}) => {
  const props = {
    translations: [translation],
    regions: [region],
    glossary: [],
    pageIndex: 0,
    busy: false,
    progress: null,
    onTranslate: vi.fn(),
    onCancel: vi.fn(),
    onUpdateTarget: vi.fn(),
    onGlossaryChange: vi.fn(),
    onInsertText: vi.fn(),
    onOpenOcr: vi.fn(),
    ...overrides,
  };
  render(<TranslationPanel {...props} />);
  return props;
};

describe("TranslationPanel", () => {
  it("shows translations and marks manual edits", () => {
    const props = setup();
    const input = screen.getByDisplayValue("Привет");
    fireEvent.change(input, { target: { value: "Здравствуй" } });
    expect(props.onUpdateTarget).toHaveBeenCalledWith("t1", "Здравствуй");
  });

  it("translates pending items only, passing OCR region ids", () => {
    const secondRegion: OcrRegion = { ...region, id: "r2", text: "再见", order: 1 };
    const props = setup({
      regions: [region, secondRegion],
      translations: [
        translation,
        { ...translation, id: "t2", regionId: "r2", status: "pending", target: "" },
      ],
    });
    fireEvent.click(screen.getByText(/Перевести ожидающие/));
    expect(props.onTranslate).toHaveBeenCalledWith(["r2"]);
  });

  it("skips excluded regions in the translate queue", () => {
    const excluded: OcrRegion = { ...region, id: "r3", excluded: true };
    setup({
      regions: [region, excluded],
      translations: [
        translation,
        { ...translation, id: "t3", regionId: "r3", status: "pending", target: "" },
      ],
    });
    const button = screen.getByText(/Перевести ожидающие/).closest("button");
    expect(button?.disabled).toBe(true);
  });

  it("adds glossary entries", () => {
    const props = setup();
    fireEvent.change(screen.getByPlaceholderText("Оригинал"), { target: { value: "你好" } });
    fireEvent.change(screen.getByPlaceholderText("Перевод"), { target: { value: "Привет" } });
    fireEvent.click(screen.getByTitle("Добавить в глоссарий"));
    expect(props.onGlossaryChange).toHaveBeenCalledWith([{ source: "你好", target: "Привет" }]);
  });
});
