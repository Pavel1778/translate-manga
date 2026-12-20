import { describe, expect, it } from "vitest";
import { buildMatcher } from "./chapterText";

describe("literal chapter search", () => {
  it.each(["[", "]", "(", ")", ".", "*", "+", "?", "\\", "|", "{", "}", "^", "$"])("treats %s as literal", (query) => {
    const matcher = buildMatcher(query);
    expect(matcher?.test(query)).toBe(true);
  });
});
