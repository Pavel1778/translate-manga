import { describe, expect, it } from "vitest";
import { makeRequestContext, planRequestApply } from "./aiIsolation";

const regions = [
  { id: "r1", text: "你好" },
  { id: "r2", text: "世界" },
];

const ctx = makeRequestContext("doc-A", 3, "req-1", regions);

describe("ai request isolation", () => {
  it("applies to the originating document when nothing changed", () => {
    const plan = planRequestApply(
      ctx,
      { docId: "doc-A", docEpoch: 3, exists: true },
      regions,
      new Set()
    );
    expect(plan.apply).toBe(true);
    expect(plan.validRegionIds).toEqual(["r1", "r2"]);
    expect(plan.staleRegionIds).toEqual([]);
  });

  it("never applies a result after switching to another document", () => {
    const plan = planRequestApply(
      ctx,
      { docId: "doc-B", docEpoch: 9, exists: true },
      [{ id: "r1", text: "你好" }],
      new Set()
    );
    expect(plan.apply).toBe(false);
    expect(plan.reason).toBe("doc-switched");
  });

  it("drops a result for a closed document", () => {
    const plan = planRequestApply(
      ctx,
      { docId: "doc-A", docEpoch: 3, exists: false },
      regions,
      new Set()
    );
    expect(plan.apply).toBe(false);
    expect(plan.reason).toBe("doc-closed");
  });

  it("drops a result when the document generation changed", () => {
    const plan = planRequestApply(
      ctx,
      { docId: "doc-A", docEpoch: 4, exists: true },
      regions,
      new Set()
    );
    expect(plan.apply).toBe(false);
    expect(plan.reason).toBe("epoch-changed");
  });

  it("rejects duplicate application of the same request", () => {
    const plan = planRequestApply(
      ctx,
      { docId: "doc-A", docEpoch: 3, exists: true },
      regions,
      new Set(["req-1"])
    );
    expect(plan.apply).toBe(false);
    expect(plan.reason).toBe("duplicate");
  });

  it("drops results for regions edited or removed mid-flight", () => {
    const plan = planRequestApply(
      ctx,
      { docId: "doc-A", docEpoch: 3, exists: true },
      [{ id: "r1", text: "你好，世界" }],
      new Set()
    );
    expect(plan.apply).toBe(true);
    expect(plan.validRegionIds).toEqual([]);
    expect(plan.staleRegionIds).toEqual(["r1", "r2"]);
  });

  it("keeps unchanged regions when only one region changed", () => {
    const plan = planRequestApply(
      ctx,
      { docId: "doc-A", docEpoch: 3, exists: true },
      [
        { id: "r1", text: "你好" },
        { id: "r2", text: "别的文字" },
      ],
      new Set()
    );
    expect(plan.apply).toBe(true);
    expect(plan.validRegionIds).toEqual(["r1"]);
    expect(plan.staleRegionIds).toEqual(["r2"]);
  });
});
