# Performance and stress — v1.4.8

Controlled sets from real chapter-69 pages repeated to 20/50/82/100 pages.
Release build, `page_ops_bench`.

| Pages | Import (decode+stitch) | Export PNG | Peak RSS |
| ---: | ---: | ---: | ---: |
| 20 | 146 ms | 340 ms | 207 MB |
| 50 | 357 ms | 848 ms | 451 MB |
| 82 | 704 ms | 1 355 ms | 667 MB |
| 100 | 717 ms | 1 662 ms | 804 MB |

These match v1.4.7 within run-to-run variance (v1.4.7: 146/354/578/708 import,
337/855/1353/1708 export, 203/452/682/807 RSS); the OCR-selection change does
not touch page import/export paths.

## OCR

- 20 pages, `chi_auto`, page pass: **18.7 s**, 935 ms/page, 39 regions,
  3 empty pages, 0 failures (v1.4.7: 18.4 s / 921 ms).
- Outlined caption `抬头`: app pipeline **1.38 s**, conf 23.7, CER 0.000.
- 82-page real chapter regression: 188 regions, 18 empty, 0
  zero-size/outside-bbox failures (v1.4.7 run).

## Save/open and export (v1.4.7 regressions, unchanged code paths)

- 82-page save/open: save 29.1 s, open 12.6 s, 800×41 240.
- Export 6 formats (82 pages): jpg-parts 28.2 s, jpg-long 27.7 s, png 16.6 s,
  zip 28.1 s, cbz 27.8 s, folder 26.0 s; Unicode archive names.
