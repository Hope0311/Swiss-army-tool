import { svelte } from "@sveltejs/vite-plugin-svelte";
import { defineConfig } from "vite";
import { readFileSync } from "node:fs";

// The finished module (module.json, index.html, separate .js and .css files) is written to "okpack.out" in package.json.
const pkg = JSON.parse(readFileSync(new URL("./package.json", import.meta.url), "utf8"));

export default defineConfig({
  plugins: [svelte()],
  base: "./",
  build: {
    outDir: pkg.okpack.out,
    emptyOutDir: true,
    target: "es2022",
    cssCodeSplit: false, // one style.css, no inline styles
    assetsInlineLimit: 0,
    modulePreload: { polyfill: false }, // keeps the page free of inline scripts
  },
});
