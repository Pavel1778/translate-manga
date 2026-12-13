import { fireEvent, render, screen } from "@testing-library/react";
import { describe, expect, it, vi } from "vitest";
import { ClosePromptModal, ExportResultModal, RestoreWorkspaceModal, UnsavedChangesModal } from "./Modals";

describe("RestoreWorkspaceModal", () => {
  it("restores or declines a valid workspace", () => {
    const onRestore = vi.fn();
    const onDecline = vi.fn();
    render(
      <RestoreWorkspaceModal
        name="Глава 69"
        documentTitle="Глава 69"
        windowCount={3}
        reason={null}
        onRestore={onRestore}
        onDecline={onDecline}
      />
    );
    expect(screen.getByText("Глава 69")).toBeTruthy();
    expect(screen.getByText(/окон: 3/)).toBeTruthy();
    fireEvent.click(screen.getByText("Восстановить"));
    expect(onRestore).toHaveBeenCalledTimes(1);
    fireEvent.click(screen.getByText("Не сейчас"));
    expect(onDecline).toHaveBeenCalledTimes(1);
  });

  it("explains a missing document and disables restore", () => {
    const onRestore = vi.fn();
    render(
      <RestoreWorkspaceModal
        name="Глава 69"
        documentTitle="Глава 69"
        windowCount={2}
        reason="Документ «Глава 69» не открыт"
        onRestore={onRestore}
        onDecline={vi.fn()}
      />
    );
    expect(screen.getByText(/не открыт/)).toBeTruthy();
    const restore = screen.getByText("Восстановить") as HTMLButtonElement;
    expect(restore.disabled).toBe(true);
    fireEvent.click(restore);
    expect(onRestore).not.toHaveBeenCalled();
  });
});

describe("ClosePromptModal", () => {
  it("offers save, discard and cancel", () => {
    const onSave = vi.fn();
    const onDiscard = vi.fn();
    const onCancel = vi.fn();
    render(
      <ClosePromptModal
        onSave={onSave}
        onDiscard={onDiscard}
        onCancel={onCancel}
      />
    );
    fireEvent.click(screen.getByText("Сохранить и закрыть"));
    expect(onSave).toHaveBeenCalledTimes(1);
    fireEvent.click(screen.getByText("Закрыть без сохранения"));
    expect(onDiscard).toHaveBeenCalledTimes(1);
    fireEvent.click(screen.getByText("Отмена"));
    expect(onCancel).toHaveBeenCalledTimes(1);
  });

  it("disables actions while saving", () => {
    render(
      <ClosePromptModal
        busy
        onSave={vi.fn()}
        onDiscard={vi.fn()}
        onCancel={vi.fn()}
      />
    );
    expect((screen.getByText("Сохранить и закрыть") as HTMLButtonElement).disabled).toBe(
      true
    );
    expect(
      (screen.getByText("Закрыть без сохранения") as HTMLButtonElement).disabled
    ).toBe(true);
  });
});

describe("UnsavedChangesModal", () => {
  it("offers save, discard and cancel before replacing a document", () => {
    const onSave = vi.fn();
    const onDiscard = vi.fn();
    const onCancel = vi.fn();
    render(
      <UnsavedChangesModal
        action="открыть другую главу"
        onSave={onSave}
        onDiscard={onDiscard}
        onCancel={onCancel}
      />
    );
    expect(screen.getByText(/открыть другую главу/)).toBeTruthy();
    fireEvent.click(screen.getByText("Сохранить и продолжить"));
    expect(onSave).toHaveBeenCalledTimes(1);
    fireEvent.click(screen.getByText("Не сохранять"));
    expect(onDiscard).toHaveBeenCalledTimes(1);
    fireEvent.click(screen.getByText("Отмена"));
    expect(onCancel).toHaveBeenCalledTimes(1);
  });

  it("disables actions while saving", () => {
    render(
      <UnsavedChangesModal
        action="открыть проект"
        busy
        onSave={vi.fn()}
        onDiscard={vi.fn()}
        onCancel={vi.fn()}
      />
    );
    expect(
      (screen.getByText("Сохранить и продолжить") as HTMLButtonElement).disabled
    ).toBe(true);
    expect((screen.getByText("Не сохранять") as HTMLButtonElement).disabled).toBe(true);
  });
});

describe("ExportResultModal", () => {
  it("does not claim JPEG for non-JPEG exports", () => {
    render(
      <ExportResultModal
        result={{ files: ["/tmp/001.png"], zip_path: null, pages: 1, cuts: [] }}
        onOpenFolder={vi.fn()}
        onClose={vi.fn()}
      />
    );
    expect(screen.getByText(/формат и качество/)).toBeTruthy();
    expect(screen.queryByText(/JPEG с заданным/)).toBeNull();
  });
});
