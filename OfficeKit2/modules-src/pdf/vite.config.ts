import { svelte } from "@sveltejs/vite-plugin-svelte";
import { defineConfig } from "vitest/config";
import { readFileSync } from "node:fs";
import { fileURLToPath } from "node:url";

// The built module (module.json, the .html pages, separate .js and .css files, no inline scripts) goes to "okpack.out".
const pkg = JSON.parse(readFileSync(new URL("./package.json", import.meta.url), "utf8"));
const here = (p: string) => fileURLToPath(new URL(p, import.meta.url));

export default defineConfig({
  plugins: [svelte()],
  base: "./",
  // the shared image worker (../_shared/img) lives outside this folder, so tell it where this module's packages are
  resolve: { alias: [{ find: /^libheif-js\//, replacement: here("./node_modules/libheif-js/") }] },
  // one self-contained script per worker (see _shared/worker.ts)
  worker: { format: "iife" },
  build: {
    outDir: pkg.okpack.out,
    emptyOutDir: true,
    target: "es2022",
    cssCodeSplit: false,
    assetsInlineLimit: 0,
    modulePreload: { polyfill: false },
    chunkSizeWarningLimit: 4000,
    rollupOptions: { input: { index: "index.html" } },
  },
  test: { include: ["src/**/*.test.ts", "../_shared/**/*.test.ts"] },
});
