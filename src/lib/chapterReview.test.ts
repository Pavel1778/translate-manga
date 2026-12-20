import { describe, expect, it } from "vitest";
import { chapterReviewIssues } from "./chapterReview";
import type { OcrRegion, TranslationItem } from "../types";

const region = (id: string, extra: Partial<OcrRegion> = {}): OcrRegion => ({
  id, pageIndex: 0, x: 0, y: 0, w: 10, h: 10, text: id,
  confidence: 90, language: "eng", order: 0, ...extra,
});
const translation = (regionId: string, extra: Partial<TranslationItem> = {}): TranslationItem => ({
  id: regionId, regionId, itemId: null, source: "source", target: "target",
  status: "translated", updatedAt: 1, ...extra,
});

describe("chapterReviewIssues", () => {
  it("detects missing, failed, empty, and low-confidence OCR without mutating input", () => {
    const regions = [region("missing"), region("error"), region("low", { confidence: 59 }), region("excluded", { excluded: true })];
    const translations = [translation("error", { status: "error", target: "  " }), translation("low")];
    const before = JSON.stringify({ regions, translations });
    expect(chapterReviewIssues(regions, translations).map(({ regionId, reasons }) => [regionId, reasons])).toEqual([
      ["missing", ["missing"]], ["error", ["error", "empty"]], ["low", ["low-confidence"]],
    ]);
    expect(JSON.stringify({ regions, translations })).toBe(before);
  });
  it("sorts by page and order, accepts the boundary, and ignores unknown confidence", () => {
    const regions = [region("later", { pageIndex: 1 }), region("second", { order: 2, confidence: -1 }), region("first", { order: 1, confidence: 60 })];
    expect(chapterReviewIssues(regions, []).map((issue) => issue.regionId)).toEqual(["first", "second", "later"]);
    expect(chapterReviewIssues(regions, []).every((issue) => !issue.reasons.includes("low-confidence"))).toBe(true);
  });
  it("flags pending translations even when a draft is present", () => {
    expect(chapterReviewIssues([region("r")], [translation("r", { status: "pending" })])[0].reasons).toEqual(["pending"]);
  });
  it("does not treat orphan translations as a match for another region", () => {
    expect(chapterReviewIssues([region("r")], [translation("unknown")])[0].reasons).toEqual(["missing"]);
  });
});
