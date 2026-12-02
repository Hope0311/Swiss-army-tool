# Addendum: Binarize feature (inside the Images module) + a safe module/update system for OfficeKit

Give this to Claude Code in the same OfficeKit project (after `OfficeKit-build-prompt.md`). Say: "Read `OfficeKit-binarize-and-modules-addendum.md` and apply it to the existing OfficeKit codebase, following its existing conventions. Give me a plan first."

---

## Part A — New mode inside the existing "Images" module: Binarize (colour → black & white)

No new sidebar tab. The existing **Images** module gets a second mode alongside **Convert** (the existing format/resize/compress tool): a mode switch at the top of the module, e.g. a segmented control **Convert | Binarize**, so both tools live under the one Images tab and share the same drop zone, file list, batch UI and output-folder logic.

Binarize converts colour images to pure black & white (1-bit look) using a threshold, with both an automatic suggestion and manual control, and supports bulk processing. It reuses the Images module's existing settings file (`settings/images.json`) with its own sub-section (e.g. `{"convert": {...}, "binarize": {...}}`) rather than a separate settings file, since it's one module now.

### How thresholding should work
- Convert to grayscale, then every pixel becomes pure black or pure white based on a threshold value (0–255).
- **Otsu's method** computes the best threshold automatically per image (it finds the cutoff that best separates the image into two groups). Run it on every image when the mode is "Auto".
- Give the user **both**:
  - **Auto (Otsu)** — default. Each image gets its own computed threshold.
  - **Manual slider (0–255)** — overrides Otsu with one fixed threshold applied to all images in the batch. Live preview updates as the slider moves (debounce ~50ms so it stays smooth).
  - A **"Suggest"** button while in Manual mode that fills the slider with the Otsu value for the currently previewed image, as a starting point to fine-tune from.
- Extra options (checkboxes, off by default):
  - **Invert** (black ↔ white swap)
  - **Dither** (Floyd–Steinberg) instead of a hard cutoff — useful for printing, gives a halftone look instead of flat black/white
- Implement in the frontend using Canvas/WASM (same pattern as the existing Image converter module) — no new Rust needed, since this is pure pixel math. This also keeps it a **drop-in, frontend-only module** (see Part B).

### Single image flow
- Drop or pick an image → live preview: original | result, side by side, with the slider between them.
- Zoom/pan on the preview for checking fine detail (e.g. small text).

### Bulk flow
- Drop a folder or multiple files → thumbnail grid.
- Settings (mode, threshold, invert, dither) apply to the whole batch, but let the user **override per-image** if one image needs a different threshold (small "..." menu on each thumbnail).
- Progress bar; cancel mid-batch.
- Output: same formats as the Image module (PNG/JPG/WebP/BMP), 1-bit-look images saved as standard 8-bit grayscale PNG by default (true 1-bit TIFF/BMP as an advanced option, since not all viewers handle 1-bit well).
- Save next to originals with a suffix (e.g. `_bw`) or to a chosen output folder — same confirmation/overwrite rules as the rest of the app.
- Remember last-used settings, same as the Image module.

### Tests
- Otsu implementation against a few known test images/histograms with a known expected threshold.
- Dithering output shape (not pixel-exact, just sane: output is binary, no mid-grey values).

---


