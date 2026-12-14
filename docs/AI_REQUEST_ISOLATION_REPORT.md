# AI request isolation report

## Problem
Previously an in-flight translation/OCR result was applied using the *current*
active document's state, so switching documents during a request could misapply
a result or show it in the wrong document.

## Implementation
`src/lib/aiIsolation.ts`:
- `RequestContext { docId, requestId, docEpoch, regionIds, sources }` captured at
  request start (`makeRequestContext`).
- `planRequestApply(ctx, current, regions, appliedIds)` returns
  `{ apply, reason, validRegionIds, staleRegionIds }`:
  - `duplicate` — request id already applied;
  - `doc-closed` — originating document gone;
  - `doc-switched` — active document differs from the request owner;
  - `epoch-changed` — document generation changed (reopen/switch);
  - otherwise applies only to regions that still exist with unchanged source.

Wired into `translateRegions` (context captured before `runQueue`; plan checked
before `commitContent`; region-restricted application; applied-id set) and into
OCR (`runOcrRegion`, `recognizeOcrRegions` drop results if docId/epoch changed).

## Behaviour
- Results are applied to the originating document only, and only if it is still
  the active document with the same generation and unchanged source text.
- A result for a switched/closed document is safely discarded with a clear toast
  ("Перевод отменён: документ переключён или закрыт"), never applied elsewhere.
- Duplicate application is impossible (request id set).
- Partially stale batches apply only the unchanged regions.

## Tests
`aiIsolation.test.ts` (7): applies when unchanged; rejects doc-switch, closed,
epoch change, duplicate; drops edited/missing regions; keeps unchanged regions.

## Limitations
A deterministic GUI race (switch mid-request) was not produced in headless; the
guard is covered by unit tests and wired into the real flows.
