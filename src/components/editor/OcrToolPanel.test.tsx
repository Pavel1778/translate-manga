import { fireEvent, render, screen } from "@testing-library/react";
import { describe, expect, it, vi } from "vitest";
import OcrToolPanel from "./OcrToolPanel";
import type { OcrRegionResult, OcrStatus } from "../../types";

const status: OcrStatus = {
  available: true,
  version: "tesseract 5",
  languages: ["chi_sim", "eng", "rus"],
  error: null,
};

const result: OcrRegionResult = {
  text: "你好世界",
  lines: [{ x: 0, y: 0, w: 1, h: 0.3, text: "你好世界", confidence: 90 }],
  confidence: 90,
  width: 200,
  height: 80,
  language: "chi_sim",
  empty: false,
  elapsedMs: 42,
};

const baseProps = () => ({
  status,
  hasSelection: true,
  result,
  busy: false,
  error: null as string | null,
  language: "chi_sim",
  text: "你好世界",
  onLanguageChange: vi.fn(),
  onRun: vi.fn(),
  onClear: vi.fn(),
  onTextChange: vi.fn(),
  onCopy: vi.fn(),
  onInsertText: vi.fn(),
  onAddRegion: vi.fn(),
  onTranslate: vi.fn(),
  notify: vi.fn(),
});

describe("OcrToolPanel", () => {
  it("shows the controlled text and reports edits", () => {
    const props = baseProps();
    render(<OcrToolPanel {...props} />);
    const area = screen.getByPlaceholderText(/распознанный текст/i) as HTMLTextAreaElement;
    expect(area.value).toBe("你好世界");
    fireEvent.change(area, { target: { value: "你好世界 EDITED" } });
    expect(props.onTextChange).toHaveBeenCalledWith("你好世界 EDITED");
  });

  it("sends the current (edited) text to the translator, not the raw result", () => {
    // The panel is controlled: whatever `text` holds is what the buttons use.
    const props = { ...baseProps(), text: "отредактированный текст" };
    render(<OcrToolPanel {...props} />);
    fireEvent.click(screen.getByRole("button", { name: /перевести/i }));
    expect(props.onTranslate).toHaveBeenCalledWith("отредактированный текст");
  });

  it("copies and inserts the current text", () => {
    const props = { ...baseProps(), text: "copy me" };
    render(<OcrToolPanel {...props} />);
    fireEvent.click(screen.getByRole("button", { name: /копировать/i }));
    expect(props.onCopy).toHaveBeenCalledWith("copy me");
    fireEvent.click(screen.getByRole("button", { name: /вставить на страницу/i }));
    expect(props.onInsertText).toHaveBeenCalledWith("copy me");
  });

  it("adds the current text as an OCR region", () => {
    const props = { ...baseProps(), text: "region text" };
    render(<OcrToolPanel {...props} />);
    fireEvent.click(screen.getByRole("button", { name: /в регионы/i }));
    expect(props.onAddRegion).toHaveBeenCalledWith("region text");
  });

  it("asks before replacing an edited recognition result", () => {
    const props = { ...baseProps(), text: "edited text" };
    const confirm = vi.spyOn(window, "confirm").mockReturnValue(false);
    render(<OcrToolPanel {...props} />);
    fireEvent.click(screen.getByRole("button", { name: /распознать снова/i }));
    expect(confirm).toHaveBeenCalled();
    expect(props.onRun).not.toHaveBeenCalled();
    confirm.mockRestore();
  });
});
