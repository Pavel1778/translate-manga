# Document lifecycle regression report

## Status: PARTIAL / NOT TESTED
Driven: multi-open, activate, per-doc autosave, recovery (3 docs), close (Stage
5), export (Stage 2/3). Not driven this stage: Save All, Close All, Save
As/Save failure, autosave failure injection, cancel-close matrix, open-during-
recovery, close-non-active with dirty neighbours.
No data loss or cross-document contamination was observed in the driven paths.
Lifecycle items remain as recorded in the registry (PARTIAL/NOT TESTED).
