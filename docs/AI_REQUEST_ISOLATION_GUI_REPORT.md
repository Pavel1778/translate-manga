# AI request isolation GUI report

Implemented: `RequestContext` + `planRequestApply` wired into translation/OCR;
results apply only to originating doc/epoch and unchanged regions; 7 unit tests.

GUI status: **NOT DONE / PARTIAL** — a deterministic mock provider was not built
this stage, so the "request in A -> switch to B -> answer A" race was not
executed in the GUI. Covered by `aiIsolation.test.ts` only.
