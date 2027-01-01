# Cardinal web reader

Opens a `.cardinal` file in the browser and shows its diagrams and documents, read-only. The diagrams are painted on a
`<canvas>` from the primitives the Rust core draws (`crates/cardinal-web`), and the documents are the core's Typst
pages as SVG. The interface is React with shadcn/ui on Vite.

## Build

```sh
web/build.sh
```

It builds `cardinal-web` for `wasm32-unknown-unknown` in release, writes the JavaScript glue with `wasm-bindgen`
into `web/src/core/` (installing the `wasm-bindgen-cli` that matches `Cargo.lock` if needed), and bundles the app into
`web/dist/`. Set `CARGO_TOOLCHAIN` (for example `+stable-x86_64-pc-windows-gnullvm`) and `CARGO_TARGET_DIR` to use a
given toolchain and target directory.

`web/dist/` is a static site: serve it from any HTTP server. After one build, `npm run dev` in `web/` serves the app
with hot reload; run `build.sh` again when the Rust changes.
