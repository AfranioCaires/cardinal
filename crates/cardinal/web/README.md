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

## Installing and deploying

The page is an installable app (PWA): `public/manifest.webmanifest`, the icons in `public/icons/` and the service
worker `public/sw.js`, which keeps the app working offline. A browser tab opens straight on the start screen; the
first-run setup only runs in the installed app.

`dist/` is a static site. `vercel.json` sets its cache headers and turns off Vercel's own builds on push, which have no Rust. On every push to
`main`, the `site` job of `.github/workflows/build.yml` builds it and deploys it to Vercel. It needs the repository
variables `VERCEL_ORG_ID` and `VERCEL_PROJECT_ID` and the secret `VERCEL_TOKEN`; without them the job is skipped.

## Embedding in a host page

Open the app with `?host=1` inside an iframe (`sandbox="allow-scripts"` is enough) and it talks to the page that
embeds it through `postMessage`; the messages are described in `crates/cardinal-core/src/bridge.rs`.
`dev/host-test.html` is a simulated host: run `npm run dev` and open `/dev/host-test.html`. It lives outside `public/`
so that it does not end up in `dist/`.

`dist/version.txt` has two lines, `cardinal <version>` (the workspace version) and `format <n>` (the highest file
format version the editor reads). `build-wasm.sh` writes it.
