# Memory profiling report

Method: `/proc/<pid>/status` (VmRSS/VmSize) + `doc_registry_stats`. Linux sandbox,
Xvfb, release binary, small fixtures.

| State | VmRSS | VmSize |
| --- | ---: | ---: |
| 8 saved projects open (active LRU 8) | 191 856 kB | 75 479 584 kB |
| After several tab switches | 197 908 kB | 75 479 584 kB |

Small fixtures -> baseline/overhead numbers, not large-chapter figures. 2/5/10
series and heap profiling NOT TESTED. No fabricated numbers.
