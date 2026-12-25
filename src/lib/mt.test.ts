import { describe, expect, it } from "vitest";
import {
  AI_TARGET_LANGUAGES,
  DEFAULT_ENDPOINTS,
  aiTargetPrompt,
  isAiTargetCode,
  languageLabel,
  languagesFor,
} from "./mt";

describe("machine translation panel helpers", () => {
  it("offers the full language list for LibreTranslate", () => {
    expect(languagesFor("libretranslate").length).toBeGreaterThan(20);
    expect(languagesFor("libretranslate").some((l) => l.code === "th")).toBe(true);
  });

  it("limits DeepL to the languages it supports", () => {
    const codes = languagesFor("deepl").map((l) => l.code);
    expect(codes).toContain("ja");
    expect(codes).toContain("pt-BR");
    expect(codes).not.toContain("th");
    expect(codes).not.toContain("hi");
  });

  it("resolves a human label for a code", () => {
    expect(languageLabel("ja")).toBe("Японский");
    expect(languageLabel("xx")).toBe("xx");
  });

  it("has a default endpoint per provider", () => {
    expect(DEFAULT_ENDPOINTS.libretranslate).toBe("https://libretranslate.com");
    expect(DEFAULT_ENDPOINTS.deepl).toBe("https://api-free.deepl.com");
  });

  it("offers the full language list for the offline provider too", () => {
    // Offline pivots through English, so it exposes the same codes; whether a
    // pair actually works depends on the installed models, which the backend
    // reports via readyPairs.
    expect(languagesFor("offline").length).toBeGreaterThan(20);
    expect(DEFAULT_ENDPOINTS.offline).toBe("");
  });

  it("hides auto-detect for the offline provider (no auto model)", () => {
    expect(languagesFor("offline").some((l) => l.code === "auto")).toBe(false);
    expect(languagesFor("libretranslate").some((l) => l.code === "auto")).toBe(true);
  });
});

describe("AI target language", () => {
  it("maps a code to the Russian prompt name", () => {
    expect(aiTargetPrompt("ru")).toBe("русский");
    expect(aiTargetPrompt("en")).toBe("английский");
    expect(aiTargetPrompt("ja")).toBe("японский");
  });

  it("falls back to Russian for an unknown code", () => {
    expect(aiTargetPrompt("xx")).toBe("русский");
  });

  it("validates target codes and offers Russian first", () => {
    expect(isAiTargetCode("de")).toBe(true);
    expect(isAiTargetCode("xx")).toBe(false);
    expect(AI_TARGET_LANGUAGES[0].code).toBe("ru");
    expect(new Set(AI_TARGET_LANGUAGES.map((l) => l.code)).size).toBe(
      AI_TARGET_LANGUAGES.length
    );
  });
});
