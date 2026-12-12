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

/** Convert a global strip OCR region rectangle to page-local pixels. */
export function regionPageRect(
  region: Pick<OcrRegion, "x" | "y" | "w" | "h">,
  pageY: number
): { x: number; y: number; w: number; h: number } {
  return {
    x: Math.max(0, Math.round(region.x)),
    y: Math.max(0, Math.round(region.y - pageY)),
    w: Math.max(1, Math.round(region.w)),
    h: Math.max(1, Math.round(region.h)),
  };
}

/** Move/resize one region, keeping it inside its page. */
export function moveOcrRegion(
  regions: OcrRegion[],
  id: string,
  x: number,
  y: number,
  w: number,
  h: number,
  page?: { y: number; width: number; height: number }
): OcrRegion[] {
  return regions.map((region) => {
    if (region.id !== id) return region;
    const width = Math.max(8, page ? Math.min(w, page.width) : w);
    const height = Math.max(8, page ? Math.min(h, page.height) : h);
    const minY = page?.y ?? 0;
    const maxY = page ? page.y + page.height - height : y;
    return {
      ...region,
      x: Math.max(0, page ? Math.min(x, page.width - width) : x),
      y: Math.max(minY, Math.min(y, maxY)),
      w: width,
      h: height,
    };
  });
}

export function deleteOcrRegion(regions: OcrRegion[], id: string): OcrRegion[] {
  return regions.filter((region) => region.id !== id);
}
