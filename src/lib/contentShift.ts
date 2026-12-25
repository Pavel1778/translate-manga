import type { Item, OcrRegion, TranslationItem } from "../types";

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
  const removedItemIds: string[] = [];
  const nextItems: Item[] = [];
  for (const item of items) {
    const mapped = remapRegionRect(item.x, item.y, item.w, item.h, spec);
    if (!mapped) {
      removedItemIds.push(item.id);
      continue;
    }
    nextItems.push(
      mapped.x === item.x &&
        mapped.y === item.y &&
        mapped.w === item.w &&
        mapped.h === item.h
        ? item
        : { ...item, ...mapped }
    );
  }

  const removedRegionIds: string[] = [];
  const nextRegions: OcrRegion[] = [];
  for (const region of regions) {
    const mapped = remapRegionRect(region.x, region.y, region.w, region.h, spec);
    if (!mapped) {
      removedRegionIds.push(region.id);
      continue;
    }
    nextRegions.push(
      mapped.x === region.x &&
        mapped.y === region.y &&
        mapped.w === region.w &&
        mapped.h === region.h
        ? region
        : { ...region, ...mapped }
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
  const nextTranslations = translations.filter(
    (translation) => !translation.regionId || !removedRegions.has(translation.regionId)
  );

  return {
    items: nextItems,
    regions: nextRegions,
    translations: nextTranslations,
    removedItemIds,
    removedRegionIds,
  };
}
