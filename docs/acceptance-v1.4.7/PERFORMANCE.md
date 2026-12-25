# Performance and stress — v1.4.7

Controlled sets: real chapter-69 pages repeated to 20/50/82/100 pages (not a
separate manga). Release build, `page_ops_bench`.

| Pages | Strip | Import (decode+stitch) | Export PNG | Peak RSS |
| ---: | --- | ---: | ---: | ---: |
| 20 | 800×10 240 | 146 ms | 337 ms | 203 MB |
| 50 | 800×25 383 | 354 ms | 855 ms | 452 MB |
| 82 | 800×41 240 | 578 ms | 1 353 ms | 682 MB |
| 100 | 800×50 506 | 708 ms | 1 708 ms | 807 MB |

Viewport tiles ~6.7 ms; thumbnails 10.9 / 27.3 / 54.3 ms (20/50/100).

## OCR (Tesseract chi_auto, page pass)

- 20 pages: **18.4 s**, 921 ms/page, 39 regions, 3 empty pages, 0 failures.
- 82-page real chapter (parallel ignored suite): 349 s, 188 regions, 18 empty,
  0 outside-bbox / zero-size failures. Slower because it ran concurrently with
  export and save/open tests; the isolated 20-page number is the reference.
- v1.4.5 reference: 19.2 s / 961 ms per 20 pages. v1.4.7 is slightly faster;
  the scoring change adds only arithmetic, no extra OCR passes.

## Save/open (82 pages, 800×41 240)

- save: **29.1 s**, RSS ~179 MB;
- open: **12.6 s**, 82 pages, 1 item, 6 meta keys.

## Export (82 pages, all six formats)

| Format | Files | Time | RSS |
| --- | ---: | ---: | ---: |
| jpg-parts | 12 | 28.2 s | 183 MB |
| jpg-long | 1 | 27.7 s | 183 MB |
| png | 12 | 16.6 s | 184 MB |
| zip | 12 + ZIP | 28.1 s | 184 MB |
| cbz | 12 + CBZ | 27.8 s | 184 MB |
| folder | 12 | 26.0 s | 184 MB |

The ZIP/CBZ names keep the Unicode chapter name (`Глава_69_日本語.zip/.cbz`) and
all files are real JPEG/PNG images; `zip 9` is used after the security upgrade.

## Notes

- Measurements are from one Linux container; absolute times vary with CPU load.
- No OOM, stale-cache or UI-freeze symptom was observed; cancellation tests for
  offline MT pass at the backend level.
