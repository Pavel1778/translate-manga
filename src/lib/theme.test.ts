import { describe, expect, it } from "vitest";
import { THEME_KEY, applyTheme, loadTheme, resolveTheme, saveTheme } from "./theme";

const memoryStorage = (initial: Record<string, string> = {}) => {
  const data = { ...initial };
  return {
    data,
    getItem: (key: string) => data[key] ?? null,
    setItem: (key: string, value: string) => {
      data[key] = value;
    },
  };
};

describe("theme persistence", () => {
  it("defaults to dark when nothing is stored", () => {
    expect(loadTheme(memoryStorage())).toBe("dark");
  });

  it("restores a saved mode", () => {
    expect(loadTheme(memoryStorage({ [THEME_KEY]: "light" }))).toBe("light");
    expect(loadTheme(memoryStorage({ [THEME_KEY]: "system" }))).toBe("system");
  });

  it("ignores invalid values", () => {
    expect(loadTheme(memoryStorage({ [THEME_KEY]: "neon" }))).toBe("dark");
  });

  it("round-trips through saveTheme", () => {
    const storage = memoryStorage();
    saveTheme("light", storage);
    expect(loadTheme(storage)).toBe("light");
  });
});

describe("resolveTheme", () => {
  it("honours explicit modes and the system preference", () => {
    expect(resolveTheme("light", true)).toBe("light");
    expect(resolveTheme("dark", false)).toBe("dark");
    expect(resolveTheme("system", true)).toBe("dark");
    expect(resolveTheme("system", false)).toBe("light");
  });
});

describe("applyTheme", () => {
  it("sets data-theme on the root element", () => {
    const attributes: Record<string, string> = {};
    const root = {
      setAttribute: (name: string, value: string) => {
        attributes[name] = value;
      },
      style: { colorScheme: "" },
    };
    applyTheme("light", { root, prefersDark: true });
    expect(attributes["data-theme"]).toBe("light");
    expect(root.style.colorScheme).toBe("light");
  });
});
