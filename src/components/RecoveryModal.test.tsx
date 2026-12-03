import { fireEvent, render, screen } from "@testing-library/react";
import { describe, expect, it, vi } from "vitest";
import type { RecoveryInfo } from "../types";
import RecoveryModal from "./RecoveryModal";

const info = (overrides: Partial<RecoveryInfo> = {}): RecoveryInfo => ({
  pending: true,
  autosavePath: "/data/autosave.zpproj",
  projectPath: "/projects/book.zpproj",
  savedAt: 1700000000,
  valid: true,
  reason: null,
  width: 800,
  height: 1200,
  ...overrides,
});

describe("RecoveryModal", () => {
  it("offers restore for a valid autosave", () => {
    const onRestore = vi.fn();
    render(
      <RecoveryModal
        info={info()}
        onRestore={onRestore}
        onDiscard={vi.fn()}
        onClose={vi.fn()}
      />
    );
    expect(screen.getByText("Найдено автосохранение")).toBeTruthy();
    expect(screen.getByText("800×1200")).toBeTruthy();
    fireEvent.click(screen.getByText("Восстановить"));
    expect(onRestore).toHaveBeenCalled();
  });

  it("disables restore for a corrupted autosave", () => {
    render(
      <RecoveryModal
        info={info({ valid: false, reason: "project.json повреждён" })}
        onRestore={vi.fn()}
        onDiscard={vi.fn()}
        onClose={vi.fn()}
      />
    );
    expect(screen.getByText("project.json повреждён")).toBeTruthy();
    expect((screen.getByText("Восстановить") as HTMLButtonElement).disabled).toBe(true);
  });

  it("calls discard and close handlers", () => {
    const onDiscard = vi.fn();
    const onClose = vi.fn();
    render(
      <RecoveryModal info={info()} onRestore={vi.fn()} onDiscard={onDiscard} onClose={onClose} />
    );
    fireEvent.click(screen.getByText("Удалить"));
    fireEvent.click(screen.getByText("Позже"));
    expect(onDiscard).toHaveBeenCalled();
    expect(onClose).toHaveBeenCalled();
  });
});
