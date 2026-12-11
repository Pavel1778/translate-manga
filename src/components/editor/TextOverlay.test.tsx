import { fireEvent, render, screen, waitFor } from "@testing-library/react";
import { describe, expect, it, vi } from "vitest";
import TextOverlay from "./TextOverlay";
import type { TextItem } from "../../types";

const item: TextItem = {
  id: "text-1",
  kind: "text",
  x: 100,
  y: 50,
  w: 200,
  h: 80,
  rotation: 0,
  text: "Привет",
  fontFamily: "DejaVu Sans",
  fontSize: 20,
  bold: false,
  italic: false,
  color: "#111111",
  strokeColor: "#ffffff",
  strokeWidth: 0,
  shadow: false,
  align: "left",
  lineSpacing: 1.2,
  bgColor: "#ffffff",
  bgAlpha: 0,
  layer: "text",
};

const setup = () => {
  const onChange = vi.fn();
  const onCommit = vi.fn();
  const onCancel = vi.fn();
  const onToggleFormat = vi.fn();
  render(
    <TextOverlay
      item={item}
      pan={{ x: 10, y: 20 }}
      zoom={2}
      onChange={onChange}
      onCommit={onCommit}
      onCancel={onCancel}
      onToggleFormat={onToggleFormat}
    />
  );
  const textarea = screen.getByPlaceholderText("Введите текст…") as HTMLTextAreaElement;
  return { textarea, onChange, onCommit, onCancel, onToggleFormat };
};

describe("TextOverlay", () => {
  it("renders the current text and focuses the field", async () => {
    const { textarea } = setup();
    expect(textarea.value).toBe("Привет");
    await waitFor(() => expect(document.activeElement).toBe(textarea));
  });

  it("positions the editor with pan and zoom", () => {
    const { textarea } = setup();
    const wrapper = textarea.parentElement as HTMLElement;
    expect(wrapper.style.left).toBe("210px");
    expect(wrapper.style.top).toBe("120px");
    expect(wrapper.style.width).toBe("400px");
    expect(wrapper.style.height).toBe("160px");
  });

  it("reports every change", () => {
    const { textarea, onChange } = setup();
    fireEvent.change(textarea, { target: { value: "Новый текст" } });
    expect(onChange).toHaveBeenCalledWith("Новый текст");
  });

  it("Enter does not close the editor, Ctrl+Enter commits", () => {
    const { textarea, onCommit } = setup();
    fireEvent.keyDown(textarea, { key: "Enter" });
    expect(onCommit).not.toHaveBeenCalled();
    fireEvent.keyDown(textarea, { key: "Enter", ctrlKey: true });
    expect(onCommit).toHaveBeenCalledTimes(1);
  });

  it("Escape cancels editing", () => {
    const { textarea, onCancel } = setup();
    fireEvent.keyDown(textarea, { key: "Escape" });
    expect(onCancel).toHaveBeenCalledTimes(1);
  });

  it("Ctrl+B/I/U toggles formatting", () => {
    const { textarea, onToggleFormat } = setup();
    fireEvent.keyDown(textarea, { key: "b", ctrlKey: true });
    fireEvent.keyDown(textarea, { key: "i", ctrlKey: true });
    fireEvent.keyDown(textarea, { key: "u", ctrlKey: true });
    expect(onToggleFormat.mock.calls.map((call) => call[0])).toEqual([
      "bold",
      "italic",
      "underline",
    ]);
  });

  it("stops key events from reaching the editor shortcuts", () => {
    const { textarea } = setup();
    const windowHandler = vi.fn();
    window.addEventListener("keydown", windowHandler);
    fireEvent.keyDown(textarea, { key: "b" });
    expect(windowHandler).not.toHaveBeenCalled();
    window.removeEventListener("keydown", windowHandler);
  });
});

describe("TextOverlay insertion", () => {
  it("does not close on the pointerdown that created it", async () => {
    const onCommit = vi.fn();
    render(
      <TextOverlay
        item={item}
        pan={{ x: 0, y: 0 }}
        zoom={1}
        onChange={vi.fn()}
        onCommit={onCommit}
        onCancel={vi.fn()}
        onToggleFormat={vi.fn()}
      />
    );
    fireEvent.pointerDown(document.body);
    expect(onCommit).not.toHaveBeenCalled();
    await new Promise((resolve) => window.setTimeout(resolve, 5));
    fireEvent.pointerDown(document.body);
    expect(onCommit).toHaveBeenCalledTimes(1);
  });
});
