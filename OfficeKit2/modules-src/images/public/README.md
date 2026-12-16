# Images

Convert pictures, resize them, or turn them black and white. Everything happens on this computer.

## What you can do
- **Convert:** PNG, JPG, WebP, BMP, GIF and **HEIC** (iPhone photos) to JPG, PNG or WebP. Resize by percentage, to fit inside a size, or to an exact size. Remove camera and location info (or keep it when a JPG stays a JPG). Before and after sizes for every picture and a total.
- **Black & white:** colour to pure black and white. *Auto* finds the best cutoff for each picture (Otsu's method), or move the slider to set your own for the batch (and give single pictures their own). Invert, dither (halftone, good for printing), zoom and pan the preview. Save as PNG, JPG, WebP or BMP (8-bit grey or true 1-bit).
- **Batches:** add many pictures at once, or drop a whole folder on the page. Progress bar and a Stop button.

## Where the results go
Pick **Save to → Choose…** once; every picture goes into that folder with `_converted` (or `_bw`) added to its name. **Nothing is ever overwritten**: a clash becomes `name (2).jpg`. Your originals are never changed. (A module can't see where your files are, so "next to the original" isn't possible; the folder you choose is remembered until you close the tool.)

## Permissions
- **Ask you to choose files, then read the ones you choose** (`files:pick`): the pictures you add.
- **Ask you where to save files (or which folder to save them in), then save them there** (`files:save`): the results.

Nothing else. It has no internet access.

## Building
`npm install`, then `npm run build` (writes `OfficeKit2/modules/images/`), `npm test` for the tests.
