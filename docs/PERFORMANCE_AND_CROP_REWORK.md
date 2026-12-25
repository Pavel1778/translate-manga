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

## 6. Follow-up audit pass

Four items from the review were addressed on the same branch.

### 6.1 New shapes were invisible

The default stroke is white (as requested) and the default fill is white too, so
a shape drawn on a white page looked like nothing happened. The shape was in
fact created and stored, but nothing told the user.

`CanvasStage` now reports the committed shape through `onShapeCreated`; the
editor selects it, leaves the shape tool for Select and opens the Properties
tab. The transformer outline and the style fields appear immediately, and the
same shape is still fully editable. Verified in the GUI: 360 transformer-blue
pixels around the new shape, status bar `Выбор и перемещение`, Properties panel
showing `rect`, size, fill and stroke.

### 6.2 Context menu near screen edges

`lib/contextMenuPlacement.ts` measures the menu and flips it to the other side
of the cursor when it would overflow, clamping as a last resort. Six unit tests
cover room, right edge, bottom edge, bottom-right corner, oversized menu and
negative coordinates. GUI check: a right-click at `y = 950` in a 980 px window
opens the menu at `y = 865…935` (above the cursor) instead of running off-screen.

### 6.3 Large chapters

A synthetic 200-page chapter (1200 × 248000, **297 MP**, 892 MB raw) exposed a
real defect: undo failed with `Memory limit exceeded`. The `image` crate caps a
single decoded allocation at 512 MB by default, which a long webtoon strip
legitimately exceeds.

`util::decode_limits()` raises the caps to the same 600 MP ceiling the rest of
the pipeline already uses, and is applied to snapshot decoding, project loading
and page decoding. A regression test encodes and decodes a 1200 × 150000
snapshot (540 MB decoded) — above the old limit — and checks the pixels.

| Chapter | Open | `crop_page` | End-to-end crop | 100/200 thumbnails | Undo |
| --- | --- | --- | --- | --- | --- |
| 82 pages, 32 MP (real) | 582 ms | 73 ms | 642 ms | 48 ms | 533 ms |
| 100 pages, 148 MP | 1050 ms | 305 ms | 1231 ms | 164 ms | 1477 ms |
| 200 pages, 297 MP | 2175 ms | 606 ms | 2271 ms | 325 ms | 3317 ms |

Undo is `ok` in all three rows; before the fix the 297 MP row failed outright.
Peak RSS of the benchmark harness: 702 MB (chapter 69) and 5.8 GB (297 MP — the
harness deliberately holds a document plus a copy of the strip; the app itself
holds two layers).

### 6.4 GUI regression

Scripted `xdotool` pass on the real build with the 82-page chapter:

| Tool / action | Result |
| --- | --- |
| Rect selection, move, transformer | selection commits, transformer follows |
| Text tool | overlay opens, text renders (2 746 dark px) |
| Brush, eraser, fill, pipette | strokes applied, raster undo works |
| Rectangle, rounded, ellipse, line | created, selected, white stroke |
| Layers panel | lists items, shows style fields |
| Group / ungroup (`Ctrl+G` / `Ctrl+Shift+G`) | no errors, history entries |
| Grid toggle | 31 k grid pixels appear |
| Guides menu | entries present, guide added |
| Undo ×3 / redo ×2 | document returns and reapplies |
| Save project | `project.json` written, shapes stored with `stroke=#ffffff` |
| Crop by selection | `1 / 82 · 800×200`, all 82 pages kept |
| FPS during the pass | 54–62 |

## 7. Full 1.2.1 audit pass

Every tool and panel was exercised on the real build (Xvfb, chapter 69, 82 pages),
and the code was checked for dead paths.

### Code audit

| Check | Result |
| --- | --- |
| `TODO` / `FIXME` / `HACK` in `src` and `src-tauri/src` | none |
| Empty `catch` blocks | none — every one has a comment explaining why |
| No-op menu items (`() => {}`) | none of 102 entries |
| Shortcut ids without a handler | none (`tool.*` handled by prefix) |
| `invoke()` commands missing from `generate_handler!` | none (53 invoked, 55 registered) |
| Unused API wrapper | `historyInfo` (no callers); kept, it mirrors the Rust command |

### GUI audit

| Area | Result |
| --- | --- |
| Selection: rect, ellipse, lasso | all commit and show a marquee |
| Move / transformer | transformer follows selection |
| Text, vertical text | overlay opens, text renders |
| Brush, eraser, fill, pipette, stamp, restore, inpainting | all apply, history grows |
| Shapes: rect, round, ellipse, line | created, selected, white stroke |
| Layers, groups, guides, grid | panels and toggles work |
| Undo / redo | restores raster and vector |
| Page switching, split, crop | `1 / 82` → `2 / 82`, split 82 → 83, crop keeps pages |
| Split View | opens, original left / result right |
| Project versions | created and listed |
| OCR | real Tesseract run: 6 regions found on page 2 |
| Chapter panel | search, styles, presets, glossary render |
| Save / open | `project.json` written with all items |
| Export | page-wise export respects the cropped width (covered by test) |

### Artefacts

`npx tauri build` produces all three bundles now:

- **deb** 5.2 MB — `releases/1.2.1`, attached to the GitHub release.
- **NSIS installer** 3.7 MB — built with `cargo-xwin` + `lld` + `makensis`.
  Verified: NSIS stub is i386, payload is x86-64, WebView2 reference present.
  Not run on real Windows.
- **AppImage** 106 MB — `npx tauri build --bundles appimage` fails without
  `/dev/fuse`, so `scripts/package_appimage_container.sh` unpacks the cached
  linuxdeploy/appimagetool and builds it directly. Smoke-tested: it launches and
  opens the chapter. Uploaded as a release asset (git limit is 100 MB).

`scripts/verify_release.py`: **29 PASS, 0 FAIL**, 1 BLOCKED (updater signature —
the production key belongs to the release owner and is never generated here).

## 8. Remaining limitations

- `crop_page` crops to the selection and centres it on a white strip of the
  original width (same convention as rotate/flip/trim). Page-local crop does not
  change the strip width.
- OCR regions and translations are still reset by page operations (geometry
  changes); undo restores the raster but the frontend history entry for page ops
  is raster-only, as before.
- The document-level `crop_region` command is still available and still deletes
  pages outside the rectangle; it is no longer wired to the editor's crop
  actions.
- A newly created shape is selected and framed, but its white fill still has to
  be changed (or the stroke coloured) before it reads as a bubble cover.
- Peak memory grows with chapter size: a 297 MP strip needs a few GB for two
  layers plus the undo snapshot. Very long chapters are still bounded by
  `MAX_HISTORY_BYTES` and the 600 MP import ceiling.

## Актуальный обзор (2026-12-17)

Новый профиль горячих путей, изменения по модулям и замеры «до/после» —
`docs/RUST_PERFORMANCE_REVIEW.md`. Ключевые цифры на 20 страницах:
end-to-end `crop_page` 435→247 мс, undo 346→216 мс, экспорт PNG 949→120 мс,
тайлы 6,7→1,2 мс.
