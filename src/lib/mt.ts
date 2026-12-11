export type MtProviderId = "offline" | "libretranslate" | "deepl";

export interface MtLanguage {
  code: string;
  label: string;
}

/**
 * Languages offered by the translator panel.
 *
 * The list is intentionally provider-agnostic: a provider that does not know a
 * code answers with a clear error instead of silently translating to the wrong
 * language. DeepL supports a subset (see `DEEPL_CODES`).
 */
export const MT_LANGUAGES: MtLanguage[] = [
  { code: "auto", label: "Определить автоматически" },
  { code: "zh", label: "Китайский" },
  { code: "ja", label: "Японский" },
  { code: "ko", label: "Корейский" },
  { code: "en", label: "Английский" },
  { code: "ru", label: "Русский" },
  { code: "uk", label: "Украинский" },
  { code: "de", label: "Немецкий" },
  { code: "fr", label: "Французский" },
  { code: "es", label: "Испанский" },
  { code: "it", label: "Итальянский" },
  { code: "pt", label: "Португальский" },
  { code: "pt-BR", label: "Португальский (Бразилия)" },
  { code: "pl", label: "Польский" },
  { code: "tr", label: "Турецкий" },
  { code: "ar", label: "Арабский" },
  { code: "id", label: "Индонезийский" },
  { code: "vi", label: "Вьетнамский" },
  { code: "th", label: "Тайский" },
  { code: "hi", label: "Хинди" },
  { code: "nl", label: "Нидерландский" },
  { code: "cs", label: "Чешский" },
  { code: "sv", label: "Шведский" },
  { code: "fi", label: "Финский" },
  { code: "el", label: "Греческий" },
  { code: "he", label: "Иврит" },
  { code: "ro", label: "Румынский" },
  { code: "hu", label: "Венгерский" },
];

const DEEPL_CODES = new Set([
  "auto", "zh", "ja", "en", "ru", "uk", "de", "fr", "es", "it", "pt",
  "pt-BR", "pl", "tr", "ar", "id", "nl", "cs", "sv", "fi", "el", "ro", "hu",
]);

/** DeepL only knows a subset of the panel languages. */
export function languagesFor(provider: MtProviderId): MtLanguage[] {
  if (provider === "deepl") {
    return MT_LANGUAGES.filter((language) => DEEPL_CODES.has(language.code));
  }
  if (provider === "offline") {
    // Offline models are per source language: there is no auto-detect model,
    // so offering "auto" would only produce a "no model" error.
    return MT_LANGUAGES.filter((language) => language.code !== "auto");
  }
  return MT_LANGUAGES;
}

export function languageLabel(code: string): string {
  return MT_LANGUAGES.find((language) => language.code === code)?.label ?? code;
}

export const DEFAULT_ENDPOINTS: Record<MtProviderId, string> = {
  offline: "",
  libretranslate: "https://libretranslate.com",
  deepl: "https://api-free.deepl.com",
};
