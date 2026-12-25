import { describe, expect, it } from "vitest";
import type { Layer, PageInfo } from "../types";
import { buildProjectMeta } from "./projectMeta";

const pages: PageInfo[] = [
  { index: 0, name: "1", path: "", width: 100, height: 200, y: 0, format: "png", extension_mismatch: false },
  { index: 1, name: "2", path: "", width: 100, height: 200, y: 200, format: "png", extension_mismatch: false },
];
const layers: Layer[] = [
  { id: "text", name: "Текст", visible: true, locked: false, opacity: 1 },
];

describe("buildProjectMeta", () => {
  it("always persists page_infos from live pages", () => {
    const meta = buildProjectMeta({
      base: { chapter_dir: "/tmp/chapter" },
      title: "Chapter",
      pages,
      groups: [],
      layers,
      activeLayer: "text",
      ocrRegions: [],
      translations: [],
      glossary: [],
      versions: [],
    });
    expect(meta.page_infos).toEqual(pages);
    expect(meta.chapter_dir).toBe("/tmp/chapter");
    expect(meta.active_layer).toBe("text");
  });

  it("overrides stale page_infos from the old meta snapshot", () => {
    const meta = buildProjectMeta({
      base: { page_infos: [{ index: 0, name: "stale", width: 999 }] },
      title: "Chapter",
      pages,
      groups: [],
      layers,
      activeLayer: "text",
      ocrRegions: [],
      translations: [],
      glossary: [],
      versions: [],
    });
    expect(meta.page_infos).toEqual(pages);
  });
});
