import { fireEvent, render, screen } from "@testing-library/react";
import { describe, expect, it, vi } from "vitest";
import type { OcrRegion, OcrStatus } from "../types";
import OcrPanel from "./OcrPanel";

const status: OcrStatus = {
  available: true,
  version: "tesseract 5.5.0",
  languages: ["chi_sim", "eng", "jpn", "rus"],
  error: null,
};

const region = (id: string, pageIndex: number, excluded = false): OcrRegion => ({
  id,
  pageIndex,
  x: 0,
  y: 0,
  w: 100,
  h: 40,
  text: id,
  confidence: 90,
  language: "chi_sim",
  order: 0,
  excluded,
});

const setup = (regions: OcrRegion[]) => {
  const props = {
    regions,
    pageIndex: 0,
    status,
    busy: false,
    progress: null,
    cleanProgress: null,
    onRunPage: vi.fn(),
    onRunChapter: vi.fn(),
    onCancel: vi.fn(),
    onUpdateRegion: vi.fn(),
    onToggleExcluded: vi.fn(),
    onSelectRegion: vi.fn(),
    selectedRegionId: null,
    onTranslate: vi.fn(),
    onCreateText: vi.fn(),
    onClean: vi.fn(),
    onClear: vi.fn(),
    onRecognizeRegions: vi.fn(),
    onDeleteRegion: vi.fn(),
    recognizeBusy: false,
    recognizeProgress: null,
    onCancelRecognize: vi.fn(),
  };
  render(<OcrPanel {...props} />);
  return props;
};

describe("OcrPanel cleaning", () => {
  it("cleans the current page while skipping excluded regions", () => {
    const props = setup([region("a", 0), region("b", 0, true), region("c", 1)]);
    fireEvent.click(screen.getByText("Очистить страницу"));
    expect(props.onClean).toHaveBeenCalledWith(["a"]);
  });

  it("cleans the whole chapter without excluded regions", () => {
    const props = setup([region("a", 0), region("b", 0, true), region("c", 1)]);
    fireEvent.click(screen.getByText("Очистить главу"));
    expect(props.onClean).toHaveBeenCalledWith(["a", "c"]);
  });

  it("toggles exclusion for a region", () => {
    const props = setup([region("a", 0)]);
    fireEvent.click(screen.getByTitle("Не очищать эту область"));
    expect(props.onToggleExcluded).toHaveBeenCalledWith("a");
  });

  it("recognizes all selected page regions", () => {
    const props = setup([region("a", 0), region("b", 0), region("c", 1)]);
    fireEvent.click(screen.getByText("Выбрать страницу"));
    fireEvent.click(screen.getByText("Распознать (2)"));
    expect(props.onRecognizeRegions).toHaveBeenCalledWith(["a", "b"]);
  });

  it("deletes a single region without touching the image", () => {
    const props = setup([region("a", 0)]);
    fireEvent.click(screen.getByTitle("Удалить эту рамку (изображение не меняется)"));
    expect(props.onDeleteRegion).toHaveBeenCalledWith("a");
  });

  it("recognizes one region from its own button", () => {
    const props = setup([region("a", 0), region("b", 0)]);
    fireEvent.click(screen.getAllByText("Распознать")[1]);
    expect(props.onRecognizeRegions).toHaveBeenCalledWith(["b"]);
  });
});
