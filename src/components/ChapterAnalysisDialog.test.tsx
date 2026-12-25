import { fireEvent, render, screen, waitFor } from "@testing-library/react";
import { beforeEach, describe, expect, it, vi } from "vitest";
import ChapterAnalysisDialog from "./ChapterAnalysisDialog";
import { analyzeChapter } from "../lib/api";

vi.mock("../lib/api", () => ({
  analyzeChapter: vi.fn(),
}));
vi.mock("@tauri-apps/plugin-dialog", () => ({
  open: vi.fn(async () => "/tmp/chapter"),
}));

const mockedAnalyze = vi.mocked(analyzeChapter);

const report = {
  pages: 2,
  stripWidth: 40,
  stripHeight: 60,
  chapterMapValid: true,
  chapterMapError: null,
  kinds: { Comic: 2 },
  proposals: 1,
  note: "Предложения обрезки не применяются; защищённые области неизвестны без OCR.",
  pagesDetail: [
    {
      index: 0,
      name: "001.png",
      width: 40,
      height: 30,
      kind: "Comic",
      kindConfidence: 0.5,
      crop: { x: 0, y: 0, w: 40, h: 30, removedFraction: 0.1 },
      cropReason: "uniform border removed",
      cropConfidence: 0.7,
    },
    {
      index: 1,
      name: "002.png",
      width: 40,
      height: 30,
      kind: "Comic",
      kindConfidence: 0.5,
      crop: null,
      cropReason: "no meaningful border",
      cropConfidence: 0,
    },
  ],
};

describe("ChapterAnalysisDialog", () => {
  beforeEach(() => {
    vi.clearAllMocks();
  });

  it("runs the analysis and shows proposals without applying them", async () => {
    mockedAnalyze.mockResolvedValue(report);
    render(<ChapterAnalysisDialog onClose={vi.fn()} />);
    fireEvent.click(screen.getByText("Выбрать…"));
    await waitFor(() =>
      expect(
        (screen.getByPlaceholderText("Папка с главой") as HTMLInputElement).value
      ).toBe("/tmp/chapter")
    );
    fireEvent.click(screen.getByText("Анализировать"));
    expect(await screen.findByText("корректна")).toBeTruthy();
    expect(mockedAnalyze).toHaveBeenCalledWith("/tmp/chapter");
    expect(screen.getByText(/40×30/)).toBeTruthy();
    expect(screen.getByText(/не применяются/)).toBeTruthy();
    expect(screen.getByText(/no meaningful border/)).toBeTruthy();
  });

  it("shows the backend error", async () => {
    mockedAnalyze.mockRejectedValue("нет папки");
    render(<ChapterAnalysisDialog onClose={vi.fn()} />);
    fireEvent.click(screen.getByText("Выбрать…"));
    await waitFor(() =>
      expect(
        (screen.getByPlaceholderText("Папка с главой") as HTMLInputElement).value
      ).toBe("/tmp/chapter")
    );
    fireEvent.click(screen.getByText("Анализировать"));
    expect(await screen.findByText("нет папки")).toBeTruthy();
  });
});
