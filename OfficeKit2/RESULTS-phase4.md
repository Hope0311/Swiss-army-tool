# OfficeKit 2.0 – Phase 4 results (Images and PDF tools)

Branch `v3-everyday` (not committed yet). Contacts was already ported in Phase 3, so Phase 4 is **Images** (Convert + Black & white) and **PDF tools** (7 tools), both as ordinary modules (`modules-src/<id>/` → built output in `modules/<id>/`).

## What was built

**Core (small)** – documented in `docs/api-changes.md` §7 and `docs/module-api.md`
- `ok.files.pickFolder()` and `ok.files.saveInto(folder, name, data)` (permission `files:save`, wording updated). The module gets an opaque handle; it can save into the folder, never read or list it. Never overwrites (`name (2).ext`); one plain file name only; program/script types (`.exe .bat .cmd .lnk .ps1 .js …`) refused.
- Module pages receive dropped files and folders (`File` objects, never paths).

**Modules**
- `images` (permissions `files:pick`, `files:save`): Convert (PNG/JPG/WebP/BMP/GIF/HEIC → JPG/PNG/WebP, resize modes, strip/keep metadata, before/after sizes, batch, Stop) and Black & white (Otsu auto, manual cutoff, per-picture cutoff, invert, dither, zoom/pan preview, PNG/JPG/WebP/BMP 8-bit/1-bit).
- `pdf` (same permissions): Merge, Organise pages, Split/extract, Pictures to PDF, PDF to pictures, PDF to Excel, Reduce size. pdf.js's fonts, cmaps and wasm are inside the module folder (offline).
- Shared code in `modules-src/_shared/` (`files.ts`, `output.ts`, `format.ts`, `prefs.ts`, `worker.ts`, `tools.css`, `img/`).

**Differences from OfficeKit 1.0** (a module can't see real paths)
- No "save next to the original": one result uses the Windows Save as window; batches go into a folder the person picks once (remembered until the tool is closed).
- No "Open / Show in folder" buttons, and no "Add a folder…" button (folders can be dropped on the page instead).
- PDF to pictures saves `name_page_1.png` … into the chosen folder (no sub-folder).
- Last-used options are kept in module storage.

## A real problem the real-app test found
Module pages run in a sandbox with **no origin**. `new Worker(url)` for the module's own file is refused ("cannot be accessed from origin null") and blob *module* workers don't start either. Classic blob workers do. `_shared/worker.ts` therefore fetches the worker's code and starts it from a blob; the image worker is built as one `iife` script, and pdf.js's worker gets `export`/`import.meta.url` stripped. The CSP and sandbox were **not** loosened.

## Tests
| Check | Result |
| --- | --- |
| `cargo test --lib` | **75 pass** (2 new: save-name rules incl. 25 bad names, no-overwrite naming) |
| Vitest: images / pdf | **53 / 64 pass** (ported 1.0 tests run unchanged: image maths, EXIF, Otsu/dither/BMP, page ranges, layout, tables, xlsx, sortable) |
| `svelte-check`, `okpack check` | clean on both modules |
| `measure.ps1 -Mode files` (new, `autotest4.rs`) | **29 / 29 pass** in the real core |
| `nosy` | the 2 new checks (4a2, 4a3: `pickFolder` / `saveInto` without the permission) pass; see the note below |

`-Mode files` drops real `File` objects on each module page, presses the buttons and inspects the saved files: JPG converted and a real JPEG; black & white PNG with a pure 0/255 preview; a broken `.heic` makes the **HEIC WebAssembly decoder start in its worker** and refuse the file in plain words; merge (3 pages, reopened to prove it), organise, split into two PDFs in the chosen folder, pictures to PDF, PDF to two PNGs (pdf.js rendering), PDF to Excel (zip holding the table text), reduce.

## Not verified / known issues
- **Alert-window checks fail in this environment, with or without my changes.** `nosy` (1 check: "alert window shows HTML as plain words") and `everyday` (8 checks about alerts) fail identically on a clean build of the Phase 3 commit, so this is not from Phase 4. I did not find the cause.
- **Organise thumbnails are not checked by script**: the harness's module window is 2×2 pixels, so the lazy thumbnails never come into view. pdf.js itself is proven by PDF to pictures. Someone should open Organise by eye.
- **No real HEIC photo** was available: only the decoder start-up and its error path are tested, not a successful decode.
- Not looked at by eye at all (no screenshots): layout of both modules in light/dark.
- **Not measured**: memory per open module and timings (Phase 3 style). The image worker script is ~2 MB because the HEIC decoder is inlined (it loads only when a picture is converted).
- Nothing is committed.
