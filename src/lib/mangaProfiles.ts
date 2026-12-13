import type { GlossaryEntry, TextStyle } from "../types";

export const PROFILES_KEY = "zps-manga-profiles";

export type ContextLevel = "off" | "low" | "medium" | "high";

/** Neighbouring OCR blocks included in the AI prompt for each context level. */
export const CONTEXT_RADIUS: Record<ContextLevel, number> = {
  off: 0,
  low: 1,
  medium: 2,
  high: 4,
};

export const CONTEXT_LABELS: Array<[ContextLevel, string]> = [
  ["off", "Без контекста"],
  ["low", "Низкий"],
  ["medium", "Средний"],
  ["high", "Высокий"],
];

export function isContextLevel(value: unknown): value is ContextLevel {
  return value === "off" || value === "low" || value === "medium" || value === "high";
}

export function contextRadius(level: ContextLevel): number {
  return CONTEXT_RADIUS[level];
}

export interface MangaProfile {
  id: string;
  name: string;
  ocrLanguage: string;
  targetLanguage: string;
  contextLevel: ContextLevel;
  aiInstructions: string;
  glossary: GlossaryEntry[];
  textStyle: TextStyle;
  updatedAt: number;
}

export interface ProfileDraft {
  name: string;
  ocrLanguage: string;
  targetLanguage: string;
  contextLevel: ContextLevel;
  aiInstructions: string;
  glossary: GlossaryEntry[];
  textStyle: TextStyle;
}

const newId = () =>
  `profile-${Date.now()}-${Math.random().toString(36).slice(2, 7)}`;

export function captureProfile(draft: ProfileDraft, id = newId()): MangaProfile {
  return {
    id,
    name: draft.name.trim() || "Профиль манги",
    ocrLanguage: draft.ocrLanguage,
    targetLanguage: draft.targetLanguage,
    contextLevel: draft.contextLevel,
    aiInstructions: draft.aiInstructions.trim().slice(0, 2000),
    glossary: draft.glossary.map((entry) => ({ ...entry })),
    textStyle: { ...draft.textStyle },
    updatedAt: Date.now(),
  };
}

export function sanitizeProfile(raw: unknown): MangaProfile | null {
  if (!raw || typeof raw !== "object") return null;
  const value = raw as Partial<MangaProfile>;
  if (typeof value.id !== "string" || typeof value.name !== "string") return null;
  return {
    id: value.id,
    name: value.name.trim() ? value.name.trim().slice(0, 80) : "Профиль манги",
    ocrLanguage:
      typeof value.ocrLanguage === "string" && value.ocrLanguage
        ? value.ocrLanguage
        : "chi_auto+eng",
    targetLanguage:
      typeof value.targetLanguage === "string" && value.targetLanguage
        ? value.targetLanguage
        : "ru",
    contextLevel: isContextLevel(value.contextLevel) ? value.contextLevel : "medium",
    aiInstructions:
      typeof value.aiInstructions === "string"
        ? value.aiInstructions.slice(0, 2000)
        : "",
    glossary: Array.isArray(value.glossary)
      ? value.glossary
          .filter(
            (entry): entry is GlossaryEntry =>
              !!entry &&
              typeof entry.source === "string" &&
              typeof entry.target === "string"
          )
          .map((entry) => ({ source: entry.source, target: entry.target }))
      : [],
    textStyle:
      value.textStyle &&
      typeof value.textStyle === "object" &&
      !Array.isArray(value.textStyle)
        ? ({ ...value.textStyle } as TextStyle)
        : ({} as TextStyle),
    updatedAt:
      typeof value.updatedAt === "number" ? value.updatedAt : Date.now(),
  };
}

export function loadProfiles(storage?: Storage): MangaProfile[] {
  try {
    const store = storage ?? (typeof localStorage !== "undefined" ? localStorage : null);
    if (!store) return [];
    const raw = store.getItem(PROFILES_KEY);
    if (!raw) return [];
    const parsed = JSON.parse(raw);
    if (!Array.isArray(parsed)) return [];
    return parsed
      .map(sanitizeProfile)
      .filter((profile): profile is MangaProfile => !!profile)
      .sort((left, right) => right.updatedAt - left.updatedAt);
  } catch {
    return [];
  }
}

export function saveProfiles(profiles: MangaProfile[], storage?: Storage): void {
  try {
    const store = storage ?? (typeof localStorage !== "undefined" ? localStorage : null);
    store?.setItem(PROFILES_KEY, JSON.stringify(profiles));
  } catch {
    // storage can be full or unavailable; profiles are a convenience, not data
  }
}

export function upsertProfile(
  profiles: MangaProfile[],
  profile: MangaProfile
): MangaProfile[] {
  const next = profiles.some((entry) => entry.id === profile.id)
    ? profiles.map((entry) => (entry.id === profile.id ? profile : entry))
    : [profile, ...profiles];
  return next.sort((left, right) => right.updatedAt - left.updatedAt);
}

export function deleteProfile(profiles: MangaProfile[], id: string): MangaProfile[] {
  return profiles.filter((profile) => profile.id !== id);
}
