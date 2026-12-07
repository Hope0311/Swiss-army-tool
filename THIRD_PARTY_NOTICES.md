# Third-party notices

OfficeKit itself is MIT-licensed. It bundles or depends on the following. Full license texts ship with each package in `node_modules` / the Cargo registry, and the PDF.js asset licenses are included in `OfficeKit2/modules/pdf/pdfjs/**/LICENSE*`.

| Component | License | Used by |
|---|---|---|
| Tauri 2 and plugins (global-shortcut, dialog, clipboard-manager, single-instance, autostart, notification) | MIT / Apache-2.0 | core |
| Svelte 5, Vite | MIT | core, modules |
| serde, serde_json, base64, rand, chrono | MIT / Apache-2.0 | core |
| pdf-lib | MIT | pdf module |
| pdfjs-dist (PDF.js, with cmaps, fonts, wasm decoders) | Apache-2.0 (+ bundled font/codec licenses, see above) | pdf module |
| **libheif-js** | **LGPL-3.0** | images, pdf modules (HEIC decoding) |

## LGPL note (libheif-js)
libheif-js is included in the built module bundles. To honor LGPL-3.0, keep this notice, keep the library replaceable (it is a separate dependency in `package.json`, rebuilt from source with `npm run build` in the module), and link to its source: https://github.com/catdad-experiments/libheif-js . If you prefer to avoid LGPL, remove HEIC support.

> Maintainers: regenerate this list before each release (e.g. `cargo about` / `npx license-checker`) so it stays accurate.
