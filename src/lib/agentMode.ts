import type { ProviderKind } from "../types";

/**
 * Tool/agent mode is only implemented for OpenAI-compatible chat APIs and
 * Ollama. Gemini/Anthropic chat works, but their tool-call protocol differs.
 */
export function supportsAgentMode(kind: ProviderKind | string): boolean {
  return (
    kind === "ollama" ||
    kind === "openai" ||
    kind === "openrouter" ||
    kind === "custom"
  );
}
