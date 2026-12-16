# Module starter: Svelte + TypeScript

A ready-to-build OfficeKit 2.0 module. The **source** is here; the **build output** (`dist/`) is a normal module folder.

## Make your own module (about 2 minutes)

1. **Copy this folder** to `OfficeKit2/modules-src/<your-id>/` (the id uses lowercase letters, digits and `-`, for example `my-tool`).
2. In the copy, open `public/module.json` and set `id` to your id (and the `name`, `description`...). In `package.json` set `"name"` to your id, and change `"okpack": { "out": "dist" }` to `"okpack": { "out": "../../modules/<your-id>" }` so the build lands where OfficeKit looks.
3. Open a terminal in the copy and run:

   ```
   npm install
   npm run build
   ```

   The build checks the module with OfficeKit's own rules and tells you in plain English what is wrong, if anything.
4. Start OfficeKit, open **Settings → Modules → Reload modules**, press **Turn on** next to your module, then **Allow**. It appears in the sidebar.

`okpack` checks modules with OfficeKit's own program. It uses your own build if there is one, otherwise the ready-made `OfficeKit2/release/OfficeKit2.exe`. If it says it can't find it, build OfficeKit (`cd OfficeKit2/core`, `npm run tauri build -- --no-bundle`) or set `OKPACK_EXE` to the path of `officekit2-core.exe`.

## While you work

- `npm run watch` rebuilds when you save. In a development build of OfficeKit the open module reloads by itself.
- `npm run check` type-checks the Svelte code and re-checks the built folder.
- `npm run pack` writes `<id>-<version>.okmod` (a zip of the built folder) to share. Installing `.okmod` files comes in a later version; for now copy the folder into the modules folder.

## What is where

| File | What it is |
| --- | --- |
| `public/module.json` | The manifest: name, pages, commands, hotkeys, pop-ups, settings, permissions. Copied unchanged into the build. |
| `public/icon.svg` | The icon shown in the sidebar and in Settings. |
| `index.html` | The page. It loads OfficeKit's styles and SDK (`/_sdk/ok.css`, `/_sdk/ok.js`) and your code. |
| `src/main.ts`, `src/App.svelte` | Your code. |
| `src/ok.d.ts` | Types for the `ok` SDK. Generated from OfficeKit's SDK (`npm run build:types` in `OfficeKit2/core`); don't edit. |

## Rules that come from OfficeKit's isolation

- Code lives in separate `.js` files (the build does this). No inline `<script>` and no `onclick="..."` attributes.
- No internet. Put fonts, images and libraries inside the module.
- No browser storage (`localStorage`...). Use `ok.storage` and `ok.files`.
- A module only gets the permissions it lists in `module.json` **and** the user approves.

The full reference is `OfficeKit2/docs/module-api.md`.
