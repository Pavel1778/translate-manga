import { describe, expect, it } from "vitest";
import {
  CONTEXT_RADIUS,
  captureProfile,
  contextRadius,
  deleteProfile,
  loadProfiles,
  sanitizeProfile,
  saveProfiles,
  upsertProfile,
  type MangaProfile,
  type ProfileDraft,
} from "./mangaProfiles";
import type { TextStyle } from "../types";

const style = { fontSize: 28, fontFamily: "DejaVu Sans" } as TextStyle;

const draft = (patch: Partial<ProfileDraft> = {}): ProfileDraft => ({
  name: "Frieren",
  ocrLanguage: "chi_auto+eng",
  targetLanguage: "ru",
  contextLevel: "medium",
  aiInstructions: "  Драматичный тон  ",
  glossary: [{ source: "Frieren", target: "Фрирен" }],
  textStyle: style,
  ...patch,
});

class MemoryStorage implements Storage {
  private data = new Map<string, string>();
  get length() {
    return this.data.size;
  }
  clear() {
    this.data.clear();
  }
  getItem(key: string) {
    return this.data.get(key) ?? null;
  }
  key(index: number) {
    return Array.from(this.data.keys())[index] ?? null;
  }
  removeItem(key: string) {
    this.data.delete(key);
  }
  setItem(key: string, value: string) {
    this.data.set(key, value);
  }
}

describe("manga profiles", () => {
  it("maps context levels to neighbouring block radius", () => {
    expect(contextRadius("off")).toBe(0);
    expect(contextRadius("high")).toBe(4);
    expect(CONTEXT_RADIUS.medium).toBe(2);
  });

  it("captures, trims and copies a profile", () => {
    const profile = captureProfile(draft(), "fixed");
    expect(profile.id).toBe("fixed");
    expect(profile.name).toBe("Frieren");
    expect(profile.aiInstructions).toBe("Драматичный тон");
    profile.glossary[0].target = "changed";
    expect(draft().glossary[0].target).toBe("Фрирен");
  });

  it("rejects malformed profiles and normalizes missing fields", () => {
    expect(sanitizeProfile(null)).toBeNull();
    expect(sanitizeProfile({ name: "no id" })).toBeNull();
    const normalized = sanitizeProfile({ id: "a", name: "A", contextLevel: "huge" });
    expect(normalized).toMatchObject({
      id: "a",
      contextLevel: "medium",
      targetLanguage: "ru",
      glossary: [],
    });
    expect(sanitizeProfile({ id: "b", name: "  " })?.name).toBe("Профиль манги");
    expect(sanitizeProfile({ id: "c", name: "C", textStyle: [1, 2] })?.textStyle).toEqual(
      {}
    );
  });

  it("round-trips through storage and upserts by id", () => {
    const storage = new MemoryStorage();
    const first = captureProfile(draft(), "one");
    saveProfiles([first], storage);
    expect(loadProfiles(storage)).toHaveLength(1);
    const updated = captureProfile(draft({ name: "Frieren 2" }), "one");
    const list = upsertProfile([first], updated);
    expect(list).toHaveLength(1);
    expect(list[0].name).toBe("Frieren 2");
    expect(deleteProfile(list, "one")).toHaveLength(0);
  });

  it("survives corrupt storage", () => {
    const storage = new MemoryStorage();
    storage.setItem("zps-manga-profiles", "{broken");
    expect(loadProfiles(storage)).toEqual([]);
    storage.setItem("zps-manga-profiles", JSON.stringify([{ id: "x" }]));
    expect(loadProfiles(storage)).toEqual([]);
  });
});
