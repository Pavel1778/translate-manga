/**
 * AI/OCR request isolation.
 *
 * A request must be applied only to the document and regions it was started
 * for. The active document at completion time must never decide the owner of a
 * result, so every request captures an immutable {@link RequestContext} and the
 * result is checked against the current document before it is committed.
 */

export interface RequestContext {
  /** Document the request belongs to. */
  docId: string;
  /** Unique id of this request (guards against double application). */
  requestId: string;
  /** Document generation at request time (changes when a doc is (re)opened). */
  docEpoch: number;
  /** OCR region ids the request targeted. */
  regionIds: string[];
  /** Source text of each region at request time, to detect edits mid-flight. */
  sources: Record<string, string>;
}

export interface CurrentDoc {
  docId: string;
  docEpoch: number;
  /** Whether the originating document is still open at all. */
  exists: boolean;
}

export interface RegionLike {
  id: string;
  text: string;
}

export type RejectReason =
  | "ok"
  | "duplicate"
  | "doc-closed"
  | "doc-switched"
  | "epoch-changed";

export interface ApplyPlan {
  /** Whether any result may be committed at all. */
  apply: boolean;
  reason: RejectReason;
  /** Region ids whose source text is unchanged and still present. */
  validRegionIds: string[];
  /** Region ids that were dropped because they changed or disappeared. */
  staleRegionIds: string[];
}

export function makeRequestContext(
  docId: string,
  docEpoch: number,
  requestId: string,
  regions: RegionLike[]
): RequestContext {
  const sources: Record<string, string> = {};
  for (const region of regions) sources[region.id] = region.text;
  return {
    docId,
    docEpoch,
    requestId,
    regionIds: regions.map((region) => region.id),
    sources,
  };
}

/**
 * Decide how to apply a finished request.
 *
 * - A result from a closed document is dropped.
 * - A result for a document that is no longer active is dropped (safe
 *   cancellation) — never applied to another document.
 * - A result for a document whose generation changed is dropped.
 * - A duplicate request id is dropped.
 * - Otherwise results apply only to regions that still exist with unchanged
 *   source text.
 */
export function planRequestApply(
  ctx: RequestContext,
  current: CurrentDoc | null,
  regions: RegionLike[],
  appliedRequestIds: ReadonlySet<string>
): ApplyPlan {
  if (appliedRequestIds.has(ctx.requestId)) {
    return { apply: false, reason: "duplicate", validRegionIds: [], staleRegionIds: [] };
  }
  if (!current || !current.exists) {
    return { apply: false, reason: "doc-closed", validRegionIds: [], staleRegionIds: [] };
  }
  if (current.docId !== ctx.docId) {
    return { apply: false, reason: "doc-switched", validRegionIds: [], staleRegionIds: [] };
  }
  if (current.docEpoch !== ctx.docEpoch) {
    return { apply: false, reason: "epoch-changed", validRegionIds: [], staleRegionIds: [] };
  }
  const byId = new Map(regions.map((region) => [region.id, region.text]));
  const validRegionIds: string[] = [];
  const staleRegionIds: string[] = [];
  for (const id of ctx.regionIds) {
    if (byId.has(id) && byId.get(id) === ctx.sources[id]) validRegionIds.push(id);
    else staleRegionIds.push(id);
  }
  return { apply: true, reason: "ok", validRegionIds, staleRegionIds };
}
