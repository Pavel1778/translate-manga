import { render, screen, fireEvent } from "@testing-library/react";
import { describe, expect, it, vi } from "vitest";
import DocumentTabs from "./DocumentTabs";
import type { DocTab } from "../lib/docTabs";

const tabs: DocTab[] = [
  { id: "a", title: "Глава 1", kind: "chapter", dirty: false },
  { id: "b", title: "Очень длинное название главы два", kind: "chapter", dirty: true },
];

describe("DocumentTabs", () => {
  it("renders nothing for a single document", () => {
    const { container } = render(
      <DocumentTabs tabs={[tabs[0]]} activeId="a" onSelect={() => {}} onClose={() => {}} />
    );
    expect(container.firstChild).toBeNull();
  });

  it("marks the active tab and dirty indicator", () => {
    render(<DocumentTabs tabs={tabs} activeId="a" onSelect={() => {}} onClose={() => {}} />);
    const rendered = screen.getAllByRole("tab");
    expect(rendered).toHaveLength(2);
    expect(rendered[0].getAttribute("aria-selected")).toBe("true");
    expect(screen.getByLabelText("Не сохранено")).toBeTruthy();
  });

  it("selects and closes tabs", () => {
    const onSelect = vi.fn();
    const onClose = vi.fn();
    render(<DocumentTabs tabs={tabs} activeId="a" onSelect={onSelect} onClose={onClose} />);
    fireEvent.click(screen.getAllByRole("tab")[1]);
    expect(onSelect).toHaveBeenCalledWith("b");
    fireEvent.click(screen.getByLabelText("Закрыть Глава 1"));
    expect(onClose).toHaveBeenCalledWith("a");
  });
});
