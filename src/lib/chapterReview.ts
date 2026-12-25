import type { OcrRegion, TranslationItem } from "../types";

export type ReviewReason = "missing" | "pending" | "error" | "empty" | "low-confidence";

export interface ChapterReviewIssue {
  regionId: string;
  pageIndex: number;
  order: number;
  text: string;
  reasons: ReviewReason[];
}

/** A non-destructive checklist, not an assessment of translation correctness. */
export function chapterReviewIssues(
  regions: OcrRegion[],
  translations: TranslationItem[],
  confidenceThreshold = 60
): ChapterReviewIssue[] {
  const byRegion = new Map<string, TranslationItem[]>();
  for (const translation of translations) {
    if (!translation.regionId) continue;
    const entries = byRegion.get(translation.regionId) ?? [];
    entries.push(translation);
    byRegion.set(translation.regionId, entries);
  }
  const issues: ChapterReviewIssue[] = [];
  for (const region of regions) {
    if (region.excluded) continue;
    const entries = byRegion.get(region.id) ?? [];
    const reasons: ReviewReason[] = [];
    if (!entries.length) reasons.push("missing");
    if (entries.some((item) => item.status === "pending")) reasons.push("pending");
    if (entries.some((item) => item.status === "error")) reasons.push("error");
    if (entries.some((item) => !item.target.trim())) reasons.push("empty");
    if (Number.isFinite(region.confidence) && region.confidence >= 0 && region.confidence < confidenceThreshold) {
      reasons.push("low-confidence");
    }
    if (reasons.length) issues.push({
      regionId: region.id,
      pageIndex: region.pageIndex,
      order: region.order,
      text: region.text,
      reasons,
    });
  }
  return issues.sort((a, b) => a.pageIndex - b.pageIndex || a.order - b.order);
}
