# Multi-Document architecture plan

Status: **research + plan only**. This document does not change the shipped
single-writer architecture. Nothing here was implemented in this pass; it is the
concrete blueprint required before any multi-document work starts.

Sources inspected: `src-tauri/src/state.rs`, `lib.rs`, `windows.rs`,
`project.rs`, `pages.rs`, `sticher.rs`, `ocr.rs`, `offline_mt.rs`, `ai.rs`, and
`src/App.tsx` (the frontend editor state). Cross-referenced with
`docs/MULTI_WINDOW_UX.md`, `docs/MULTI_WINDOW_STABILIZATION_REPORT.md`,
`docs/MULTI_WINDOW_FINAL_AUDIT.md`.

---

## 1. Current state of the architecture

Today the process holds exactly **one document**. The model that made
multi-window safe is "single-writer editor + read-only satellites":

- `state::AppState` (`state.rs:464`) owns `doc: Mutex<Option<Document>>` — a
  single `Document` with `original`, `clean`, `history`, `index`, `title`,
  `path`, `pages`, `page_infos`. There is no id and no registry of documents.
- All raster commands (`get_tile`, `page_thumbnail`, `document_info`,
  `crop_page`, page ops, export) lock the same `AppState.doc`.
- `AppState` also holds process-global singletons: `startup_path`,
  `current_project` (single save path), `ocr_cancel: AtomicBool`.
- `windows::WindowRegistry` (`windows.rs:43`) keeps one `HashMap<String,
  WindowInfo>` of satellite windows tagged `view-N`, one global `snapshot:
  Mutex<Option<Value>>`, one `dirty` flag and one `close_allowed` flag. The
  snapshot is the whole editor state (`doc/rev/items/ocr/translations/versions/
  layers/meta`) published by the main window; satellites render it read-only.
- The frontend (`App.tsx` → `EditorApp`) keeps the entire editor state in one
  component: `items`, `ocrRegions`, `translations`, `versions`, `glossary`,
  `layers`, `meta`, `history`, plus refs (`itemsRef`, `translationsRef`, …).
  All are module/singleton per window. Undo/redo is split: raster history in
  Rust (`Document.history`), vector history as `items` snapshots in `App.tsx`.
- Persistence (`project.rs`) saves one project directory (`clean.png`,
  `original.jpg`, `project.json`). `session.json` + `autosave.zpproj` in the
  data dir drive crash recovery for the single document.
- OCR (`ocr.rs`) and offline MT (`offline_mt.rs`) are process-global or keyed
  only by the active document; `ocr_cancel` is one flag.

**Consequence:** opening a second chapter replaces the first. Satellites always
belong to the one document. `MW-L01` (Multi-Document) is the open item this plan
addresses.

---

## 2. Change points (what has to become per-document)

| # | Location | Today | Needed |
|---|----------|-------|--------|
| C1 | `AppState.doc` | `Mutex<Option<Document>>` | `DocumentRegistry { docs: HashMap<DocId, Arc<DocumentEntry>>, active: DocId }` |
| C2 | `Document` | fields inline | add `doc_id`, own `history`, own `page_infos`; wrap in `Arc<Mutex<Document>>` per entry |
| C3 | `AppState.current_project` | one path | `HashMap<DocId, PathBuf>` or move into `Document` |
| C4 | `AppState.ocr_cancel` | one `AtomicBool` | one cancel token inside each `DocumentEntry` |
| C5 | `windows::WindowRegistry.snapshot/dirty` | one snapshot + one dirty | keyed by `DocId` (snapshot map, dirty map) |
| C6 | `WindowInfo` | window only | add `doc_id`; satellites bound to a document |
| C7 | `windows.rs` publish/accept | single seq | per-doc `seq` |
| C8 | `src/App.tsx` stores | one set of `useState`/refs | per-document editor store (keyed by `docId`) or one `EditorApp` instance per open tab |
| C9 | vector history | snapshots in `App.tsx` | snapshots stored per `docId` |
| C10 | `project.rs` session/recovery | single `session.json` | `sessions.json` listing open docs + per-doc autosave |
| C11 | IPC commands | implicit "the doc" | take `docId` (or resolve from the calling window → its doc) |
| C12 | `pages.rs` / export | operate on the single `doc` | operate on `registry.get(docId)` |
| C13 | tile cache / thumbnails | none cached; recomputed from `doc` | per-doc cache key `(docId, page, layer, rect)` |
| C14 | OCR/AI state | global cancel + `App.tsx` translation state | per-doc cancel + per-doc translations/AI queue |

---

## 3. Proposed architecture

**Goal:** N independent documents in one process, each a self-contained
single-writer unit, with satellites bound to a specific document. No CRDT/OT;
two windows never write the same document.

### 3.1 Backend

```
DocumentId = uuid (string, stable, persisted in project.json as docId)

struct DocumentEntry {
    id: DocumentId,
    doc: Mutex<Document>,          // raster + raster history
    cancel: CancelToken,           // OCR / offline MT / AI abort
    project_path: Mutex<Option<PathBuf>>,
    dirty: AtomicBool,
    rev: AtomicU64,
    // vector/OCR/translation state stays in the frontend; the backend only
    // mirrors it through the per-doc snapshot for satellites.
}

struct DocumentRegistry {
    docs: RwLock<HashMap<DocumentId, Arc<DocumentEntry>>>,
    active: RwLock<Option<DocumentId>>,
    snapshots: RwLock<HashMap<DocumentId, Value>>,
    snapshot_seq: RwLock<HashMap<DocumentId, u64>>,
}
```

- `AppState` becomes `{ registry: DocumentRegistry, windows: WindowRegistry }`.
- Every command that touches a document takes `doc_id: String` as the first
  argument OR resolves it from the caller window label (main window → its
  active doc; satellite → `WindowInfo.doc_id`). Prefer explicit `doc_id` from
  the main window and window-resolved for satellites.
- `WindowRegistry.snapshot`/`dirty` move behind a `doc_id` key. A satellite
  rejects (ignores) events whose `docId` differs from its own — the anti
  cross-contamination guarantee.

### 3.2 Resource ownership and memory

- `Document` raster buffers are the dominant cost (chapter strip can be 800×
  41240 RGB ≈ 100 MB + `original`). Naively holding many open documents will
  blow RSS. Mitigation:
  - lazy load: open a document by reading only `project.json` metadata +
    `page_infos`; load `clean`/`original` rasters on first render of that doc;
  - an LRU of *raster-resident* documents (e.g. 2–3) that evicts rasters to
    disk (`clean.png`/`original.jpg`) while keeping metadata/history metadata;
  - history is already compressed (`SNAPSHOT_COMPRESSION`) but per-doc budget
    must be enforced globally (`MAX_HISTORY_BYTES` becomes a registry budget).

### 3.3 Frontend

Two viable shapes; recommend **B** long-term, ship **A** first.

- **A (incremental):** keep one `EditorApp` but move its state into a
  `Map<docId, EditorStore>` (Zustand or a reducer keyed by `docId`). A document
  tab bar switches the "active store"; only the active store is subscribed by
  `CanvasStage`. Satellites keep reading the Rust snapshot.
- **B (clean):** one `EditorApp` instance per open document, mounted in tabs,
  inactive ones unmounted but their store retained. Heavier but isolates Konva
  and listeners naturally.

Either way, `items`, `ocrRegions`, `translations`, `versions`, `glossary`,
`layers`, `meta`, vector `history`, and inline-edit state become per-doc.

### 3.4 Window model

```
main window
  ├─ document tab strip (doc1, doc2, …)   ← new UI
  ├─ active EditorApp(docId = active)
  └─ satellites: view-N { doc_id }
```

- "New window for this document" keeps the current single-writer semantics; a
  satellite is always pinned to one `docId`.
- Closing a document closes only its satellites; other documents/satellites are
  untouched. Closing the last document returns to the start screen.

---

## 4. Data-flow

### 4.1 Open a second document

```
UI: "Open chapter/project B"
  → invoke open_project(docId="B", path)            (or openChapter)
  → registry.insert(B, load_metadata(path))         (rasters lazy)
  → frontend creates EditorStore(B), subscribes it
  → tab strip shows B, active=B
  (A unchanged; A's satellites keep their snapshot seq)
```

### 4.2 Satellite publish (per document)

```
EditorApp(active=A) state change
  → debounce 150ms → invoke publish_window_snapshot(docId=A, snapshot{seq})
  → registry.snapshots[A] = snapshot (only if seq newer)
  → emit "zps://window-snapshot" {docId:A, snapshot}
Satellite(view-3, doc_id=A)
  → receives event; if docId != A → ignore
  → else isNewerSnapshot? render
Satellite(view-5, doc_id=B) → ignores A's events entirely
```

### 4.3 Undo / redo

Each `DocumentEntry` owns both:
- raster history inside `Document.history` (unchanged), and
- vector history stored per `docId` (frontend or mirrored into the entry).

`undo(docId)` only touches that entry. Ctrl+Z goes to the active document of the
focused window.

### 4.4 Save / recovery

- `save_project(docId, path)` writes that doc's `project.json` (+ `docId`).
- Autosave: one `autosave-<docId>.zpproj` per dirty document.
- `session.json` becomes `sessions.json`:
  ```json
  { "version": 2, "open": [ {"docId":"…","kind":"chapter|project","path":"…","active":true} ] }
  ```
  On restart, offer to restore all listed documents; missing paths are reported
  per document without aborting the rest.

---

## 5. Migration plan

1. **Schema first, behaviour unchanged.** Add `docId` to `project.json`
   (default: derive a stable id from path when absent). Keep reading old
   projects with no `docId` (assign on open, do not rewrite until save).
2. **Introduce `DocumentRegistry` behind existing commands.** Keep
   `AppState.doc` as a thin view onto `registry.active()` so the whole app keeps
   working with one document while the plumbing lands (strangler pattern).
3. **Thread `doc_id` through IPC.** Frontend sends the id; backend resolves via
   registry. With one open document this is a no-op but proves the contract.
4. **Per-doc snapshot/dirty/seq in `WindowRegistry`.** With one document
   identical behaviour; add `doc_id` to `WindowInfo` and the satellite ignore
   rule.
5. **Frontend store keyed by `docId`.** Land tabs + document switching; keep a
   single active subscription first, then allow background stores.
6. **Multi-doc session restore** and per-doc autosave.
7. **LRU raster eviction** to cap memory.

Each step is independently shippable and keeps the single-document path working.

---

## 6. Backward compatibility

- Old `project.json` without `docId` loads (id generated, persisted on next
  save). No forced migration prompt.
- Old `session.json` (single object) is read and treated as
  `sessions.json.open = [that one]`.
- Existing workspaces (`workspaces.json`) reference one document; preserve
  `MW-L10` behaviour (offer restore only when the doc exists).
- Satellites from an older build (label `view-N`, no `doc_id`) default to the
  active document — acceptable because there is only one at upgrade time.
- Public file formats (PNG/JPEG/ZIP/CBZ/PSD export) are unchanged.

---

## 7. Implementation phases (rough)

| Phase | Scope | Effort | Risk |
|-------|-------|--------|------|
| P0 | `docId` in schema + registry facade, single doc | S | low |
| P1 | `doc_id` threaded through IPC + window binding + per-doc snapshot | M | medium |
| P2 | Frontend per-doc store + tab strip + switching | L | medium |
| P3 | Multi-doc session restore + per-doc autosave | M | medium |
| P4 | LRU raster eviction + global history budget | M | high (memory) |
| P5 | Per-doc OCR/MT/AI cancel + independent queues | M | medium |

---

## 8. Complexity estimate

Large. This is a cross-cutting change touching every document-scoped command,
the window registry, the frontend editor store and session/recovery. Phases P0–
P1 are mechanical and low risk; P2–P5 are where regressions hide. Realistically a
multi-week effort with a dedicated test pass. It must **not** be attempted as a
partial rewrite on top of the stable single-writer path.

---

## 9. Risks

- **Memory blow-up** holding several large chapter rasters (biggest risk; needs
  LRU + lazy load from day one).
- **Cross-document contamination** if any command or event lacks `docId` — a
  satellite shows another doc's snapshot or an export writes the wrong doc.
- **Undo/redo confusion** if raster and vector histories are not both keyed by
  doc.
- **Save/autosave collisions** writing one `autosave.zpproj` for two documents.
- **Startup/session restore races** opening documents in parallel.
- **Existing single-doc invariants** (dirty flag, close prompt, recovery,
  workspace offer) quietly breaking.
- **Tests** currently assume one document; many will need a `docId` fixture.

---

## 10. Required tests

- Registry: insert/get/remove per `docId`; active switching; missing id errors.
- Commands: `get_tile`, `page_thumbnail`, `crop_page`, export return data for
  the requested `docId` and never for another.
- Snapshot: a satellite bound to A ignores B's `zps://window-snapshot`; per-doc
  `seq` monotonicity.
- Undo/redo: independent per document (raster + vector).
- OCR/MT cancel: cancelling doc A does not stop doc B.
- Save/autosave/session: two documents saved and restored independently;
  missing path for one does not abort the other.
- Backward compat: load a pre-`docId` project and a single-object
  `session.json`.
- Memory: opening 3 large chapters stays under an RSS cap with LRU eviction.
- GUI: two documents open, edit each, satellites bound correctly, close one
  without affecting the other, restart and restore both.

These extend the existing single-document suites rather than replacing them.
