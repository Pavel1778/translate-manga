# Stage 6 acceptance matrix

| ID | Scenario | Type | Evidence | Registry | Status |
| --- | --- | --- | --- | --- | --- |
| RENDER-TILE-01 | 51 GUI switch/restore cycles, no tile error | GUI | acceptance-stage6/01 | RENDER-TILE-01 | PASS |
| MD-LRU-GUI-01 | Eviction -> reload (8 projects) | GUI | 02/04/05 | MEM-LRU-01 | PASS |
| AI-ISO-GUI-01 | A request -> switch B -> A isolated | GUI | not built | AI-ISO-01 | PARTIAL |
| AI-ISO-GUI-02 | Concurrent A/B reversed order | GUI | not built | AI-ISO-01 | PARTIAL |
| AI-ISO-GUI-03 | Closed/stale rejection | unit | aiIsolation.test | AI-ISO-02 | PARTIAL |
| MD-WORKSPACE-GUI-01 | Page restore | GUI | Stage5 04 | MD-WORKSPACE-01 | PASS |
| MD-WORKSPACE-GUI-02 | Split/compare restore | GUI | not driven | MD-WORKSPACE-01 | PARTIAL |
| DOC-LIFECYCLE-01 | Dirty Save/Discard/Cancel | GUI | not driven | — | NOT TESTED |
| DOC-LIFECYCLE-02 | Save All/Close All | GUI | not driven | — | NOT TESTED |
| DOC-LIFECYCLE-03 | Autosave/recovery failure | unit/GUI | partial | — | PARTIAL |
| EXPORT-MD-01 | Export A while B switches | GUI | not driven | — | NOT TESTED |
| EXPORT-MD-02 | Cancel export during switch | GUI | not driven | — | NOT TESTED |
| OCR-AI-E2E-01 | OCR->AI->save->reopen->export | GUI | Stage3, not re-run | — | PARTIAL |
| MEM-RSS-01 | 2/5/10 documents | harness | MEMORY report | MEM-RSS-01 | PARTIAL |
| MEM-RSS-02 | 10 large documents | harness | not run | — | NOT TESTED |
| MEM-CYCLE-01 | 20 lifecycle cycles | harness | not run | — | NOT TESTED |
| MEM-EVICT-01 | Eviction release + reload | GUI | 02/05 | MEM-LRU-01 | PASS |
| RECOVERY-MD-01 | Restore 3 dirty docs | GUI | Stage5 03..06 | MD-SESSION-01 | PASS |
| RECOVERY-FAIL-01 | Corrupt autosave partial recovery | code | recovery_list skip | — | PARTIAL |
| SESSION-FAIL-01 | Missing source project | code | no phantom docs | — | PARTIAL |
| PIVOT-01 | Pivot interaction | GUI | not run | 1.3.2-06 | NOT TESTED |
| TEXT-IME-01 | Text editing/IME | GUI | not run | 1.4.6-09 | NOT TESTED |
| TILE-NOTOPEN-01 | Transient tile toast on initial multi-open | GUI | observed | TILE-NOTOPEN-01 | OPEN |
