import { svelte } from "@sveltejs/vite-plugin-svelte";
import { defineConfig } from "vitest/config";
import { readFileSync } from "node:fs";

// The built module (module.json, the .html pages, separate .js and .css files, no inline scripts) goes to "okpack.out".
const pkg = JSON.parse(readFileSync(new URL("./package.json", import.meta.url), "utf8"));

export default defineConfig({
  plugins: [svelte()],
  base: "./",
  build: {
    outDir: pkg.okpack.out,
    emptyOutDir: true,
    target: "es2022",
    cssCodeSplit: false,
    assetsInlineLimit: 0,
    modulePreload: { polyfill: false },
    rollupOptions: { input: { index: "index.html", quick: "quick.html", headless: "headless.html" } },
  },
  test: { include: ["src/**/*.test.ts", "../_shared/**/*.test.ts"] },
});
