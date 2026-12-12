import { fireEvent, render, screen, waitFor } from "@testing-library/react";
import { beforeEach, describe, expect, it, vi } from "vitest";

const offlineTranslate = vi.fn();
const offlineCancel = vi.fn().mockResolvedValue(undefined);

vi.mock("../../lib/api", () => ({
  offlineMtTranslate: (...args: unknown[]) => offlineTranslate(...args),
  offlineMtCancel: () => offlineCancel(),
  offlineMtAvailable: vi.fn().mockResolvedValue([]),
  offlineMtStatus: vi.fn().mockResolvedValue({
    modelsDir: "/tmp",
    installedPairs: [],
    readyPairs: [],
    engineAvailable: true,
  }),
  offlineMtInstall: vi.fn(),
  offlineMtRemove: vi.fn(),
  aiKeySet: vi.fn().mockResolvedValue(undefined),
  aiKeyDelete: vi.fn().mockResolvedValue(undefined),
  aiKeyStatus: vi.fn().mockResolvedValue(false),
}));

vi.mock("@tauri-apps/api/event", () => ({
  listen: vi.fn().mockResolvedValue(() => undefined),
}));

import TranslatorPanel from "./TranslatorPanel";

describe("TranslatorPanel glossary", () => {
  beforeEach(() => {
    localStorage.clear();
    offlineTranslate.mockReset().mockResolvedValue("Привет");
  });

  it("passes the chapter glossary to offline translation", async () => {
    const glossary = [{ source: "林风", target: "Линь Фэн" }];
    render(<TranslatorPanel glossary={glossary} />);
    expect(screen.getByText(/Глоссарий главы: 1/)).toBeTruthy();
    const textarea = screen.getByPlaceholderText(
      /Вставьте текст из OCR/i
    ) as HTMLTextAreaElement;
    fireEvent.change(textarea, { target: { value: "你好" } });
    fireEvent.click(
      screen.getByRole("button", { name: /Перевести Китайский → Русский/i })
    );
    await waitFor(() => expect(offlineTranslate).toHaveBeenCalled());
    expect(offlineTranslate).toHaveBeenCalledWith("zh", "ru", "你好", glossary);
  });

  it("asks the backend to stop when the user cancels", async () => {
    let finish: ((value: string) => void) | undefined;
    offlineTranslate.mockReset().mockImplementation(
      () => new Promise<string>((resolve) => {
        finish = resolve;
      })
    );
    offlineCancel.mockClear();
    render(<TranslatorPanel />);
    const textarea = screen.getByPlaceholderText(
      /Вставьте текст из OCR/i
    ) as HTMLTextAreaElement;
    fireEvent.change(textarea, { target: { value: "很长的文本" } });
    fireEvent.click(
      screen.getByRole("button", { name: /Перевести Китайский → Русский/i })
    );
    await waitFor(() => expect(offlineTranslate).toHaveBeenCalled());
    fireEvent.click(screen.getByRole("button", { name: /Отменить/i }));
    expect(offlineCancel).toHaveBeenCalled();
    expect(screen.getByText("Перевод отменён")).toBeTruthy();
    finish?.("поздний ответ");
  });
});
