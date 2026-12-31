import type { Item, OcrRegion, PageInfo, TranslationItem } from "../types";

export interface VerticalCropSpec {
  /** Pixels removed from the top edge. */
  top: number;
  /** Pixels removed from the bottom edge. */
  bottom: number;
  /** Document height before the crop. */
  oldHeight: number;
  /** Optional horizontal band removed from the middle. */
  band?: { y0: number; y1: number };
}

export interface RegionCropSpec {
  x: number;
  y: number;
  w: number;
  h: number;
}

export interface RemappedContent {
  items: Item[];
  regions: OcrRegion[];
  translations: TranslationItem[];
  removedItemIds: string[];
  removedRegionIds: string[];
}

/**
 * Maps a vertical span into the cropped document. Spans fully inside a removed
 * area disappear; spans crossing a top/bottom edge are clipped; spans crossing
 * a removed middle band are dropped because they cannot be split in place.
 */
export function remapVerticalSpan(
  y: number,
  h: number,
  spec: VerticalCropSpec
): { y: number; h: number } | null {
  const contentTop = Math.max(0, spec.top);
  const contentBottom = spec.oldHeight - Math.max(0, spec.bottom);
  if (contentBottom <= contentTop) return null;

  let start = y;
  let end = y + h;
  if (spec.band) {
    const { y0, y1 } = spec.band;
    if (start < y1 && end > y0) return null;
    if (start >= y1) {
      const removed = y1 - y0;
      start -= removed;
      end -= removed;
    }
  }

  if (end <= contentTop || start >= contentBottom) return null;
  start = Math.max(start, contentTop);
  end = Math.min(end, contentBottom);
  if (end <= start) return null;
  return { y: start - contentTop, h: end - start };
}

/**
 * Maps a document rectangle into a whole-strip crop, clipping to the kept
 * region. Returns null when the rectangle falls completely outside.
 */
export function remapRegionRect(
  x: number,
  y: number,
  w: number,
  h: number,
  spec: RegionCropSpec
): { x: number; y: number; w: number; h: number } | null {
  const left = Math.max(x, spec.x);
  const top = Math.max(y, spec.y);
  const right = Math.min(x + w, spec.x + spec.w);
  const bottom = Math.min(y + h, spec.y + spec.h);
  if (right <= left || bottom <= top) return null;
  return { x: left - spec.x, y: top - spec.y, w: right - left, h: bottom - top };
}

export interface PageRect {
  x: number;
  y: number;
  w: number;
  h: number;
}

/**
 * Applies a per-rectangle mapping to blocks and OCR regions and drops the
 * translations attached to whatever disappears. Returning the original object
 * from a mapper keeps the array identity, so untouched content does not churn
 * the canvas.
 */
function remapContentWith(
  items: Item[],
  regions: OcrRegion[],
  translations: TranslationItem[],
  mapItem: (item: Item) => Item | PageRect | null,
  mapRegion: (region: OcrRegion) => (PageRect & { pageIndex?: number }) | null
): RemappedContent {
  const removedItemIds: string[] = [];
  const nextItems: Item[] = [];
  for (const item of items) {
    const mapped = mapItem(item);
    if (!mapped) {
      removedItemIds.push(item.id);
      continue;
    }
    if ("kind" in mapped) {
      nextItems.push(mapped);
      continue;
    }
    nextItems.push(
      mapped.x === item.x &&
        mapped.y === item.y &&
        mapped.w === item.w &&
        mapped.h === item.h
        ? item
        : { ...item, x: mapped.x, y: mapped.y, w: mapped.w, h: mapped.h }
    );
  }

  const removedRegionIds: string[] = [];
  const nextRegions: OcrRegion[] = [];
  for (const region of regions) {
    const mapped = mapRegion(region);
    if (!mapped) {
      removedRegionIds.push(region.id);
      continue;
    }
    const pageIndex = mapped.pageIndex ?? region.pageIndex;
    nextRegions.push(
      mapped.x === region.x &&
        mapped.y === region.y &&
        mapped.w === region.w &&
        mapped.h === region.h &&
        pageIndex === region.pageIndex
        ? region
        : {
            ...region,
            x: mapped.x,
            y: mapped.y,
            w: mapped.w,
            h: mapped.h,
            pageIndex,
          }
    );
  }

  const removedRegions = new Set(removedRegionIds);
  const removedItems = new Set(removedItemIds);
  const nextTranslations = translations.filter(
    (translation) =>
      (!translation.regionId || !removedRegions.has(translation.regionId)) &&
      (!translation.itemId || !removedItems.has(translation.itemId))
  );

  return {
    items: nextItems,
    regions: nextRegions,
    translations: nextTranslations,
    removedItemIds,
    removedRegionIds,
  };
}

/**
 * Remaps vector content after a whole-strip crop (any rectangle, any size).
 * Blocks and OCR regions shift by the crop origin and are clipped to the kept
 * area; anything fully outside disappears together with its translation.
 */
export function remapContentAfterRegionCrop(
  items: Item[],
  regions: OcrRegion[],
  translations: TranslationItem[],
  spec: RegionCropSpec
): RemappedContent {
  return remapContentWith(
    items,
    regions,
    translations,
    (item) => remapRegionRect(item.x, item.y, item.w, item.h, spec),
    (region) => remapRegionRect(region.x, region.y, region.w, region.h, spec)
  );
}

/** Page-local crop, in document coordinates for the page top. */
export interface PageCropSpec {
  pageIndex: number;
  /** Document y of the page's top edge before the crop. */
  pageTop: number;
  /** Page height before the crop. */
  pageHeight: number;
  /** Page-local crop rectangle. */
  x: number;
  y: number;
  w: number;
  h: number;
}

/**
 * Remaps vector content after `crop_page`: the page keeps its top edge and
 * shrinks, so its own content moves by the crop origin, while every later page
 * (and its content) slides up by the removed height. Blocks crossing the crop
 * edges are clipped; blocks outside are dropped with their translations.
 */
export function remapContentAfterPageCrop(
  items: Item[],
  regions: OcrRegion[],
  translations: TranslationItem[],
  spec: PageCropSpec
): RemappedContent {
  const pageEnd = spec.pageTop + spec.pageHeight;
  const delta = spec.pageHeight - spec.h;
  const crop = { x: spec.x, y: spec.pageTop + spec.y, w: spec.w, h: spec.h };

  return remapContentWith(
    items,
    regions,
    translations,
    (item) => {
      const center = item.y + item.h / 2;
      if (center < spec.pageTop) return item;
      if (center < pageEnd) {
        return remapRegionRect(item.x, item.y, item.w, item.h, crop);
      }
      return { x: item.x, y: item.y - delta, w: item.w, h: item.h };
    },
    (region) => {
      if (region.pageIndex < spec.pageIndex) return region;
      if (region.pageIndex > spec.pageIndex) {
        return { x: region.x, y: region.y - delta, w: region.w, h: region.h };
      }
      return remapRegionRect(region.x, region.y, region.w, region.h, crop);
    }
  );
}

/** Page-local band deletion: a full-width strip inside one page is removed. */
export interface PageBandDeleteSpec {
  pageIndex: number;
  pageTop: number;
  pageHeight: number;
  /** Page-local y of the band's top edge. */
  y: number;
  h: number;
}

/**
 * Remaps vector content after `delete_page_region`: content above the band
 * stays, content below it (on this and later pages) slides up by the band
 * height. A block crossing the band cannot be split, so it is dropped together
 * with its translation.
 */
export function remapContentAfterPageBandDelete(
  items: Item[],
  regions: OcrRegion[],
  translations: TranslationItem[],
  spec: PageBandDeleteSpec
): RemappedContent {
  // `delete_page_region` delegates a full-height band to `delete_page`; keep
  // the same semantics here so later OCR regions are renumbered too.
  if (spec.h >= spec.pageHeight) {
    return remapContentAfterPageDelete(items, regions, translations, {
      pageIndex: spec.pageIndex,
      pageTop: spec.pageTop,
      pageHeight: spec.pageHeight,
    });
  }

  const pageEnd = spec.pageTop + spec.pageHeight;
  const bandTop = spec.pageTop + spec.y;
  const bandBottom = bandTop + spec.h;

  const mapSpan = (
    y: number,
    h: number,
    onPage: boolean
  ): { y: number; h: number } | null => {
    if (!onPage) return { y: y - spec.h, h };
    if (y + h <= bandTop) return { y, h };
    if (y >= bandBottom) return { y: y - spec.h, h };
    return null;
  };

  return remapContentWith(
    items,
    regions,
    translations,
    (item) => {
      const center = item.y + item.h / 2;
      if (center < spec.pageTop) return item;
      const mapped = mapSpan(item.y, item.h, center < pageEnd);
      return mapped
        ? { x: item.x, y: mapped.y, w: item.w, h: mapped.h }
        : null;
    },
    (region) => {
      if (region.pageIndex < spec.pageIndex) return region;
      if (region.pageIndex > spec.pageIndex) {
        return { x: region.x, y: region.y - spec.h, w: region.w, h: region.h };
      }
      const mapped = mapSpan(region.y, region.h, true);
      return mapped
        ? { x: region.x, y: mapped.y, w: region.w, h: mapped.h }
        : null;
    }
  );
}

/** Whole-page deletion. */
export interface PageDeleteSpec {
  pageIndex: number;
  pageTop: number;
  pageHeight: number;
}

/**
 * Remaps vector content after `delete_page`: blocks on the removed page go
 * away, later pages and their blocks slide up, and OCR regions are renumbered.
 */
export function remapContentAfterPageDelete(
  items: Item[],
  regions: OcrRegion[],
  translations: TranslationItem[],
  spec: PageDeleteSpec
): RemappedContent {
  const pageEnd = spec.pageTop + spec.pageHeight;

  return remapContentWith(
    items,
    regions,
    translations,
    (item) => {
      const center = item.y + item.h / 2;
      if (center < spec.pageTop) return item;
      if (center < pageEnd) return null;
      return { x: item.x, y: item.y - spec.pageHeight, w: item.w, h: item.h };
    },
    (region) => {
      if (region.pageIndex < spec.pageIndex) return region;
      if (region.pageIndex === spec.pageIndex) return null;
      return {
        x: region.x,
        y: region.y - spec.pageHeight,
        w: region.w,
        h: region.h,
        pageIndex: region.pageIndex - 1,
      };
    }
  );
}

export function remapContentAfterVerticalCrop(
  items: Item[],
  regions: OcrRegion[],
  translations: TranslationItem[],
  spec: VerticalCropSpec
): RemappedContent {
  const removedItemIds: string[] = [];
  const nextItems: Item[] = [];
  for (const item of items) {
    const mapped = remapVerticalSpan(item.y, item.h, spec);
    if (!mapped) {
      removedItemIds.push(item.id);
      continue;
    }
    nextItems.push(
      mapped.y === item.y && mapped.h === item.h
        ? item
        : { ...item, y: mapped.y, h: mapped.h }
    );
  }

  const removedRegionIds: string[] = [];
  const nextRegions: OcrRegion[] = [];
  for (const region of regions) {
    const mapped = remapVerticalSpan(region.y, region.h, spec);
    if (!mapped) {
      removedRegionIds.push(region.id);
      continue;
    }
    nextRegions.push(
      mapped.y === region.y && mapped.h === region.h
        ? region
        : { ...region, y: mapped.y, h: mapped.h }
    );
  }

  const removedRegions = new Set(removedRegionIds);
  const removedItems = new Set(removedItemIds);
  const nextTranslations = translations.filter(
    (translation) =>
      (!translation.regionId || !removedRegions.has(translation.regionId)) &&
      (!translation.itemId || !removedItems.has(translation.itemId))
  );

  return {
    items: nextItems,
    regions: nextRegions,
    translations: nextTranslations,
    removedItemIds,
    removedRegionIds,
  };
}

function pageIndexForY(pages: PageInfo[], y: number): number {
  for (let index = 0; index < pages.length; index += 1) {
    if (y < pages[index].y + pages[index].height) return index;
  }
  return Math.max(0, pages.length - 1);
}

function unchangedContent(
  items: Item[],
  regions: OcrRegion[],
  translations: TranslationItem[]
): RemappedContent {
  return { items, regions, translations, removedItemIds: [], removedRegionIds: [] };
}

function translatedItem(item: Item, y: number): Item {
  return y === item.y ? item : { ...item, y };
}

function normalizeRotation(value: number): number {
  return ((value % 360) + 360) % 360;
}

function scaledItemAt(
  item: Item,
  x: number,
  y: number,
  sx: number,
  sy: number,
  fontScale: number,
  rotationDelta = 0
): Item {
  const w = item.w * sx;
  const h = item.h * sy;
  const rotation = rotationDelta
    ? normalizeRotation(item.rotation + rotationDelta)
    : item.rotation;
  if (item.kind === "text") {
    return {
      ...item,
      x,
      y,
      w,
      h,
      rotation,
      fontSize: item.fontSize * fontScale,
      strokeWidth: item.strokeWidth * fontScale,
      padding: item.padding === undefined ? undefined : item.padding * fontScale,
      letterSpacing:
        item.letterSpacing === undefined ? undefined : item.letterSpacing * fontScale,
    };
  }
  return {
    ...item,
    x,
    y,
    w,
    h,
    rotation,
    strokeWidth: item.strokeWidth * fontScale,
    radius: item.radius * fontScale,
  };
}

export interface PageMoveSpec {
  pages: PageInfo[];
  from: number;
  to: number;
}

/**
 * Remaps content after `move_page`: the reading order changes, so every block
 * and OCR region follows its old page to the new vertical offset.
 */
export function remapContentAfterPageMove(
  items: Item[],
  regions: OcrRegion[],
  translations: TranslationItem[],
  spec: PageMoveSpec
): RemappedContent {
  const { pages } = spec;
  if (
    !pages.length ||
    spec.from < 0 ||
    spec.from >= pages.length ||
    spec.to < 0 ||
    spec.to >= pages.length
  ) {
    return unchangedContent(items, regions, translations);
  }
  const order = pages.map((_, index) => index);
  const [moved] = order.splice(spec.from, 1);
  order.splice(spec.to, 0, moved);
  const topByOld = new Map<number, number>();
  const positionByOld = new Map<number, number>();
  let offset = 0;
  order.forEach((oldIndex, position) => {
    topByOld.set(oldIndex, offset);
    positionByOld.set(oldIndex, position);
    offset += pages[oldIndex].height;
  });
  const mapOld = (oldIndex: number) => ({
    top: topByOld.get(oldIndex) ?? pages[oldIndex].y,
    pageIndex: positionByOld.get(oldIndex) ?? oldIndex,
  });

  return remapContentWith(
    items,
    regions,
    translations,
    (item) => {
      const oldIndex = pageIndexForY(pages, item.y + item.h / 2);
      const page = pages[oldIndex];
      if (!page) return item;
      const mapped = mapOld(oldIndex);
      return translatedItem(item, mapped.top + (item.y - page.y));
    },
    (region) => {
      const oldIndex =
        region.pageIndex >= 0 && region.pageIndex < pages.length
          ? region.pageIndex
          : pageIndexForY(pages, region.y + region.h / 2);
      const page = pages[oldIndex];
      if (!page) return region;
      const mapped = mapOld(oldIndex);
      return {
        x: region.x,
        y: mapped.top + (region.y - page.y),
        w: region.w,
        h: region.h,
        pageIndex: mapped.pageIndex,
      };
    }
  );
}

export type SplitAxis = "horizontal" | "vertical";

export interface PageSplitSpec {
  pages: PageInfo[];
  pageIndex: number;
  axis: SplitAxis;
  /** Page-local cut line: y for a horizontal cut, x for a vertical one. */
  position: number;
  gap: number;
  docWidth: number;
}

interface SplitPlacement {
  pageIndex: number;
  x: number;
  y: number;
  sx: number;
  sy: number;
  fontScale: number;
}

/**
 * Remaps content after `split_page`. A horizontal cut only translates the two
 * halves; a vertical cut also scales each half to the strip width, so blocks,
 * fonts and OCR boxes scale with the pixels. The optional gap before/inside the
 * split group shifts later pages exactly like the backend does.
 */
export function remapContentAfterSplit(
  items: Item[],
  regions: OcrRegion[],
  translations: TranslationItem[],
  spec: PageSplitSpec
): RemappedContent {
  const page = spec.pages[spec.pageIndex];
  if (!page || spec.position <= 0) {
    return unchangedContent(items, regions, translations);
  }
  const docWidth = Math.max(1, spec.docWidth);
  const gap = Math.max(0, spec.gap);
  const oldTop = page.y;
  const oldHeight = Math.max(1, page.height);
  const oldBottom = oldTop + oldHeight;
  const firstTop = oldTop + (spec.pageIndex > 0 ? gap : 0);
  let place: (x: number, yLocal: number) => SplitPlacement;
  let delta: number;

  if (spec.axis === "horizontal") {
    if (spec.position >= oldHeight) {
      return unchangedContent(items, regions, translations);
    }
    const secondTop = firstTop + spec.position + (gap > 0 ? gap : 0);
    delta = secondTop + (oldHeight - spec.position) - oldBottom;
    place = (x, yLocal) =>
      yLocal < spec.position
        ? { pageIndex: spec.pageIndex, x, y: firstTop + yLocal, sx: 1, sy: 1, fontScale: 1 }
        : {
            pageIndex: spec.pageIndex + 1,
            x,
            y: secondTop + (yLocal - spec.position),
            sx: 1,
            sy: 1,
            fontScale: 1,
          };
  } else {
    const leftWidth = spec.position;
    const rightWidth = docWidth - spec.position;
    if (leftWidth <= 0 || rightWidth <= 0) {
      return unchangedContent(items, regions, translations);
    }
    const leftScale = docWidth / leftWidth;
    const rightScale = docWidth / rightWidth;
    const firstHeight = Math.max(1, Math.round(oldHeight * leftScale));
    const secondTop = firstTop + firstHeight + (gap > 0 ? gap : 0);
    delta = secondTop + Math.max(1, Math.round(oldHeight * rightScale)) - oldBottom;
    place = (x, yLocal) =>
      x < spec.position
        ? {
            pageIndex: spec.pageIndex,
            x: x * leftScale,
            y: firstTop + yLocal * leftScale,
            sx: leftScale,
            sy: leftScale,
            fontScale: leftScale,
          }
        : {
            pageIndex: spec.pageIndex + 1,
            x: (x - spec.position) * rightScale,
            y: secondTop + yLocal * rightScale,
            sx: rightScale,
            sy: rightScale,
            fontScale: rightScale,
          };
  }

  // A block crossing the cut cannot be split; clip it to the half that owns
  // its centre instead of letting it overlap the other half.
  const firstHalf: PageRect =
    spec.axis === "horizontal"
      ? { x: 0, y: oldTop, w: docWidth, h: spec.position }
      : { x: 0, y: oldTop, w: spec.position, h: oldHeight };
  const secondHalf: PageRect =
    spec.axis === "horizontal"
      ? {
          x: 0,
          y: oldTop + spec.position,
          w: docWidth,
          h: oldHeight - spec.position,
        }
      : {
          x: spec.position,
          y: oldTop,
          w: docWidth - spec.position,
          h: oldHeight,
        };

  return remapContentWith(
    items,
    regions,
    translations,
    (item) => {
      const pageAt = pageIndexForY(spec.pages, item.y + item.h / 2);
      if (pageAt === spec.pageIndex) {
        const centerX = item.x + item.w / 2;
        const centerY = item.y + item.h / 2 - oldTop;
        const half =
          spec.axis === "horizontal"
            ? centerY < spec.position
              ? firstHalf
              : secondHalf
            : centerX < spec.position
              ? firstHalf
              : secondHalf;
        const clipped = remapRegionRect(item.x, item.y, item.w, item.h, half);
        if (!clipped) return null;
        const absolute = {
          x: clipped.x + half.x,
          y: clipped.y + half.y,
          w: clipped.w,
          h: clipped.h,
        };
        const mapped = place(
          absolute.x + absolute.w / 2,
          absolute.y + absolute.h / 2 - oldTop
        );
        const w = absolute.w * mapped.sx;
        const h = absolute.h * mapped.sy;
        return scaledItemAt(
          { ...item, ...absolute },
          mapped.x - w / 2,
          mapped.y - h / 2,
          mapped.sx,
          mapped.sy,
          mapped.fontScale
        );
      }
      if (pageAt > spec.pageIndex) return translatedItem(item, item.y + delta);
      return item;
    },
    (region) => {
      const pageAt =
        region.pageIndex >= 0 && region.pageIndex < spec.pages.length
          ? region.pageIndex
          : pageIndexForY(spec.pages, region.y + region.h / 2);
      if (pageAt === spec.pageIndex) {
        const centerX = region.x + region.w / 2;
        const centerY = region.y + region.h / 2 - oldTop;
        const half =
          spec.axis === "horizontal"
            ? centerY < spec.position
              ? firstHalf
              : secondHalf
            : centerX < spec.position
              ? firstHalf
              : secondHalf;
        const clipped = remapRegionRect(region.x, region.y, region.w, region.h, half);
        if (!clipped) return null;
        const absolute = {
          x: clipped.x + half.x,
          y: clipped.y + half.y,
          w: clipped.w,
          h: clipped.h,
        };
        const mapped = place(
          absolute.x + absolute.w / 2,
          absolute.y + absolute.h / 2 - oldTop
        );
        const w = absolute.w * mapped.sx;
        const h = absolute.h * mapped.sy;
        return {
          x: mapped.x - w / 2,
          y: mapped.y - h / 2,
          w,
          h,
          pageIndex: mapped.pageIndex,
        };
      }
      if (pageAt > spec.pageIndex) {
        return {
          x: region.x,
          y: region.y + delta,
          w: region.w,
          h: region.h,
          pageIndex: pageAt + 1,
        };
      }
      return region;
    }
  );
}

export interface PageSplitLineSpec {
  pages: PageInfo[];
  pageIndex: number;
  x1: number;
  y1: number;
  x2: number;
  y2: number;
  gap: number;
  docWidth: number;
  /** Content bbox of each half before it is scaled to the strip width. */
  firstBounds: PageRect | null;
  secondBounds: PageRect | null;
}

/**
 * Remaps content after `split_page_line`. Each side is trimmed to its content
 * and scaled to the strip width; the backend returns those bounds through
 * `split_line_bounds`, so the mapping uses the same rectangle as the raster.
 */
export function remapContentAfterSplitLine(
  items: Item[],
  regions: OcrRegion[],
  translations: TranslationItem[],
  spec: PageSplitLineSpec
): RemappedContent {
  const page = spec.pages[spec.pageIndex];
  if (!page) return unchangedContent(items, regions, translations);
  const dx = spec.x2 - spec.x1;
  const dy = spec.y2 - spec.y1;
  if (Math.abs(dx) < 0.001 && Math.abs(dy) < 0.001) {
    return unchangedContent(items, regions, translations);
  }
  const docWidth = Math.max(1, spec.docWidth);
  const gap = Math.max(0, spec.gap);
  const oldTop = page.y;
  const oldHeight = Math.max(1, page.height);
  const oldBottom = oldTop + oldHeight;
  const full: PageRect = { x: 0, y: 0, w: docWidth, h: oldHeight };
  const bounds = [spec.firstBounds ?? full, spec.secondBounds ?? full];
  const scales = bounds.map((rect) => (rect.w > 0 ? docWidth / rect.w : 1));
  const heights = bounds.map((rect, index) =>
    Math.max(1, Math.round(rect.h * scales[index]))
  );
  const firstTop = oldTop + (spec.pageIndex > 0 ? gap : 0);
  const secondTop = firstTop + heights[0] + (gap > 0 ? gap : 0);
  const delta = secondTop + heights[1] - oldBottom;

  const sideOf = (x: number, yLocal: number) =>
    dx * (yLocal - spec.y1) + dy * (spec.x1 - x) >= 0 ? 0 : 1;
  const place = (x: number, yLocal: number): SplitPlacement => {
    const side = sideOf(x, yLocal);
    const rect = bounds[side];
    const scale = scales[side];
    return {
      pageIndex: spec.pageIndex + side,
      x: (x - rect.x) * scale,
      y: (side === 0 ? firstTop : secondTop) + (yLocal - rect.y) * scale,
      sx: scale,
      sy: scale,
      fontScale: scale,
    };
  };

  return remapContentWith(
    items,
    regions,
    translations,
    (item) => {
      const pageAt = pageIndexForY(spec.pages, item.y + item.h / 2);
      if (pageAt === spec.pageIndex) {
        const mapped = place(item.x + item.w / 2, item.y + item.h / 2 - oldTop);
        const w = item.w * mapped.sx;
        const h = item.h * mapped.sy;
        return scaledItemAt(
          item,
          mapped.x - w / 2,
          mapped.y - h / 2,
          mapped.sx,
          mapped.sy,
          mapped.fontScale
        );
      }
      if (pageAt > spec.pageIndex) return translatedItem(item, item.y + delta);
      return item;
    },
    (region) => {
      const pageAt =
        region.pageIndex >= 0 && region.pageIndex < spec.pages.length
          ? region.pageIndex
          : pageIndexForY(spec.pages, region.y + region.h / 2);
      if (pageAt === spec.pageIndex) {
        const mapped = place(
          region.x + region.w / 2,
          region.y + region.h / 2 - oldTop
        );
        const w = region.w * mapped.sx;
        const h = region.h * mapped.sy;
        return {
          x: mapped.x - w / 2,
          y: mapped.y - h / 2,
          w,
          h,
          pageIndex: mapped.pageIndex,
        };
      }
      if (pageAt > spec.pageIndex) {
        return {
          x: region.x,
          y: region.y + delta,
          w: region.w,
          h: region.h,
          pageIndex: pageAt + 1,
        };
      }
      return region;
    }
  );
}

export type MergeAxis = "horizontal" | "vertical";

export interface PageMergeSpec {
  pages: PageInfo[];
  indices: number[];
  gap: number;
  axis: MergeAxis;
  docWidth: number;
}

/**
 * Remaps content after `merge_pages`. A vertical merge stacks pages and only
 * translates them; a horizontal merge places them side by side and scales the
 * joined strip down to the document width.
 */
export function remapContentAfterMerge(
  items: Item[],
  regions: OcrRegion[],
  translations: TranslationItem[],
  spec: PageMergeSpec
): RemappedContent {
  const sorted = Array.from(new Set(spec.indices)).sort((a, b) => a - b);
  if (sorted.length < 2) return unchangedContent(items, regions, translations);
  const first = sorted[0];
  const last = sorted[sorted.length - 1];
  if (first < 0 || last >= spec.pages.length) {
    return unchangedContent(items, regions, translations);
  }
  for (let index = 1; index < sorted.length; index += 1) {
    if (sorted[index] !== sorted[index - 1] + 1) {
      return unchangedContent(items, regions, translations);
    }
  }
  const gap = Math.max(0, spec.gap);
  const docWidth = Math.max(1, spec.docWidth);
  const count = last - first + 1;
  const mergedTop = spec.pages[first].y;
  const oldSpanHeight =
    spec.pages[last].y + spec.pages[last].height - mergedTop;

  if (spec.axis === "vertical") {
    const tops = new Map<number, number>();
    let offset = mergedTop;
    for (let index = first; index <= last; index += 1) {
      tops.set(index, offset);
      offset += spec.pages[index].height;
      if (index < last) offset += gap;
    }
    const delta = offset - mergedTop - oldSpanHeight;

    return remapContentWith(
      items,
      regions,
      translations,
      (item) => {
        const pageAt = pageIndexForY(spec.pages, item.y + item.h / 2);
        if (pageAt >= first && pageAt <= last) {
          const top = tops.get(pageAt) ?? spec.pages[pageAt].y;
          return translatedItem(item, top + (item.y - spec.pages[pageAt].y));
        }
        if (pageAt > last) return translatedItem(item, item.y + delta);
        return item;
      },
      (region) => {
        const pageAt =
          region.pageIndex >= 0 && region.pageIndex < spec.pages.length
            ? region.pageIndex
            : pageIndexForY(spec.pages, region.y + region.h / 2);
        if (pageAt >= first && pageAt <= last) {
          const top = tops.get(pageAt) ?? spec.pages[pageAt].y;
          return {
            x: region.x,
            y: top + (region.y - spec.pages[pageAt].y),
            w: region.w,
            h: region.h,
            pageIndex: first,
          };
        }
        if (pageAt > last) {
          return {
            x: region.x,
            y: region.y + delta,
            w: region.w,
            h: region.h,
            pageIndex: pageAt - (count - 1),
          };
        }
        return region;
      }
    );
  }

  const joinedWidth = count * docWidth + gap * (count - 1);
  const scale = joinedWidth > docWidth ? docWidth / joinedWidth : 1;
  const xOffset = joinedWidth > docWidth ? 0 : (docWidth - joinedWidth) / 2;
  const maxHeight = Math.max(
    ...spec.pages.slice(first, last + 1).map((page) => page.height)
  );
  const mergedHeight = Math.max(1, Math.round(maxHeight * scale));
  const delta = mergedHeight - oldSpanHeight;

  const mapPageRect = (rect: PageRect, pageAt: number): PageRect & { pageIndex: number } => {
    const position = pageAt - first;
    const xBase = xOffset + position * (docWidth + gap);
    const cx = rect.x + rect.w / 2;
    const cy = rect.y + rect.h / 2 - spec.pages[pageAt].y;
    return {
      x: (xBase + cx) * scale - (rect.w * scale) / 2,
      y: mergedTop + cy * scale - (rect.h * scale) / 2,
      w: rect.w * scale,
      h: rect.h * scale,
      pageIndex: first,
    };
  };

  return remapContentWith(
    items,
    regions,
    translations,
    (item) => {
      const pageAt = pageIndexForY(spec.pages, item.y + item.h / 2);
      if (pageAt >= first && pageAt <= last) {
        const mapped = mapPageRect(item, pageAt);
        return scaledItemAt(
          item,
          mapped.x,
          mapped.y,
          scale,
          scale,
          scale
        );
      }
      if (pageAt > last) return translatedItem(item, item.y + delta);
      return item;
    },
    (region) => {
      const pageAt =
        region.pageIndex >= 0 && region.pageIndex < spec.pages.length
          ? region.pageIndex
          : pageIndexForY(spec.pages, region.y + region.h / 2);
      if (pageAt >= first && pageAt <= last) {
        return mapPageRect(region, pageAt);
      }
      if (pageAt > last) {
        return {
          x: region.x,
          y: region.y + delta,
          w: region.w,
          h: region.h,
          pageIndex: pageAt - (count - 1),
        };
      }
      return region;
    }
  );
}

export type PageTransformOp =
  | "rotate90"
  | "rotate180"
  | "rotate270"
  | "flip-h"
  | "flip-v"
  | "trim";

export interface PageTransformSpec {
  pages: PageInfo[];
  pageIndex: number;
  op: PageTransformOp;
  docWidth: number;
  /** Trimmed content bbox, from `page_content_bounds`. */
  trimBounds?: PageRect | null;
}

/**
 * Remaps content after `transform_page`. Positions follow the pixels; text
 * blocks stay upright and readable, but their boxes and font size scale with
 * 90/270 rotations. Trim uses the exact content bbox returned by the backend.
 */
export function remapContentAfterTransform(
  items: Item[],
  regions: OcrRegion[],
  translations: TranslationItem[],
  spec: PageTransformSpec
): RemappedContent {
  const page = spec.pages[spec.pageIndex];
  if (!page) return unchangedContent(items, regions, translations);
  const width = Math.max(1, spec.docWidth);
  const height = Math.max(1, page.height);
  const top = page.y;
  let mapCenter: (cx: number, cy: number) => {
    cx: number;
    cy: number;
    sx: number;
    sy: number;
    fontScale: number;
  };
  let newHeight = height;
  let rotationDelta = 0;

  switch (spec.op) {
    case "rotate90": {
      const scale = width / height;
      newHeight = Math.max(1, Math.round(width * scale));
      rotationDelta = 90;
      mapCenter = (cx, cy) => ({
        cx: (height - cy) * scale,
        cy: cx * scale,
        sx: scale,
        sy: scale,
        fontScale: scale,
      });
      break;
    }
    case "rotate270": {
      const scale = width / height;
      newHeight = Math.max(1, Math.round(width * scale));
      rotationDelta = 270;
      mapCenter = (cx, cy) => ({
        cx: cy * scale,
        cy: (width - cx) * scale,
        sx: scale,
        sy: scale,
        fontScale: scale,
      });
      break;
    }
    case "rotate180":
      rotationDelta = 180;
      mapCenter = (cx, cy) => ({
        cx: width - cx,
        cy: height - cy,
        sx: 1,
        sy: 1,
        fontScale: 1,
      });
      break;
    case "flip-h":
      mapCenter = (cx, cy) => ({
        cx: width - cx,
        cy,
        sx: 1,
        sy: 1,
        fontScale: 1,
      });
      break;
    case "flip-v":
      mapCenter = (cx, cy) => ({
        cx,
        cy: height - cy,
        sx: 1,
        sy: 1,
        fontScale: 1,
      });
      break;
    case "trim": {
      const bounds = spec.trimBounds;
      if (!bounds || bounds.w <= 0 || bounds.h <= 0) {
        return unchangedContent(items, regions, translations);
      }
      const offsetX = Math.floor((width - bounds.w) / 2);
      newHeight = Math.max(1, bounds.h);
      mapCenter = (cx, cy) => ({
        cx: offsetX + (cx - bounds.x),
        cy: cy - bounds.y,
        sx: 1,
        sy: 1,
        fontScale: 1,
      });
      break;
    }
  }

  const delta = newHeight - height;
  // Trim removes everything outside the content bbox; blocks and regions that
  // fall outside must disappear instead of being mapped to negative offsets.
  const trimRect =
    spec.op === "trim" && spec.trimBounds
      ? {
          x: spec.trimBounds.x,
          y: top + spec.trimBounds.y,
          w: spec.trimBounds.w,
          h: spec.trimBounds.h,
        }
      : null;

  return remapContentWith(
    items,
    regions,
    translations,
    (item) => {
      const pageAt = pageIndexForY(spec.pages, item.y + item.h / 2);
      if (pageAt === spec.pageIndex) {
        let source = item;
        if (trimRect) {
          const clipped = remapRegionRect(item.x, item.y, item.w, item.h, trimRect);
          if (!clipped) return null;
          source = {
            ...item,
            x: clipped.x + trimRect.x,
            y: clipped.y + trimRect.y,
            w: clipped.w,
            h: clipped.h,
          };
        }
        const mapped = mapCenter(
          source.x + source.w / 2,
          source.y + source.h / 2 - top
        );
        const w = source.w * mapped.sx;
        const h = source.h * mapped.sy;
        return scaledItemAt(
          source,
          mapped.cx - w / 2,
          top + mapped.cy - h / 2,
          mapped.sx,
          mapped.sy,
          mapped.fontScale,
          rotationDelta
        );
      }
      if (pageAt > spec.pageIndex) return translatedItem(item, item.y + delta);
      return item;
    },
    (region) => {
      const pageAt =
        region.pageIndex >= 0 && region.pageIndex < spec.pages.length
          ? region.pageIndex
          : pageIndexForY(spec.pages, region.y + region.h / 2);
      if (pageAt === spec.pageIndex) {
        let source = region;
        if (trimRect) {
          const clipped = remapRegionRect(
            region.x,
            region.y,
            region.w,
            region.h,
            trimRect
          );
          if (!clipped) return null;
          source = {
            ...region,
            x: clipped.x + trimRect.x,
            y: clipped.y + trimRect.y,
            w: clipped.w,
            h: clipped.h,
          };
        }
        const mapped = mapCenter(
          source.x + source.w / 2,
          source.y + source.h / 2 - top
        );
        const swap = spec.op === "rotate90" || spec.op === "rotate270";
        const w = (swap ? source.h : source.w) * mapped.sx;
        const h = (swap ? source.w : source.h) * mapped.sy;
        return {
          x: mapped.cx - w / 2,
          y: top + mapped.cy - h / 2,
          w,
          h,
          pageIndex: pageAt,
        };
      }
      if (pageAt > spec.pageIndex) {
        return {
          x: region.x,
          y: region.y + delta,
          w: region.w,
          h: region.h,
          pageIndex: pageAt,
        };
      }
      return region;
    }
  );
}

export interface DocumentResizeSpec {
  oldWidth: number;
  oldHeight: number;
  newWidth: number;
  newHeight: number;
}

/**
 * Remaps content after `resize_document`: the whole strip is scaled, so blocks,
 * OCR regions and font sizes scale with it. Font size follows the smaller axis
 * to keep text inside the box when the aspect ratio changes.
 */
export function remapContentAfterResize(
  items: Item[],
  regions: OcrRegion[],
  translations: TranslationItem[],
  spec: DocumentResizeSpec
): RemappedContent {
  if (
    spec.oldWidth <= 0 ||
    spec.oldHeight <= 0 ||
    spec.newWidth <= 0 ||
    spec.newHeight <= 0
  ) {
    return unchangedContent(items, regions, translations);
  }
  const sx = spec.newWidth / spec.oldWidth;
  const sy = spec.newHeight / spec.oldHeight;
  const fontScale = Math.min(sx, sy);
  return remapContentWith(
    items,
    regions,
    translations,
    (item) => scaledItemAt(item, item.x * sx, item.y * sy, sx, sy, fontScale),
    (region) => ({
      x: region.x * sx,
      y: region.y * sy,
      w: region.w * sx,
      h: region.h * sy,
    })
  );
}

export interface DocumentBandDeleteSpec {
  pages: PageInfo[];
  y0: number;
  y1: number;
}

/**
 * Remaps content after `remove_band`. Pages crossing the band split into two
 * fragments, so OCR regions are renumbered; content overlapping the band is
 * dropped because a block cannot be split in place.
 */
export function remapContentAfterBandDelete(
  items: Item[],
  regions: OcrRegion[],
  translations: TranslationItem[],
  spec: DocumentBandDeleteSpec
): RemappedContent {
  const y0 = Math.max(0, Math.min(spec.y0, spec.y1));
  const y1 = Math.max(y0, Math.max(spec.y0, spec.y1));
  if (y1 <= y0) return unchangedContent(items, regions, translations);
  const shift = y1 - y0;
  const fragments: Array<{ top: number; height: number }> = [];
  for (const page of spec.pages) {
    const top = page.y;
    const bottom = page.y + page.height;
    if (bottom <= y0) {
      fragments.push({ top, height: bottom - top });
    } else if (top >= y1) {
      fragments.push({ top: top - shift, height: bottom - top });
    } else {
      if (top < y0) fragments.push({ top, height: y0 - top });
      if (bottom > y1) fragments.push({ top: y0, height: bottom - y1 });
    }
  }
  if (!fragments.length) return unchangedContent(items, regions, translations);
  const pageAt = (y: number) => {
    for (let index = 0; index < fragments.length; index += 1) {
      if (y < fragments[index].top + fragments[index].height) return index;
    }
    return fragments.length - 1;
  };

  return remapContentWith(
    items,
    regions,
    translations,
    (item) => {
      if (item.y + item.h <= y0) return item;
      if (item.y >= y1) return translatedItem(item, item.y - shift);
      return null;
    },
    (region) => {
      if (region.y + region.h <= y0) {
        return { ...region, pageIndex: pageAt(region.y + region.h / 2) };
      }
      if (region.y >= y1) {
        const y = region.y - shift;
        return { ...region, y, pageIndex: pageAt(y + region.h / 2) };
      }
      return null;
    }
  );
}
