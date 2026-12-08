import { fireEvent, render, screen } from "@testing-library/react";
import { describe, expect, it, vi } from "vitest";
import PagesPanel from "./PagesPanel";
import type { PageInfo } from "../../types";

const pages: PageInfo[] = [
  {
    index: 0,
    name: "001.jpg",
    path: "/chapter/001.jpg",
    width: 800,
    height: 1200,
    y: 0,
    format: "JPEG",
    extension_mismatch: false,
  },
  {
    index: 1,
    name: "002.jpg",
    path: "/chapter/002.jpg",
    width: 800,
    height: 1200,
    y: 1200,
    format: "JPEG",
    extension_mismatch: true,
  },
];

const renderPanel = (overrides: Partial<Parameters<typeof PagesPanel>[0]> = {}) => {
  const props = {
    pages,
    activeIndex: 0,
    onSelect: vi.fn(),
    onRotate: vi.fn(),
    onFlip: vi.fn(),
    onTrim: vi.fn(),
    onDelete: vi.fn(),
    onMove: vi.fn(),
    onSplit: vi.fn(),
    onMerge: vi.fn(),
    selectedIndices: [],
    onSelectedChange: vi.fn(),
    ...overrides,
  };
  render(<PagesPanel {...props} />);
  return props;
};

describe("PagesPanel", () => {
  it("toggles recursive import for the next chapter", () => {
    const onRecursiveChange = vi.fn();
    renderPanel({ recursive: false, onRecursiveChange });
    fireEvent.click(screen.getByLabelText("Импортировать подпапки"));
    expect(onRecursiveChange).toHaveBeenCalledWith(true);
  });

  it("shows import errors and warnings", () => {
    renderPanel({ errors: ["Битый файл"], warnings: ["Формат не совпадает"] });
    expect(screen.getByText("Битый файл")).toBeTruthy();
    expect(screen.getByText("Формат не совпадает")).toBeTruthy();
  });

  it("selects pages for merging", () => {
    const onSelectedChange = vi.fn();
    renderPanel({ onSelectedChange });
    fireEvent.click(screen.getAllByTitle("Выбрать для объединения")[1]);
    expect(onSelectedChange).toHaveBeenCalledWith([1]);
  });
});
