import { describe, expect, it } from "vitest";
import { isDirtyAfterHistory } from "./dirty";

describe("dirty flag after history navigation", () => {
  const saved = { index: 4, signature: "items+meta" };

  it("is dirty when nothing was saved yet", () => {
    expect(isDirtyAfterHistory(null, 0, "")).toBe(true);
  });

  it("is clean after undoing back to the saved state", () => {
    expect(isDirtyAfterHistory(saved, 4, "items+meta")).toBe(false);
  });

  it("stays dirty when undoing past the saved state", () => {
    expect(isDirtyAfterHistory(saved, 3, "items+meta")).toBe(true);
  });

  it("stays dirty when the document changed without a new history entry", () => {
    expect(isDirtyAfterHistory(saved, 4, "items+meta+glossary")).toBe(true);
  });

  it("is clean after a cancelled fresh insert restores the saved snapshot", () => {
    const inserted = "items+meta+new-text";
    expect(isDirtyAfterHistory(saved, saved.index, inserted)).toBe(true);
    expect(isDirtyAfterHistory(saved, saved.index, saved.signature)).toBe(false);
  });
});
