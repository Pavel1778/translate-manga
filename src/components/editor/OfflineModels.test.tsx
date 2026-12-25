import { fireEvent, render, screen, waitFor } from "@testing-library/react";
import { beforeEach, describe, expect, it, vi } from "vitest";

const available = vi.fn();
const status = vi.fn();
const install = vi.fn();

vi.mock("../../lib/api", () => ({
  offlineMtAvailable: (...args: unknown[]) => available(...args),
  offlineMtStatus: (...args: unknown[]) => status(...args),
  offlineMtInstall: (...args: unknown[]) => install(...args),
  offlineMtRemove: vi.fn(),
}));

vi.mock("@tauri-apps/api/event", () => ({
  listen: vi.fn().mockResolvedValue(() => undefined),
}));

import OfflineModels from "./OfflineModels";

const model = (fromCode: string, toCode: string, installed = false) => ({
  fromCode,
  toCode,
  fromName: fromCode,
  toName: toCode,
  packageVersion: "1.0",
  downloadUrl: `https://example.invalid/${fromCode}_${toCode}`,
  sizeBytes: 100 * 1024 * 1024,
  installed,
  pivotsViaEnglish: fromCode !== "en" && toCode !== "en",
});

describe("OfflineModels", () => {
  beforeEach(() => {
    available.mockReset();
    status.mockReset();
    install.mockReset().mockResolvedValue(undefined);
    available.mockResolvedValue([
      model("zh", "en"),
      model("en", "ru"),
    ]);
    status.mockResolvedValue({
      modelsDir: "/tmp",
      installedPairs: [],
      readyPairs: [],
      engineAvailable: true,
    });
  });

  it("offers a one-click Chinese→Russian installation through English", async () => {
    render(<OfflineModels />);
    const button = await screen.findByRole("button", {
      name: /китайский → русский через англ/i,
    });
    fireEvent.click(button);
    await waitFor(() => expect(install).toHaveBeenCalledTimes(2));
    expect(install).toHaveBeenNthCalledWith(
      1,
      "zh",
      "en",
      "https://example.invalid/zh_en"
    );
    expect(install).toHaveBeenNthCalledWith(
      2,
      "en",
      "ru",
      "https://example.invalid/en_ru"
    );
  });

  it("shows the ready state when both pivot models are installed", async () => {
    available.mockResolvedValue([
      model("zh", "en", true),
      model("en", "ru", true),
    ]);
    status.mockResolvedValue({
      modelsDir: "/tmp",
      installedPairs: ["zh->en", "en->ru"],
      readyPairs: ["zh->ru"],
      engineAvailable: true,
    });
    render(<OfflineModels />);
    expect(
      await screen.findByText(/китайский → русский готов/i)
    ).toBeTruthy();
    expect(
      screen.queryByRole("button", { name: /китайский → русский через англ/i })
    ).toBeNull();
  });
});
