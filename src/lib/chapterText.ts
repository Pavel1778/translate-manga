import type {
  Item,
  OcrRegion,
  PageInfo,
  TextItem,
  TextStyle,
  TranslationItem,
} from "../types";

export interface TextSearchOptions {
  caseSensitive?: boolean;
  wholeWord?: boolean;
}

export type TextSearchScope = "text" | "translations" | "all";

export interface ChapterSearchMatch {
  id: string;
  kind: "text" | "translation";
  itemId?: string;
  translationId?: string;
  field: "text" | "source" | "target";
  pageIndex: number;
  start: number;
  length: number;
  snippet: string;
}

export interface ChapterTranslationStats {
  total: number;
  pending: number;
  translated: number;
  edited: number;
  error: number;
  ready: number;
  linked: number;
  excluded: number;
  orphan: number;
  readiness: number;
  perPage: Array<{
    pageIndex: number;
    total: number;
    ready: number;
    pending: number;
    error: number;
  }>;
}

export interface TextItemStats {
  total: number;
  empty: number;
  autoFit: number;
  vertical: number;
  characters: number;
}

export type StyleScope = "selected" | "page" | "chapter";

const WORD_CHARACTER = /[\p{L}\p{N}_]/u;

export function pageIndexForY(pages: PageInfo[], y: number): number {
  if (!pages.length) return 0;
  for (let index = 0; index < pages.length; index += 1) {
    const page = pages[index];
    if (y >= page.y && y < page.y + page.height) return index;
  }
  return y < pages[0].y ? 0 : pages.length - 1;
}

export function itemPageIndex(item: Item, pages: PageInfo[]): number {
  return pageIndexForY(pages, item.y + item.h / 2);
}

function escapeRegExp(value: string): string {
  return value.replace(/[.*+?^${}()|[\]\\]/g, "\\$&");
}

/**
 * Builds a global matcher without regex lookbehind: older WebKitGTK builds do
 * not parse `(?<!...)`, which would make search and replace throw at runtime.
 * Word boundaries are checked manually in `matchesIn`.
 */
export function buildMatcher(
  query: string,
  options: TextSearchOptions = {}
): RegExp | null {
  if (!query) return null;
  return new RegExp(escapeRegExp(query), `g${options.caseSensitive ? "" : "i"}u`);
}

function isWordCharacter(text: string, index: number): boolean {
  if (index < 0 || index >= text.length) return false;
  const char = text.charAt(index);
  return WORD_CHARACTER.test(char);
}

function matchesIn(
  text: string,
  matcher: RegExp,
  wholeWord = false
): Array<[number, number]> {
  const local = new RegExp(matcher.source, matcher.flags);
  const found: Array<[number, number]> = [];
  let match = local.exec(text);
  while (match) {
    const start = match.index;
    const length = match[0].length;
    if (
      !wholeWord ||
      (!isWordCharacter(text, start - 1) &&
        !isWordCharacter(text, start + length))
    ) {
      found.push([start, length]);
    }
    if (length === 0) local.lastIndex += 1;
    match = local.exec(text);
  }
  return found;
}

export function snippetAround(text: string, start: number, length: number): string {
  const clean = text.replace(/\s+/g, " ").trim();
  const before = text.slice(Math.max(0, start - 24), start).replace(/\s+/g, " ");
  const after = text
    .slice(start + length, Math.min(text.length, start + length + 24))
    .replace(/\s+/g, " ");
  const core = text.slice(start, start + length).replace(/\s+/g, " ");
  const prefix = start > 24 ? "…" : "";
  const suffix = start + length + 24 < text.length ? "…" : "";
  return clean ? `${prefix}${before}${core}${after}${suffix}` : "";
}

export function searchChapter(
  items: Item[],
  translations: TranslationItem[],
  regions: OcrRegion[],
  pages: PageInfo[],
  query: string,
  scope: TextSearchScope = "all",
  options: TextSearchOptions = {},
  limit = 200
): ChapterSearchMatch[] {
  const matcher = buildMatcher(query, options);
  if (!matcher) return [];
  const regionById = new Map(regions.map((region) => [region.id, region]));
  const results: ChapterSearchMatch[] = [];

  if (scope === "text" || scope === "all") {
    for (const item of items) {
      if (item.kind !== "text" || !item.text) continue;
      const pageIndex = itemPageIndex(item, pages);
      for (const [start, length] of matchesIn(item.text, matcher, options.wholeWord)) {
        results.push({
          id: `text:${item.id}:${start}`,
          kind: "text",
          itemId: item.id,
          field: "text",
          pageIndex,
          start,
          length,
          snippet: snippetAround(item.text, start, length),
        });
        if (results.length >= limit) return results;
      }
    }
  }

  if (scope === "translations" || scope === "all") {
    for (const translation of translations) {
      const pageIndex = regionById.get(translation.regionId ?? "")?.pageIndex ?? 0;
      for (const field of ["source", "target"] as const) {
        const text = translation[field];
        if (!text) continue;
        for (const [start, length] of matchesIn(text, matcher, options.wholeWord)) {
          results.push({
            id: `translation:${translation.id}:${field}:${start}`,
            kind: "translation",
            translationId: translation.id,
            field,
            pageIndex,
            start,
            length,
            snippet: snippetAround(text, start, length),
          });
          if (results.length >= limit) return results;
        }
      }
    }
  }

  return results;
}

function replaceMatches(
  text: string,
  matcher: RegExp,
  replacement: string,
  wholeWord = false
): { text: string; count: number } {
  const positions = matchesIn(text, matcher, wholeWord);
  if (!positions.length) return { text, count: 0 };
  let next = "";
  let cursor = 0;
  for (const [start, length] of positions) {
    next += text.slice(cursor, start) + replacement;
    cursor = start + length;
  }
  next += text.slice(cursor);
  return { text: next, count: positions.length };
}

export function replaceInTextItems(
  items: Item[],
  query: string,
  replacement: string,
  options: TextSearchOptions = {}
): { items: Item[]; count: number } {
  const matcher = buildMatcher(query, options);
  if (!matcher) return { items, count: 0 };
  let count = 0;
  const next = items.map((item) => {
    if (item.kind !== "text" || !item.text) return item;
    const result = replaceMatches(item.text, matcher, replacement, options.wholeWord);
    if (result.count === 0) return item;
    count += result.count;
    return { ...item, text: result.text };
  });
  return { items: next, count };
}

export function replaceInTranslations(
  translations: TranslationItem[],
  query: string,
  replacement: string,
  options: TextSearchOptions = {},
  fields: Array<"source" | "target"> = ["target"]
): { translations: TranslationItem[]; count: number } {
  const matcher = buildMatcher(query, options);
  if (!matcher) return { translations, count: 0 };
  let count = 0;
  const now = Date.now();
  const next = translations.map((translation) => {
    let changed = false;
    const patch: Partial<TranslationItem> = {};
    for (const field of fields) {
      const text = translation[field];
      if (!text) continue;
      const result = replaceMatches(text, matcher, replacement, options.wholeWord);
      if (result.count === 0) continue;
      patch[field] = result.text;
      count += result.count;
      changed = true;
    }
    if (!changed) return translation;
    return {
      ...translation,
      ...patch,
      status: "edited" as const,
      error: undefined,
      updatedAt: now,
    };
  });
  return { translations: next, count };
}

export function applyGlossary(
  translations: TranslationItem[],
  glossary: Array<{ source: string; target: string }>,
  caseSensitive = false
): { translations: TranslationItem[]; count: number } {
  const entries = glossary
    .filter((entry) => entry.source && entry.target)
    .slice()
    .sort((left, right) => right.source.length - left.source.length);
  if (!entries.length) return { translations, count: 0 };
  const now = Date.now();
  let count = 0;
  const next = translations.map((translation) => {
    let target = translation.target;
    let changed = false;
    for (const entry of entries) {
      const matcher = buildMatcher(entry.source, { caseSensitive });
      if (!matcher) continue;
      const result = replaceMatches(target, matcher, entry.target);
      if (result.count === 0) continue;
      target = result.text;
      count += result.count;
      changed = true;
    }
    if (!changed) return translation;
    return {
      ...translation,
      target,
      status: "edited" as const,
      error: undefined,
      updatedAt: now,
    };
  });
  return { translations: next, count };
}

export function chapterTranslationStats(
  translations: TranslationItem[],
  regions: OcrRegion[],
  pages: PageInfo[] = []
): ChapterTranslationStats {
  const regionById = new Map(regions.map((region) => [region.id, region]));
  const perPage = new Map<
    number,
    { pageIndex: number; total: number; ready: number; pending: number; error: number }
  >();
  for (const page of pages) {
    perPage.set(page.index, {
      pageIndex: page.index,
      total: 0,
      ready: 0,
      pending: 0,
      error: 0,
    });
  }

  let pending = 0;
  let translated = 0;
  let edited = 0;
  let error = 0;
  let ready = 0;
  let linked = 0;
  let excluded = 0;
  let orphan = 0;

  for (const translation of translations) {
    const region = regionById.get(translation.regionId ?? "");
    if (!region) {
      orphan += 1;
      continue;
    }
    if (region.excluded) {
      excluded += 1;
      continue;
    }
    const pageIndex = region.pageIndex;
    const bucket =
      perPage.get(pageIndex) ??
      { pageIndex, total: 0, ready: 0, pending: 0, error: 0 };
    perPage.set(pageIndex, bucket);
    bucket.total += 1;

    const isReady =
      (translation.status === "translated" || translation.status === "edited") &&
      translation.target.trim().length > 0;
    if (isReady) {
      ready += 1;
      bucket.ready += 1;
    }
    if (translation.itemId) linked += 1;
    if (translation.status === "pending") {
      pending += 1;
      bucket.pending += 1;
    } else if (translation.status === "translated") {
      translated += 1;
    } else if (translation.status === "edited") {
      edited += 1;
    } else if (translation.status === "error") {
      error += 1;
      bucket.error += 1;
    }
  }

  return {
    total: translations.length - excluded - orphan,
    pending,
    translated,
    edited,
    error,
    ready,
    linked,
    excluded,
    orphan,
    readiness:
      translations.length - excluded - orphan > 0
        ? ready / (translations.length - excluded - orphan)
        : 0,
    perPage: Array.from(perPage.values()).sort((left, right) => left.pageIndex - right.pageIndex),
  };
}

export function textItemStats(items: Item[]): TextItemStats {
  let total = 0;
  let empty = 0;
  let autoFit = 0;
  let vertical = 0;
  let characters = 0;
  for (const item of items) {
    if (item.kind !== "text") continue;
    total += 1;
    const text = item.text.trim();
    if (!text) empty += 1;
    if (item.autoFit !== false) autoFit += 1;
    if (item.direction === "vertical") vertical += 1;
    characters += text.length;
  }
  return { total, empty, autoFit, vertical, characters };
}

export function applyTextStyleToItems(
  items: Item[],
  style: Partial<TextStyle>,
  itemIds?: string[]
): { items: Item[]; count: number } {
  const allowed = itemIds ? new Set(itemIds) : null;
  let count = 0;
  const next = items.map((item) => {
    if (item.kind !== "text") return item;
    if (allowed && !allowed.has(item.id)) return item;
    count += 1;
    return { ...(item as TextItem), ...style };
  });
  return { items: next, count };
}

export function textItemIdsForScope(
  items: Item[],
  pages: PageInfo[],
  scope: StyleScope,
  activePage: number,
  selectedIds: string[]
): string[] {
  const textItems = items.filter(
    (item): item is TextItem => item.kind === "text"
  );
  if (scope === "selected") {
    const selected = new Set(selectedIds);
    return textItems.filter((item) => selected.has(item.id)).map((item) => item.id);
  }
  if (scope === "page") {
    return textItems
      .filter((item) => itemPageIndex(item, pages) === activePage)
      .map((item) => item.id);
  }
  return textItems.map((item) => item.id);
}

export interface TranslationInsertPlan {
  translation: TranslationItem;
  region: OcrRegion;
}

/**
 * Selects translations that can be placed on the canvas: ready, non-empty,
 * not inserted yet, and backed by a visible (not excluded) OCR region.
 */
export function planTranslationInsert(
  translations: TranslationItem[],
  regions: OcrRegion[]
): TranslationInsertPlan[] {
  const regionById = new Map(regions.map((region) => [region.id, region]));
  const plan: TranslationInsertPlan[] = [];
  for (const translation of translations) {
    if (translation.itemId) continue;
    if (translation.status !== "translated" && translation.status !== "edited") continue;
    if (!translation.target.trim()) continue;
    const region = regionById.get(translation.regionId ?? "");
    if (!region || region.excluded) continue;
    plan.push({ translation, region });
  }
  return plan;
}

/** Clears translation.itemId when the referenced canvas item is deleted. */
export function detachTranslationsForDeletedItems(
  translations: TranslationItem[],
  deletedIds: string[]
): TranslationItem[] {
  if (!deletedIds.length) return translations;
  const deleted = new Set(deletedIds);
  let changed = false;
  const next = translations.map((translation) => {
    if (!translation.itemId || !deleted.has(translation.itemId)) return translation;
    changed = true;
    return { ...translation, itemId: null, updatedAt: Date.now() };
  });
  return changed ? next : translations;
}

/**
 * Builds compact chapter context for a translation batch: the lines that
 * surround each requested block on the same page. This keeps names and tone
 * consistent without sending the whole chapter to the model.
 */
export function translationContext(
  batch: TranslationItem[],
  regions: OcrRegion[],
  title: string,
  radius = 2,
  maxLength = 2000
): string {
  const regionById = new Map(regions.map((region) => [region.id, region]));
  const wanted = new Set(
    batch
      .map((translation) => regionById.get(translation.regionId ?? ""))
      .filter((region): region is OcrRegion => !!region)
      .map((region) => region.id)
  );
  if (!wanted.size) return title.trim();

  const byPage = new Map<number, OcrRegion[]>();
  for (const region of regions) {
    // Excluded regions are user-hidden noise; they must not leak into the
    // prompt as neighbouring lines.
    if (region.excluded) continue;
    const list = byPage.get(region.pageIndex) ?? [];
    list.push(region);
    byPage.set(region.pageIndex, list);
  }

  const lines: string[] = [];
  const pages = Array.from(byPage.keys()).sort((left, right) => left - right);
  for (const pageIndex of pages) {
    const ordered = (byPage.get(pageIndex) ?? [])
      .slice()
      .sort((left, right) => left.order - right.order);
    const include = new Set<number>();
    ordered.forEach((region, index) => {
      if (!wanted.has(region.id)) return;
      for (
        let offset = Math.max(0, index - radius);
        offset <= Math.min(ordered.length - 1, index + radius);
        offset += 1
      ) {
        include.add(offset);
      }
    });
    if (!include.size) continue;
    const text = Array.from(include)
      .sort((left, right) => left - right)
      .map((index) => ordered[index].text.trim())
      .filter(Boolean)
      .join(" | ");
    if (text) lines.push(`Стр. ${pageIndex + 1}: ${text}`);
  }

  const header = title.trim() ? `Глава: ${title.trim()}\n` : "";
  const body = lines.join("\n");
  const combined = `${header}${body}`;
  return combined.length > maxLength ? `${combined.slice(0, maxLength)}…` : combined;
}
