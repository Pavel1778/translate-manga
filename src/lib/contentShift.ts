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
