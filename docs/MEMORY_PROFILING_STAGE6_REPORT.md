# Memory profiling (Stage 6)

Method: `/proc/<pid>/status` VmRSS + `doc_registry_stats` toast. Linux/Xvfb,
release binary, small fixtures.

| Scenario | VmRSS |
| --- | ---: |
| 8 saved projects open | 192 080 kB |
| After eviction (resident 6, evicted 1) | 198 012 kB |

Registry: `open 8, residentInactive 6, evicted 1` confirms the resident limit.
Small fixtures -> overhead-scale numbers. 2/5/10 and 20–50-page matrix and heap
profiling NOT TESTED; no fabricated numbers.
