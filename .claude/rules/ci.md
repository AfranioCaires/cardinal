---
paths:
  - ".github/**"
  - "scripts/**"
---

# CI and releases

- `.github/workflows/build.yml` runs on every push and pull request. It runs clippy with `-D warnings`, the tests,
  and the wasm check. Only a push to `main` builds every platform and publishes a release.
- The release version is the workspace's `major.minor` plus the run number (`v0.1.<run>`). Change `version` in the
  root `Cargo.toml` only to move the minor or major.
- CI runs the latest stable Rust. A new clippy can report warnings that an older local toolchain misses, so run
  `rustup update` before chasing a CI-only failure.
- Pin actions to a major version (`actions/checkout@v7`), and keep them on releases that run on the current Node
  runtime.
- The 32-bit and ARM Windows builds are experimental. They must not block a release.
