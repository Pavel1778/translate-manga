# Verification system

The goal: let an agent (or a human) check the whole project with one command and
get a trustworthy PASS/FAIL, including real GUI behaviour, without relying on
manual clicking.

## One command

```bash
bash scripts/verify_all.sh            # everything (tests + build + GUI smoke)
bash scripts/verify_all.sh --no-gui   # skip Xvfb GUI smoke
bash scripts/verify_all.sh --fast     # tests only (no build, no GUI)
```

Exit code 0 means every check passed. The script installs the Linux build and
GUI tooling if it is missing (this sandbox resets apt packages between runs) and
prints a `PASS:`/`FAIL:` line per step plus a final `RESULT:`.

## Layers

1. **Static + unit (fast, deterministic)**
   - `npx tsc --noEmit`
   - `npx vitest run` (pure logic: tabs, workspace sanitizer, AI isolation,
     tile codec, components, …)
   - `npm run build`
   - `cargo test --locked` — includes the headless integration test below.
   - `cargo clippy --all-targets --locked`, `cargo fmt --check`.

2. **Headless integration (`src-tauri/tests/selftest.rs`, runs in `cargo test`)**
   - Export matrix: builds a synthetic 3-page strip and exports
     `jpg-parts / png / zip / cbz / jpg-long / mobile / psd`; asserts files exist,
     non-empty, correct magic (`FFD8`, `89504E47`, `PK`, `8BPS`) and PSD = one
     file per page.
   - Project roundtrip: `save_project` → `load_project`, asserts dimensions,
     items and meta survive.
   - Per-document autosave/recovery: writes `autosave-<docId>.zpproj`, a session
     with `clean:false`, then checks `recovery_list`/`recover_doc`/`discard_doc`.

3. **Tile payload codec (both sides), unit-tested**
   - Rust `pages::tile_payload_rgba` — `[width_le, height_le, RGBA…]`, clamps
     oversized/out-of-bounds requests, never returns a zero-sized tile
     (`tile_payload_carries_actual_dimensions`,
     `tile_payload_clamps_oversized_and_out_of_bounds_requests`).
   - TS `lib/tileCodec.ts::parseTilePayload` — parses the same header, degrades a
     zero-size tile to 1×1, rejects truncated payloads (`tileCodec.test.ts`).
   This is the regression net for RENDER-TILE-01.

4. **GUI smoke (`scripts/gui_smoke.sh`, needs Xvfb/xdotool/imagemagick)**
   - Builds nothing itself: `verify_all` builds a fresh release binary first and
     passes `ZPS_BIN`.
   - Launches the real binary with three chapter folders (multi-path startup),
     switches tabs, screenshots.
   - The app records frontend runtime errors (`window.onerror`,
     `unhandledrejection`, `console.error`) to `<ZPS_DATA_DIR>/gui-errors.log`
     through the `append_gui_log` command.
   - Fails if the log contains `IndexSizeError`, `sh value is not equal`, or an
     invalid-tile error, or if the screenshot looks blank.

## How to extend

- Add a pure helper (TS/Rust) and a unit test in the same PR; `verify_all` picks
  it up automatically.
- Add a backend scenario to `src-tauri/tests/selftest.rs` (real modules, no GUI).
- Add a GUI scenario to `scripts/gui_smoke.sh` (multi-path launch + xdotool
  actions + assert on `gui-errors.log` and screenshots).

## Honest limits

- The GUI smoke proves "no recorded tile/canvas errors, window renders"; it does
  not pixel-compare content or drive every menu.
- AI providers, real OCR quality and Windows/macOS are not covered here; they
  need real keys/environments and remain tracked in `docs/LIVE_TESTING_ISSUES.md`
  and `docs/MASTER_ISSUE_REGISTRY.md`.
- `gui-errors.log` is a diagnostics aid, not a security boundary; it never
  receives secrets.
