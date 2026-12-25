import { describe, expect, it, vi } from "vitest";
import { runQueue } from "./queue";

describe("runQueue", () => {
  it("processes more than one batch in order", async () => {
    const inputs = Array.from({ length: 14 }, (_, index) => `b${index}`);
    const calls: string[][] = [];
    const results = await runQueue(inputs, {
      batchSize: 6,
      worker: async (batch) => {
        calls.push(batch);
        return batch.map((value) => `T:${value}`);
      },
    });
    expect(calls).toHaveLength(3);
    expect(calls[0]).toHaveLength(6);
    expect(calls[1]).toHaveLength(6);
    expect(calls[2]).toHaveLength(2);
    expect(results.map((result) => result.value)).toEqual(
      inputs.map((value) => `T:${value}`)
    );
    expect(results.every((result) => result.error === null)).toBe(true);
  });

  it("retries only failed items", async () => {
    const attempts = new Map<string, number>();
    const results = await runQueue(["a", "b", "c"], {
      batchSize: 3,
      retries: 2,
      worker: async (batch) => {
        return batch.map((value) => {
          const count = (attempts.get(value) ?? 0) + 1;
          attempts.set(value, count);
          return value === "b" && count < 2 ? new Error("flaky") : value;
        });
      },
    });
    expect(results[1].value).toBe("b");
    expect(results[1].attempts).toBe(2);
    expect(results[0].attempts).toBe(1);
  });

  it("reports permanent errors after retries", async () => {
    const results = await runQueue(["a", "b"], {
      batchSize: 2,
      retries: 1,
      worker: async (batch) => batch.map(() => new Error("boom")),
    });
    expect(results.every((result) => result.error === "boom")).toBe(true);
    expect(results.every((result) => result.attempts === 2)).toBe(true);
  });

  it("stops when aborted", async () => {
    const controller = new AbortController();
    controller.abort();
    const worker = vi.fn(async (batch: string[]) => batch);
    const results = await runQueue(["a", "b"], { worker, signal: controller.signal });
    expect(worker).not.toHaveBeenCalled();
    expect(results.every((result) => result.cancelled)).toBe(true);
  });

  it("reports progress", async () => {
    const progress: number[] = [];
    await runQueue(["a", "b", "c"], {
      batchSize: 2,
      onProgress: (done) => progress.push(done),
      worker: async (batch) => batch,
    });
    expect(progress[progress.length - 1]).toBe(3);
  });
});
