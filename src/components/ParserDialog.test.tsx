import { fireEvent, render, screen, waitFor } from "@testing-library/react";
import { beforeEach, describe, expect, it, vi } from "vitest";
import ParserDialog from "./ParserDialog";
import { parserDownload } from "../lib/api";

vi.mock("../lib/api", () => ({
  parserDownload: vi.fn(),
  parserCancel: vi.fn(),
}));
vi.mock("@tauri-apps/api/event", () => ({
  listen: vi.fn(async () => () => {}),
}));
vi.mock("@tauri-apps/plugin-dialog", () => ({
  open: vi.fn(async () => "/tmp/out"),
}));

const mockedDownload = vi.mocked(parserDownload);

function fillSlug() {
  fireEvent.change(
    screen.getByPlaceholderText("shaoshuaimeitianduzaichicu-bianyuewenhua"),
    { target: { value: "demo" } }
  );
}

function chooseFolder() {
  fireEvent.click(screen.getByText("Выбрать…"));
}

describe("ParserDialog", () => {
  beforeEach(() => {
    vi.clearAllMocks();
  });

  it("keeps download disabled until slug and folder are set", async () => {
    render(<ParserDialog onClose={vi.fn()} onFinished={vi.fn()} />);
    const download = screen.getByRole("button", { name: "Скачать" }) as HTMLButtonElement;
    expect(download.disabled).toBe(true);
    fillSlug();
    chooseFolder();
    await waitFor(() => expect(download.disabled).toBe(false));
  });

  it("passes the request and reports the finished download", async () => {
    mockedDownload.mockResolvedValue({
      dryRun: false,
      chapters: [70],
      results: [
        {
          chapter: 70,
          saved: 2,
          skipped: 0,
          failed: 0,
          split: 1,
          merged: null,
          errors: [],
        },
      ],
    });
    const onFinished = vi.fn();
    const onClose = vi.fn();
    render(<ParserDialog onClose={onClose} onFinished={onFinished} />);
    fillSlug();
    chooseFolder();
    await waitFor(() =>
      expect(
        (screen.getByRole("button", { name: "Скачать" }) as HTMLButtonElement).disabled
      ).toBe(false)
    );
    fireEvent.click(screen.getByRole("button", { name: "Скачать" }));
    await waitFor(() => expect(mockedDownload).toHaveBeenCalled());
    expect(mockedDownload).toHaveBeenCalledWith(
      expect.objectContaining({
        slug: "demo",
        url: null,
        chapters: "latest:5",
        outDir: "/tmp/out",
        headed: true,
        splitTall: true,
        dryRun: false,
      })
    );
    await waitFor(() => expect(onFinished).toHaveBeenCalled());
    expect(onClose).toHaveBeenCalled();
  });

  it("shows discovered chapters for a dry run and keeps the dialog open", async () => {
    mockedDownload.mockResolvedValue({ dryRun: true, chapters: [70, 71], results: [] });
    const onFinished = vi.fn();
    const onClose = vi.fn();
    render(<ParserDialog onClose={onClose} onFinished={onFinished} />);
    fillSlug();
    chooseFolder();
    await waitFor(() =>
      expect(
        (screen.getByRole("button", { name: "Проверить" }) as HTMLButtonElement).disabled
      ).toBe(false)
    );
    fireEvent.click(screen.getByRole("button", { name: "Проверить" }));
    await waitFor(() => expect(screen.getByText(/Найдено глав: 2/)).toBeTruthy());
    expect(onFinished).not.toHaveBeenCalled();
    expect(onClose).not.toHaveBeenCalled();
  });

  it("switches to a single chapter URL", async () => {
    mockedDownload.mockResolvedValue({ dryRun: true, chapters: [70], results: [] });
    render(<ParserDialog onClose={vi.fn()} onFinished={vi.fn()} />);
    fireEvent.click(screen.getByText("По URL главы"));
    fireEvent.change(
      screen.getByPlaceholderText(
        "https://www.twmanga.com/comic/chapter/…/0_70.html"
      ),
      { target: { value: "https://www.twmanga.com/comic/chapter/demo/0_70.html" } }
    );
    chooseFolder();
    await waitFor(() =>
      expect(
        (screen.getByRole("button", { name: "Проверить" }) as HTMLButtonElement).disabled
      ).toBe(false)
    );
    fireEvent.click(screen.getByRole("button", { name: "Проверить" }));
    await waitFor(() => expect(mockedDownload).toHaveBeenCalled());
    expect(mockedDownload).toHaveBeenCalledWith(
      expect.objectContaining({
        slug: null,
        url: "https://www.twmanga.com/comic/chapter/demo/0_70.html",
        chapters: null,
      })
    );
  });
});
