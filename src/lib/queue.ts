export interface QueueItemResult<T> {
  index: number;
  value: T | null;
  error: string | null;
  attempts: number;
  cancelled: boolean;
}

export interface RunQueueOptions<TIn, TOut> {
  batchSize?: number;
  retries?: number;
  signal?: AbortSignal;
  onProgress?: (done: number, total: number, lastError: string | null) => void;
  worker: (
    batch: TIn[],
    attempt: number,
    startIndex: number
  ) => Promise<Array<TOut | Error>>;
}

export async function runQueue<TIn, TOut>(
  inputs: TIn[],
  options: RunQueueOptions<TIn, TOut>
): Promise<QueueItemResult<TOut>[]> {
  const batchSize = Math.max(1, options.batchSize ?? 6);
  const retries = Math.max(0, options.retries ?? 2);
  const total = inputs.length;
  const results: QueueItemResult<TOut>[] = inputs.map((_, index) => ({
    index,
    value: null,
    error: null,
    attempts: 0,
    cancelled: false,
  }));

  let done = 0;
  const report = (lastError: string | null) =>
    options.onProgress?.(done, total, lastError);

  for (let start = 0; start < total; start += batchSize) {
    const end = Math.min(total, start + batchSize);
    let pending = Array.from({ length: end - start }, (_, offset) => start + offset);

    for (let attempt = 0; attempt <= retries && pending.length > 0; attempt += 1) {
      if (options.signal?.aborted) break;
      const batch = pending.map((index) => inputs[index]);
      let output: Array<TOut | Error>;
      try {
        output = await options.worker(batch, attempt, start);
        if (!Array.isArray(output) || output.length !== batch.length) {
          throw new Error(
            `Пакет вернул ${Array.isArray(output) ? output.length : "?"} результатов вместо ${batch.length}`
          );
        }
      } catch (error) {
        const message = error instanceof Error ? error.message : String(error);
        for (const index of pending) results[index].attempts += 1;
        if (attempt >= retries) {
          for (const index of pending) {
            results[index].error = message;
          }
          report(message);
          pending = [];
        }
        continue;
      }

      const failed: number[] = [];
      output.forEach((value, offset) => {
        const index = pending[offset];
        results[index].attempts += 1;
        if (value instanceof Error) {
          results[index].error = value.message;
          failed.push(index);
        } else {
          results[index].value = value;
          results[index].error = null;
          done += 1;
        }
      });
      report(failed.length ? results[failed[0]].error : null);
      pending = failed;
    }

    if (options.signal?.aborted) {
      for (const result of results) {
        if (result.value === null && !result.error) {
          result.cancelled = true;
          result.error = result.error ?? "Отменено";
        }
      }
      report("Отменено");
      break;
    }
  }

  return results;
}
