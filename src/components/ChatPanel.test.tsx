import { render, screen } from "@testing-library/react";
import { describe, expect, it, vi } from "vitest";
import type { ProviderConfig } from "../types";
import ChatPanel from "./ChatPanel";

const provider = (kind: ProviderConfig["kind"]): ProviderConfig => ({
  id: kind,
  name: kind,
  kind,
  baseUrl: "https://example.com",
  model: "model",
});

const renderPanel = (kind: ProviderConfig["kind"], agentMode = true) =>
  render(
    <ChatPanel
      messages={[]}
      busy={false}
      provider={provider(kind)}
      agentMode={agentMode}
      setAgentMode={vi.fn()}
      onSend={vi.fn()}
      onOpenSettings={vi.fn()}
      onClear={vi.fn()}
      status=""
    />
  );

describe("ChatPanel agent mode", () => {
  it("offers agent mode for OpenAI-compatible providers", () => {
    renderPanel("openai");
    const checkbox = screen.getByRole("checkbox") as HTMLInputElement;
    expect(checkbox.disabled).toBe(false);
    expect(checkbox.checked).toBe(true);
  });

  it("disables and explains agent mode for Gemini", () => {
    renderPanel("gemini");
    const checkbox = screen.getByRole("checkbox") as HTMLInputElement;
    expect(checkbox.disabled).toBe(true);
    expect(checkbox.checked).toBe(false);
    expect(screen.getByText(/Режим агента недоступен/)).toBeTruthy();
  });
});
