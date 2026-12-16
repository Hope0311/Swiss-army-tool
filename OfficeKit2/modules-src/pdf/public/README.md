# PDF tools

Everything happens on this computer. Your original files are never changed.

## What you can do
- **Merge:** combine PDFs in the order you set (drag the rows or use the arrows).
- **Organise pages:** page thumbnails; drag to reorder, rotate, remove, then save as a new PDF.
- **Split / extract:** pages `1-3, 5, 8-10` into one PDF, one PDF per range, a new PDF every N pages, or one per page.
- **Pictures to PDF:** JPG, PNG, WebP, BMP, GIF and HEIC to one PDF. A4, Letter or the picture's own size; portrait, landscape or matched; margin. Phone photos are turned the right way up.
- **PDF to pictures:** PNG or JPG, 72 to 600 DPI, all pages or the ones you name.
- **PDF to Excel:** a spreadsheet from the text of a PDF (one sheet per page, or everything on one). Scanned PDFs have no text, and you are told so.
- **Reduce size:** makes a smaller copy by turning each page into a picture. It says so before you start, and saves nothing if the copy wouldn't be smaller.

You can also drop PDFs (or pictures, or a folder of pictures) anywhere on the page: they go to the tool that fits.

## Where the results go
One result (merge, edit, extract, pictures to PDF, Excel, reduce): the Windows **Save as** window opens. Many results (split into several files, PDF to pictures): you choose a folder once and they all go in it. **Nothing is overwritten**: a clash becomes `name (2).pdf`.

## Permissions
- **Ask you to choose files, then read the ones you choose** (`files:pick`).
- **Ask you where to save files (or which folder to save them in), then save them there** (`files:save`).

It has no internet access: pdf.js's fonts and data are inside this module's folder.

## Building
`npm install`, then `npm run build` (copies pdf.js's data, writes `OfficeKit2/modules/pdf/`), `npm test` for the tests.
