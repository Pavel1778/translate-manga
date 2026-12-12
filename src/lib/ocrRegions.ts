import type { OcrRegion } from "../types";

export interface OcrRegionDraft {
  pageIndex: number;
  x: number;
  y: number;
  w: number;
  h: number;
  text: string;
  confidence: number;
  language: string;
}

const SAME_BOX_TOLERANCE = 3;

/**
 * Add a manually recognised OCR region, or update the region already covering
 * the same rectangle. Re-running OCR on an area must not create a duplicate
 * region with stale text.
 */
export function upsertOcrRegion(
  regions: OcrRegion[],
  draft: OcrRegionDraft,
  id: string
): OcrRegion[] {
  const index = regions.findIndex(
    (region) =>
      region.pageIndex === draft.pageIndex &&
      Math.abs(region.x - draft.x) <= SAME_BOX_TOLERANCE &&
      Math.abs(region.y - draft.y) <= SAME_BOX_TOLERANCE &&
      Math.abs(region.w - draft.w) <= SAME_BOX_TOLERANCE &&
      Math.abs(region.h - draft.h) <= SAME_BOX_TOLERANCE
  );
  if (index >= 0) {
    return regions.map((region, current) =>
      current === index
        ? {
            ...region,
            text: draft.text,
            confidence: draft.confidence,
            language: draft.language,
            excluded: false,
          }
        : region
    );
  }
  return [
    ...regions,
    {
      id,
      pageIndex: draft.pageIndex,
      x: draft.x,
      y: draft.y,
      w: draft.w,
      h: draft.h,
      text: draft.text,
      confidence: draft.confidence,
      language: draft.language,
      order: regions.length,
    },
  ];
}
