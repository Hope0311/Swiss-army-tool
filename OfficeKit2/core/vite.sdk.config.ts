import { defineConfig } from 'vite'

// Builds the module SDK (sdk/ok.ts) into the single file the core serves at /_sdk/ok.js
export default defineConfig({
  publicDir: false,
  build: {
    target: 'es2019',
    outDir: 'src-tauri/sdk',
    emptyOutDir: false,
    minify: true,
    lib: { entry: 'sdk/ok.ts', formats: ['iife'], name: 'okSdk', fileName: () => 'ok.js' },
  },
})
