import { describe, expect, it } from "vitest";
import { dirtyAfterEdit, isDirtyAfterHistory } from "./dirty";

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

describe("dirty flag after committing a text edit", () => {
  const saved = { index: 4, signature: "items+meta" };

  it("is clean when the editor is closed without changing anything", () => {
    expect(dirtyAfterEdit(false, saved, saved.index, saved.signature)).toBe(false);
  });

  it("is dirty when the text actually changed", () => {
    expect(dirtyAfterEdit(true, saved, saved.index, "items+meta+edited")).toBe(true);
  });

  it("keeps an earlier unsaved change when a no-op edit is committed", () => {
    expect(dirtyAfterEdit(false, saved, saved.index, "items+meta+other")).toBe(true);
  });
});
