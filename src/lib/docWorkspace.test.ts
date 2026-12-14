import { describe, expect, it } from "vitest";
import { sanitizeDocWorkspace } from "./docWorkspace";

describe("sanitizeDocWorkspace", () => {
  it("returns null for invalid input", () => {
    expect(sanitizeDocWorkspace(null)).toBeNull();
    expect(sanitizeDocWorkspace(42)).toBeNull();
    expect(sanitizeDocWorkspace("x")).toBeNull();
  });

  it("keeps a valid workspace", () => {
    const ws = sanitizeDocWorkspace({
      page: 3,
      pageY: 2400,
      zoom: 1.25,
      splitView: true,
      compareMode: false,
    });
    expect(ws).toEqual({
      page: 3,
      pageY: 2400,
      zoom: 1.25,
      splitView: true,
      compareMode: false,
    });
  });

  it("clamps and defaults out-of-range values", () => {
    const ws = sanitizeDocWorkspace({ page: -5, zoom: 99, splitView: "yes" });
    expect(ws?.page).toBe(0);
    expect(ws?.zoom).toBe(4);
    expect(ws?.splitView).toBe(false);
    expect(ws?.pageY).toBeNull();
  });
});
