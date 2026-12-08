import { describe, expect, it } from "vitest";
import type { Item, OcrRegion, PageInfo, TextItem, TranslationItem } from "../types";
import { applyGlossary, chapterTranslationStats, replaceInTextItems, replaceInTranslations, searchChapter, textItemStats } from "./chapterText";

const pages: PageInfo[] = Array.from({ length: 200 }, (_, index) => ({
  index, name: `${index}.png`, path: `/p/${index}.png`, width: 800, height: 1200,
  y: index * 1200, format: "png", extension_mismatch: false,
}));

const items: Item[] = Array.from({ length: 2000 }, (_, index) => ({
  id: `item-${index}`, kind: "text", x: 10, y: index * 120 + 10, w: 200, h: 80,
  rotation: 0, text: `Реплика номер ${index} про Наруто и Саске`, fontFamily: "DejaVu Sans",
  fontSize: 20, bold: false, italic: false, color: "#111111", strokeColor: "#ffffff",
  strokeWidth: 0, shadow: false, align: "center", lineSpacing: 1.2, bgColor: "#ffffff",
  bgAlpha: 0, layer: "text",
}) as TextItem);

const regions: OcrRegion[] = Array.from({ length: 5000 }, (_, index) => ({
  id: `r-${index}`, pageIndex: index % 200, x: 0, y: index * 10, w: 100, h: 100,
  text: `Source text ${index} Naruto`, confidence: 90, language: "eng", order: index,
}));

const translations: TranslationItem[] = regions.map((region, index) => ({
  id: `t-${index}`, regionId: region.id, itemId: null, source: region.text,
  target: `Перевод ${index} Наруто`, status: index % 3 === 0 ? "pending" : "translated",
  updatedAt: 1,
}));

describe("perf audit", () => {
  it("measures chapter search and stats", () => {
    const t0 = performance.now();
    const matches = searchChapter(items, translations, regions, pages, "Наруто", "all", {}, 150);
    const t1 = performance.now();
    const stats = chapterTranslationStats(translations, regions, pages);
    const t2 = performance.now();
    const tstats = textItemStats(items);
    const t3 = performance.now();
    const replaced = replaceInTextItems(items, "Наруто", "Naruto");
    const t4 = performance.now();
    const treplaced = replaceInTranslations(translations, "Наруто", "Naruto");
    const t5 = performance.now();
    const glossary = applyGlossary(translations, [{ source: "Наруто", target: "Naruto" }]);
    const t6 = performance.now();
    console.log(JSON.stringify({
      matches: matches.length, statsPages: stats.perPage.length, items: tstats.total,
      replaceItems: replaced.count, replaceTranslations: treplaced.count, glossary: glossary.count,
      ms: { search: +(t1-t0).toFixed(1), stats: +(t2-t1).toFixed(1), textStats: +(t3-t2).toFixed(1), replaceItems: +(t4-t3).toFixed(1), replaceTrans: +(t5-t4).toFixed(1), glossary: +(t6-t5).toFixed(1) }
    }));
    expect(matches.length).toBeGreaterThan(0);
  });
});
