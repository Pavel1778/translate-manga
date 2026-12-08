# Crop rework, page-operation speed-up and editor responsiveness

Branch: `fix/crop-perf-1.2.1` (based on `main` @ `29d9b00787a7468413e64ec9a0cac60fc124816d`).
All numbers below were measured on this machine with the release profile
(`CARGO_TARGET_DIR=/tmp/target cargo run --release --example page_ops_bench`)
on the real `Глава_69` chapter (82 pages, stitched strip **800×41240 px**, 32 MP).

## 1. Why rectangle crop did not work

There were **three** independent defects; fixing any one alone would not have
made the feature usable.

### 1.1 Two rectangle states, only one of them read

The editor kept the drag rectangle in two places:

| Source | Written by | Read by |
| --- | --- | --- |
| `selection` (`App.tsx`) | the Rect tool (`R`) | "Обрезать по выделению", fill, OCR, … |
| `cropRect` (`App.tsx`) | the Crop tool (`C`) | the page-ops panel, `applyCrop` |

`applySelectionCrop` only looked at `selectionRef.current`. When the user drew a
rectangle with the **Crop tool** and right-clicked, `selection` was empty, so the
handler printed *«Сначала выделите область прямоугольником (R)»* while a
rectangle was clearly visible on the canvas — the message was literally correct
about the *variable*, not about what the user saw.

Fix: a single `activeCropRect()` source (`cropRect ?? selection`) feeds both
crop actions, and a fresh Rect-tool marquee is mirrored into `cropRect` so the
panel, the crop tool and the context menu always agree.

### 1.2 The crop destroyed the rest of the chapter

Both handlers called `api.cropRegion(x, y, w, h)`, i.e. the **document-level**
crop: it sliced the whole 41240 px strip to the rectangle and **deleted every
page outside it**. On the 82-page test chapter a bubble-sized selection left
*1 page of 82*. This is why the operation felt wrong even when it "worked".

Fix: a new `crop_page` Rust command crops **one page** to page-local
coordinates; the other pages keep their pixels and order. The selection is
mapped with `cropTargetForRect()` (active page wins, otherwise the largest
overlap, then clamped to the page).

### 1.3 The context menu was positioned in the wrong coordinate space

`CanvasStage` reported the context-menu position as **scene** coordinates and
`App` used them directly as CSS `left`/`top` (screen pixels). At 100 % zoom the
menu landed roughly under the cursor; after "fit width" (≈35 %) it opened far
away, so clicking "Обрезать по выделению" usually hit the canvas instead. The
payload now carries `screenX`/`screenY` from the DOM event for the menu while
keeping `x`/`y` (scene) for "Создать текст здесь".

### 1.4 Reproduced on the original build

The 1.2.0 release binary was rebuilt from `29d9b00` and driven through the same
scripted mouse/keyboard flow. With the **Crop tool** (`C`) the rectangle is drawn
and visible, yet right-click → «Обрезать по выделению» shows
*«Сначала выделите область прямоугольником (R)»* and the document does not
change (still 800×862, 82 pages). With the **Rect tool** (`R`) the same menu item
does run, but it replaces the whole strip: the status bar jumps from
`1 / 82 · 800×862` to `1 / 1 · 220×200` and all 81 other pages are gone.

### 1.5 What was verified in the real GUI

Xvfb + `xdotool`, real Tauri build, chapter 69 (82 pages):

| Scenario | Result |
| --- | --- |
| *Original 1.2.0*, Crop tool → right-click → crop | «Сначала выделите область…», nothing happens |
| *Original 1.2.0*, Rect tool → right-click → crop | `1 / 1 · 220×200`, 81 pages destroyed |
| Rect tool → drag → right-click → «Обрезать по выделению» | page 1 becomes 800×220, **82 pages kept** |
| Crop tool, reverse drag (bottom-right → top-left) | page 1 becomes 800×210, 82 pages kept |
| Same flow at "fit width" (≈35 % zoom) | page 1 becomes 800×128, 82 pages kept |
| `Ctrl+Z` after each crop | page 1 restored to 800×862, 82 pages |
| Split page (pages panel) | 82 → 83 pages, then `Ctrl+Z` → 82 pages |
| New shape (U) | white stroke, blends into the page |

The single-page smoke test (one image, no confirm guard) also crops correctly.

## 2. Why page operations were slow

Profiling found the actual operation was never the bottleneck.

| Stage (release, real chapter) | Before |
| --- | --- |
| `crop_region` image work | 47 ms |
| `transform_page` rotate90 | 429 ms |
| `apply_page_operation` (history snapshot) | **5756 ms** |
| undo (PNG decode) | 809 ms |
| 82 page thumbnails | 233 ms |

The history snapshot encoded **four full 94 MB images as PNG with the adaptive
default** (`PngEncoder::new`) and did it sequentially — 5.7 s of the ~9 s the UI
spent blocked on a crop. On top of that `with_doc` rebuilt the `clean` and
`original` layers one after the other, doubling the operation time.

## 3. What was changed

### Rust

- **`state.rs`** — snapshot PNGs now use `CompressionType::Fast` +
  `FilterType::Sub`. Measured on the real strip: **1473 ms → 332 ms per encode
  (4.4×)**, file 26.7 MB → 34.0 MB (+27 %, well inside the 512 MB history
  budget), and decode is *faster* (253 ms vs 406 ms) so undo improves too.
- **`state.rs`** — `encode_layer_pair()` shares one `Arc<Vec<u8>>` when `clean`
  and `original` are byte-identical (the common case before cleaning), halving
  the work; when they differ the two encodes run in parallel via `rayon::join`.
- **`lib.rs`** — `with_doc()` rebuilds the two layers in parallel with
  `std::thread::scope`, halving page-operation wall time.
- **`pages.rs`** — new `crop_page()`: page-local crop that keeps the chapter
  intact. It writes the output once with direct row blits instead of building
  three temporary full-width images. `crop_page` alone: **506 ms → 86 ms**.
- **`pages.rs`** — `crop_imm_rgba()` builds tile payloads from the raw RGB
  buffer in row slices instead of per-pixel `get_pixel` + `extend_from_slice`.
- **`pages.rs`** — `page_thumbnail_rgba()` box-samples the strip in place
  instead of copying each page and running `imageops::thumbnail`.
  **211 ms → 47 ms** for 82 thumbnails (4.5×).
- **`project.rs`** — `clean.png` is written losslessly with the fast deflate
  level (same pixels, ~10× quicker to encode on a full chapter).

### Frontend

- **`pageCrop.ts`** — `cropTargetForRect()` maps a document rectangle to
  page-local crop coordinates, clamping to the page and preferring the page
  under the rectangle (active page breaks exact ties).
- **`App.tsx`** — one `activeCropRect()` source for both crop actions; crops go
  through `api.cropPage()`; the Rect tool mirrors its marquee into `cropRect`;
  "Сбросить рамку" clears both.
- **`CanvasStage.tsx` / `App.tsx`** — context menu uses screen coordinates.
- **`readouts.ts`** (new) — cursor position and FPS moved out of `App` state into
  a tiny `useSyncExternalStore` store. Previously every mouse move and every
  FPS sample (twice a second) re-rendered the whole editor **including the Konva
  stage**; now only `StatusBar` and `PropertiesPanel` re-render.
- **`shapeDefaults.ts`** (new) — `DEFAULT_SHAPE_STYLE.stroke` is `#ffffff`
  (was `#111111`). Only new shapes are affected; saved projects keep the
  `stroke` stored on each item.

## 4. Results

### Page operations (release, real chapter, 82 pages / 32 MP)

| Operation | Before | After | Speed-up |
| --- | --- | --- | --- |
| PNG snapshot encode (one 94 MB layer) | 1473 ms | 332 ms | 4.4× |
| `apply_page_operation` (clean == original) | 5756 ms | 786 ms | 7.3× |
| `apply_page_operation` (layers differ) | 5756 ms | 1053 ms | 5.5× |
| Undo of a page operation | 809 ms | 684 ms | 1.2× |
| **End-to-end crop (both layers + undo entry), bench** | **≈ 6060 ms** | **752 ms** | **≈ 8×** |
| `crop_page` image work | 506 ms | 86 ms | 5.9× |
| 82 page thumbnails | 211 ms | 47 ms | 4.5× |
| `crop_region` (document crop, still available) | 47 ms | 47 ms | — |
| rotate90 / trim / split (image work only) | 429 / 360 / 397 ms | 460 / 391 / 366 ms | unchanged within noise |
| Open chapter (decode + stitch) | 670 ms | 680 ms | unchanged |

The end-to-end "before" figure is reconstructed from the measured parts
(2 × `crop_page` + 4 PNG encodes + change detection) because the original
release binary did not expose the single-page crop; the 5756 ms snapshot number
is a direct measurement of the original code path. The same flow measured in the
real GUI (section 4, "Real GUI timings") gives 4090 ms → 1059 ms.

### Real GUI timings (release builds, Xvfb)

Measured by watching the busy overlay / page counter in the running app with
`xdotool` + `import` polling, 82-page chapter:

| Flow | Before (1.2.0) | After |
| --- | --- | --- |
| Rect tool → «Обрезать по выделению» → idle | **4090 ms** (and left 1 page) | **1059 ms** (82 pages kept) |

The original flow had to re-encode four full-strip PNGs with the adaptive
default; the new flow crops one page (86 ms of pixel work) and writes two fast
snapshots.

### Memory

- History snapshots now share one buffer when the layers are identical, so a
  crop entry is ~34 MB instead of ~54 MB (2 × 26.7 MB).
- Snapshot files are +27 % larger, still far below the 512 MB `MAX_HISTORY_BYTES`
  cap.
- `crop_page` allocates one output image instead of three temporary full-width
  copies.

### Not measured

- GPU/compositor cost of Konva itself (no GPU in the container).
- Windows/macOS builds; only the Linux debug/release builds were exercised.

## 5. Tests

| Command | Result |
| --- | --- |
| `npm test` | **149 passed** (25 files) |
| `npx tsc --noEmit` | clean |
| `npm run build` | OK |
| `cargo test --locked` | **115 passed, 4 ignored** |
| `cargo fmt --check` | clean |

New coverage:

- `src/lib/pageCrop.test.ts` — mapping, clamping, overlap priority, ties,
  zero-size guard, reverse/edge drags, empty document.
- `src/lib/shapeDefaults.test.ts` — white default for every shape kind, custom
  colours preserved, legacy black outlines untouched.
- `src/lib/contextMenuPlacement.test.ts` — scene↔screen mapping at any zoom.
- `src-tauri/src/pages.rs` — `crop_page` keeps other pages, keeps pixels,
  centres narrow crops, clamps out-of-bounds rectangles, rejects unknown pages;
  tile and thumbnail payload tests.
- `src-tauri/src/state.rs` — snapshot buffer sharing for identical layers,
  separation for distinct layers.

## 6. Remaining limitations

- `crop_page` crops to the selection and centres it on a white strip of the
  original width (same convention as rotate/flip/trim). Page-local crop does not
  change the strip width.
- OCR regions and translations are still reset by page operations (geometry
  changes); undo restores the raster but the frontend history entry for page ops
  is raster-only, as before.
- The document-level `crop_region` command is still available and still deletes
  pages outside the rectangle; it is no longer wired to the editor's crop
  actions.
- The context menu does not flip when opened near the right/bottom edge.
- Shape default stroke is white; the fill is also white, so a new shape is
  invisible on a white page until the user changes the fill or the stroke.
