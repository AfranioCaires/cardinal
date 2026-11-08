import { defineConfig } from "vite";

export default defineConfig({
  base: "./",
  server: { port: 5173 },
  preview: { port: 4173 },
  build: {
    target: "es2022",
    assetsInlineLimit: 0,
    chunkSizeWarningLimit: 1024,
  },
  // wasm-bindgen's glue loads the .wasm by URL; pre-bundling would break it.
  optimizeDeps: { exclude: ["./pkg/cardinal.js"] },
});
