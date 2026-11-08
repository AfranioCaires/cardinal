# Cardinal on the web

The Rust app compiled to wasm (`pkg/`) and served by [Vite](https://vite.dev).

```sh
npm install
npm run wasm      # builds the Rust app into pkg/ (cargo + wasm-bindgen)
npm run dev       # http://localhost:5173, reloads when pkg/ changes
npm run build     # writes dist/, ready for any static host
npm run preview   # serves dist/ at http://localhost:4173
```

`npm run all` runs `wasm` and `build` together. It needs the
`wasm32-unknown-unknown` target and `wasm-bindgen-cli` 0.2.130 (the same
version as `Cargo.lock`).
