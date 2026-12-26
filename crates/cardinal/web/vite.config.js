import { defineConfig } from "vite";

// Link previews only read full addresses, so the share tags in index.html are built from the site's own address.
const site = (process.env.SITE_URL || "https://cardinal.afran.io").replace(/\/$/, "");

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
  plugins: [{ name: "site-address", transformIndexHtml: (html) => html.replaceAll("__SITE__", site) }],
});
