import { describe, expect, it } from "vitest";
import { supportsAgentMode } from "./agentMode";

describe("agent mode support", () => {
  it("supports OpenAI-compatible providers and Ollama", () => {
    expect(supportsAgentMode("ollama")).toBe(true);
    expect(supportsAgentMode("openai")).toBe(true);
    expect(supportsAgentMode("openrouter")).toBe(true);
    expect(supportsAgentMode("custom")).toBe(true);
  });

  it("does not claim tool support for Gemini or Anthropic", () => {
    expect(supportsAgentMode("gemini")).toBe(false);
    expect(supportsAgentMode("anthropic")).toBe(false);
    expect(supportsAgentMode("unknown")).toBe(false);
  });
});
