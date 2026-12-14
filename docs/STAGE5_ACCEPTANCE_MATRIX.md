# Stage 5 acceptance matrix

| ID | Requirement | Environment | Type | Evidence | Registry | Status |
| --- | --- | --- | --- | --- | --- | --- |
| MD-RESTORE-3 | Restore 3 dirty docs after kill -9 | Linux Xvfb | GUI | acceptance-stage5/03..06 | MD-SESSION-01 | PASS |
| MD-MULTIPATH | Open 3 docs via multi-path | Linux Xvfb | GUI | 01_multipath_3tabs.png | MD-MULTIPATH-01 | PASS |
| MD-WORKSPACE-3 | Per-doc page restore | Linux Xvfb | GUI | 04_restored_3docs.png (page 2) | MD-WORKSPACE-01 | PARTIAL |
| MD-LRU-01 | Eviction -> reload GUI | Linux Xvfb | GUI | RSS measured; count toast obscured | MEM-LRU-01 | PARTIAL |
| AI-ISO-GUI-01 | A/B isolation with controlled order | — | GUI | not built | AI-ISO-01 | PARTIAL |
| AI-ISO-GUI-02 | Stale/closed rejection | unit | unit | aiIsolation.test.ts | AI-ISO-01/02 | PARTIAL |
| MEM-RSS-01 | RSS 8 docs | Linux | harness | MEMORY_PROFILING_REPORT | MEM-RSS-01 | PARTIAL |
| MEM-CYCLE-01 | 20 lifecycle cycles | — | GUI | not run | — | NOT TESTED |
| DOC-LIFECYCLE-01 | Save/Discard/Cancel multi-dirty | — | GUI | not run | — | NOT TESTED |
| OCR-E2E-01 | OCR->AI->save->export | — | GUI | Stage 3/4, not re-run | — | PARTIAL |
| EXPORT-MD-01 | Export A leaves B unchanged | — | GUI | not run | — | NOT TESTED |
| RECOVERY-FAIL-01 | One corrupt autosave | code | unit | recovery_list skip invalid | — | PARTIAL |
| SESSION-FAIL-01 | Missing source project | code | unit | no phantom docs by design | — | PARTIAL |
| PIVOT-01 | Pivot regression | — | GUI | not run | 1.3.2-06 | NOT TESTED |
| TEXT-IME-01 | IME acceptance | — | GUI | not run | 1.4.6-09 | NOT TESTED |
| PAGE-INFO-01 | Legacy project page count | code | unit/compile | open_project fix | PAGE-INFO-01 | FIXED |
