import { describe, expect, it } from "vitest";
import type { Item, OcrRegion, PageInfo, TextItem, TranslationItem } from "../types";
import {
  buildMatcher,
  applyGlossary,
  applyTextStyleToItems,
  chapterTranslationStats,
  detachTranslationsForDeletedItems,
  itemPageIndex,
  pageIndexForY,
  planTranslationInsert,
  replaceInTextItems,
  replaceInTranslations,
  searchChapter,
  textItemIdsForScope,
  textItemStats,
  translationContext,
} from "./chapterText";

const pages: PageInfo[] = [
  {
    index: 0,
    name: "001.png",
    path: "/p/001.png",
    width: 800,
    height: 1200,
    y: 0,
    format: "png",
    extension_mismatch: false,
  },
  {
    index: 1,
    name: "002.png",
    path: "/p/002.png",
    width: 800,
    height: 1000,
    y: 1200,
    format: "png",
    extension_mismatch: false,
  },
];

const textItem = (id: string, text: string, y: number): TextItem => ({
  id,
  kind: "text",
  x: 10,
  y,
  w: 200,
  h: 100,
  rotation: 0,
  text,
  fontFamily: "DejaVu Sans",
  fontSize: 20,
  bold: false,
  italic: false,
  color: "#111111",
  strokeColor: "#ffffff",
  strokeWidth: 0,
  shadow: false,
  align: "center",
  lineSpacing: 1.2,
  bgColor: "#ffffff",
  bgAlpha: 0,
  layer: "text",
});

const region = (id: string, pageIndex: number, text: string): OcrRegion => ({
  id,
  pageIndex,
  x: 0,
  y: pageIndex * 1000,
  w: 100,
  h: 100,
  text,
  confidence: 90,
  language: "eng",
  order: 0,
});

const translation = (
  id: string,
  regionId: string,
  source: string,
  target: string,
  status: TranslationItem["status"]
): TranslationItem => ({
  id,
  regionId,
  itemId: null,
  source,
  target,
  status,
  updatedAt: 1,
});

describe("page mapping", () => {
  it("finds the page for a y coordinate", () => {
    expect(pageIndexForY(pages, 0)).toBe(0);
    expect(pageIndexForY(pages, 1199)).toBe(0);
    expect(pageIndexForY(pages, 1200)).toBe(1);
    expect(pageIndexForY(pages, 99999)).toBe(1);
    expect(pageIndexForY(pages, -10)).toBe(0);
    expect(pageIndexForY([], 42)).toBe(0);
  });

  it("maps an item by its center", () => {
    expect(itemPageIndex(textItem("a", "x", 1150), pages)).toBe(1);
    expect(itemPageIndex(textItem("b", "x", 10), pages)).toBe(0);
  });
});

describe("searchChapter", () => {
  const items: Item[] = [
    textItem("a", "Наруто и SASUKE", 100),
    textItem("b", "SASUKE returns", 1300),
  ];
  const translations = [
    translation("t1", "r1", "Naruto", "Наруто Узумаки", "translated"),
  ];
  const regions = [region("r1", 1, "Naruto")];

  it("is case-insensitive by default and reports pages", () => {
    const matches = searchChapter(items, translations, regions, pages, "sasuke");
    expect(matches.map((match) => match.pageIndex).sort()).toEqual([0, 1]);
    expect(matches.every((match) => match.kind === "text")).toBe(true);
  });

  it("can be case-sensitive", () => {
    const matches = searchChapter(items, translations, regions, pages, "sasuke", "all", {
      caseSensitive: true,
    });
    expect(matches).toHaveLength(0);
  });

  it("matches only whole words when requested", () => {
    const loose = searchChapter(items, translations, regions, pages, "sas", "text");
    const strict = searchChapter(items, translations, regions, pages, "sas", "text", {
      wholeWord: true,
    });
    expect(loose.length).toBeGreaterThan(0);
    expect(strict).toHaveLength(0);
  });

  it("searches translation sources and targets", () => {
    const matches = searchChapter(items, translations, regions, pages, "наруто", "translations");
    expect(matches).toHaveLength(1);
    expect(matches[0].translationId).toBe("t1");
    expect(matches[0].field).toBe("target");
    expect(matches[0].pageIndex).toBe(1);
  });

  it("returns nothing for an empty query", () => {
    expect(searchChapter(items, translations, regions, pages, "")).toEqual([]);
  });

  it("does not rely on regex lookbehind for whole-word search", () => {
    const matcher = buildMatcher("кот", { wholeWord: true });
    expect(matcher?.source).not.toContain("?<");
    expect(matcher?.source).toBe("кот");
  });

  it("respects the result limit", () => {
    const many = [textItem("a", "word ".repeat(100), 0)];
    expect(searchChapter(many, [], [], pages, "word", "text", {}, 5)).toHaveLength(5);
  });
});

describe("replaceInTextItems", () => {
  it("replaces all occurrences and leaves other items untouched", () => {
    const items: Item[] = [
      textItem("a", "кот и кот", 0),
      { ...textItem("b", "кот", 0), kind: "rect", layer: "shapes" } as unknown as Item,
    ];
    const result = replaceInTextItems(items, "кот", "пёс");
    expect(result.count).toBe(2);
    expect((result.items[0] as TextItem).text).toBe("пёс и пёс");
    expect(result.items[1]).toBe(items[1]);
  });

  it("treats replacement text literally", () => {
    const result = replaceInTextItems([textItem("a", "abc", 0)], "abc", "$&!");
    expect((result.items[0] as TextItem).text).toBe("$&!");
  });

  it("is case-insensitive unless asked otherwise", () => {
    expect(replaceInTextItems([textItem("a", "Кот", 0)], "кот", "пёс").count).toBe(1);
    expect(
      replaceInTextItems([textItem("a", "Кот", 0)], "кот", "пёс", {
        caseSensitive: true,
      }).count
    ).toBe(0);
  });

  it("replaces only whole words when requested", () => {
    const items = [textItem("a", "кот котёнок кот, кот.", 0)];
    const result = replaceInTextItems(items, "кот", "пёс", { wholeWord: true });
    expect(result.count).toBe(3);
    expect((result.items[0] as TextItem).text).toBe("пёс котёнок пёс, пёс.");
  });

  it("keeps punctuation and case when replacing whole words", () => {
    const result = replaceInTextItems(
      [textItem("a", "КОТ и кот", 0)],
      "кот",
      "пёс",
      { wholeWord: true }
    );
    expect(result.count).toBe(2);
    expect((result.items[0] as TextItem).text).toBe("пёс и пёс");
  });
});

describe("replaceInTranslations", () => {
  it("updates targets and marks them edited", () => {
    const translations = [translation("t1", "r1", "source", "старый текст", "translated")];
    const result = replaceInTranslations(translations, "старый", "новый");
    expect(result.count).toBe(1);
    expect(result.translations[0].target).toBe("новый текст");
    expect(result.translations[0].status).toBe("edited");
  });

  it("honours whole-word replacement in translations", () => {
    const translations = [translation("t1", "r1", "", "кот котёнок", "translated")];
    const result = replaceInTranslations(translations, "кот", "пёс", {
      wholeWord: true,
    });
    expect(result.count).toBe(1);
    expect(result.translations[0].target).toBe("пёс котёнок");
  });

  it("can update source and target together", () => {
    const translations = [translation("t1", "r1", "cat", "cat", "translated")];
    const result = replaceInTranslations(translations, "cat", "dog", {}, ["source", "target"]);
    expect(result.count).toBe(2);
    expect(result.translations[0].source).toBe("dog");
    expect(result.translations[0].target).toBe("dog");
  });
});

describe("applyGlossary", () => {
  it("replaces longest terms first and is case-insensitive", () => {
    const translations = [translation("t1", "r1", "", "Наруто и Наруто Узумаки", "translated")];
    const result = applyGlossary(translations, [
      { source: "Наруто", target: "Naruto" },
      { source: "Наруто Узумаки", target: "Naruto Uzumaki" },
    ]);
    expect(result.translations[0].target).toBe("Naruto и Naruto Uzumaki");
    expect(result.translations[0].status).toBe("edited");
  });

  it("does not touch translations without matches", () => {
    const translations = [translation("t1", "r1", "", "без изменений", "translated")];
    const result = applyGlossary(translations, [{ source: "кот", target: "cat" }]);
    expect(result.count).toBe(0);
    expect(result.translations[0]).toBe(translations[0]);
  });
});

describe("chapterTranslationStats", () => {
  it("counts statuses, readiness and per-page progress", () => {
    const regions = [region("r1", 0, "a"), region("r2", 1, "b"), region("r3", 1, "c")];
    const translations = [
      translation("t1", "r1", "a", "A", "translated"),
      translation("t2", "r2", "b", "", "pending"),
      translation("t3", "r3", "c", "C", "error"),
      { ...translation("t4", "r2", "b", "B", "edited"), itemId: "item" },
    ];
    const stats = chapterTranslationStats(translations, regions, pages);
    expect(stats.total).toBe(4);
    expect(stats.pending).toBe(1);
    expect(stats.translated).toBe(1);
    expect(stats.edited).toBe(1);
    expect(stats.error).toBe(1);
    expect(stats.ready).toBe(2);
    expect(stats.linked).toBe(1);
    expect(stats.readiness).toBeCloseTo(0.5);
    expect(stats.perPage).toEqual([
      { pageIndex: 0, total: 1, ready: 1, pending: 0, error: 0 },
      { pageIndex: 1, total: 3, ready: 1, pending: 1, error: 1 },
    ]);
  });

  it("ignores translations whose OCR region is excluded", () => {
    const regions = [
      region("r1", 0, "a"),
      { ...region("r2", 0, "b"), excluded: true },
    ];
    const translations = [
      translation("t1", "r1", "a", "A", "translated"),
      translation("t2", "r2", "b", "B", "translated"),
      translation("t3", "missing", "c", "C", "pending"),
    ];
    const stats = chapterTranslationStats(translations, regions, pages);
    expect(stats.total).toBe(1);
    expect(stats.ready).toBe(1);
    expect(stats.excluded).toBe(1);
    expect(stats.orphan).toBe(1);
    expect(stats.pending).toBe(0);
    expect(stats.readiness).toBe(1);
    expect(stats.perPage[0]).toEqual({
      pageIndex: 0,
      total: 1,
      ready: 1,
      pending: 0,
      error: 0,
    });
  });

  it("is safe for an empty chapter", () => {
    const stats = chapterTranslationStats([], [], pages);
    expect(stats.readiness).toBe(0);
    expect(stats.perPage).toHaveLength(2);
  });
});

describe("text stats and bulk styles", () => {
  const items: Item[] = [
    textItem("a", "Привет", 0),
    textItem("b", "  ", 1300),
    { ...textItem("c", "Мир", 0), direction: "vertical", autoFit: false },
  ];

  it("summarizes text items", () => {
    expect(textItemStats(items)).toEqual({
      total: 3,
      empty: 1,
      autoFit: 2,
      vertical: 1,
      characters: 9,
    });
  });

  it("applies a style to the requested scope", () => {
    const result = applyTextStyleToItems(items, { bold: true, fontSize: 30 });
    expect(result.count).toBe(3);
    expect(result.items.every((item) => item.kind !== "text" || item.bold)).toBe(true);
    expect((result.items[0] as TextItem).fontSize).toBe(30);
  });

  it("limits styling to explicit ids", () => {
    const result = applyTextStyleToItems(items, { italic: true }, ["b"]);
    expect(result.count).toBe(1);
    expect((result.items[1] as TextItem).italic).toBe(true);
    expect((result.items[0] as TextItem).italic).toBe(false);
  });

  it("resolves selected, page and chapter scopes", () => {
    expect(textItemIdsForScope(items, pages, "chapter", 0, [])).toEqual(["a", "b", "c"]);
    expect(textItemIdsForScope(items, pages, "page", 0, [])).toEqual(["a", "c"]);
    expect(textItemIdsForScope(items, pages, "selected", 0, ["b"])).toEqual(["b"]);
  });
});

describe("planTranslationInsert", () => {
  const baseRegions: OcrRegion[] = [
    region("r1", 0, "a"),
    region("r2", 0, "b"),
    region("r3", 0, "c"),
    { ...region("r4", 0, "d"), excluded: true },
  ];
  const baseTranslations: TranslationItem[] = [
    translation("t1", "r1", "a", "A", "translated"),
    translation("t2", "r2", "b", "B", "edited"),
    translation("t3", "r3", "c", "", "translated"),
    translation("t4", "r4", "d", "D", "translated"),
    translation("t5", "missing", "e", "E", "translated"),
    translation("t6", "r1", "a", "A", "pending"),
    { ...translation("t7", "r2", "b", "B2", "translated"), itemId: "item" },
  ];

  it("selects only ready, unlinked, non-excluded regions", () => {
    const plan = planTranslationInsert(baseTranslations, baseRegions);
    expect(plan.map((entry) => entry.translation.id)).toEqual(["t1", "t2"]);
    expect(plan[0].region.id).toBe("r1");
  });

  it("does not lose translations when the same region has duplicates", () => {
    const translations = [
      translation("a", "r1", "x", "X", "translated"),
      translation("b", "r1", "x", "X2", "edited"),
    ];
    const plan = planTranslationInsert(translations, baseRegions);
    expect(plan).toHaveLength(2);
  });

  it("is empty when every translation is already inserted", () => {
    const translations = [
      { ...translation("a", "r1", "x", "X", "translated"), itemId: "item" },
    ];
    expect(planTranslationInsert(translations, baseRegions)).toEqual([]);
  });
});

describe("detachTranslationsForDeletedItems", () => {
  it("clears only links that point to deleted items", () => {
    const translations = [
      { ...translation("t1", "r1", "a", "A", "translated"), itemId: "item-1" },
      { ...translation("t2", "r2", "b", "B", "translated"), itemId: "item-2" },
      translation("t3", "r3", "c", "C", "translated"),
    ];
    const next = detachTranslationsForDeletedItems(translations, ["item-1", "missing"]);
    expect(next[0].itemId).toBeNull();
    expect(next[1].itemId).toBe("item-2");
    expect(next[2].itemId).toBeNull();
    expect(next[0]).not.toBe(translations[0]);
    expect(next[1]).toBe(translations[1]);
  });

  it("returns the same array when nothing changes", () => {
    const translations = [translation("t1", "r1", "a", "A", "translated")];
    expect(detachTranslationsForDeletedItems(translations, [])).toBe(translations);
    expect(detachTranslationsForDeletedItems(translations, ["other"])).toBe(translations);
  });
});

describe("translationContext", () => {
  const regions = [
    { ...region("r1", 0, "one"), order: 0 },
    { ...region("r2", 0, "two"), order: 1 },
    { ...region("r3", 0, "three"), order: 2 },
    { ...region("r4", 0, "hidden"), order: 3, excluded: true },
    { ...region("r5", 0, "five"), order: 4 },
  ];
  const batch = [translation("t1", "r3", "three", "3", "pending")];

  it("includes the title and surrounding visible lines", () => {
    const context = translationContext(batch, regions, "Chapter 1", 1);
    expect(context).toContain("Глава: Chapter 1");
    expect(context).toContain("two");
    expect(context).toContain("three");
    expect(context).toContain("five");
    expect(context).not.toContain("hidden");
  });

  it("caps the prompt length", () => {
    const context = translationContext(batch, regions, "Chapter 1", 2, 20);
    expect(context.length).toBeLessThanOrEqual(21);
  });

  it("falls back to the title when the batch has no OCR regions", () => {
    const orphan = [translation("t9", "missing", "x", "X", "pending")];
    expect(translationContext(orphan, regions, "Chapter 1")).toBe("Chapter 1");
  });

  it("sends only the requested lines when context is off", () => {
    const context = translationContext(batch, regions, "Chapter 1", 0);
    expect(context).toContain("three");
    expect(context).not.toContain("two");
    expect(context).not.toContain("five");
  });
});
