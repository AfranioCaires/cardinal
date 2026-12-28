---
paths:
  - ".github/**"
  - "scripts/**"
---

# CI and releases

- `.github/workflows/build.yml` runs on every push and pull request. It runs clippy with `-D warnings`, the tests,
  and the wasm check. Publishing follows `docs/releasing.md`: `next` publishes pre-releases, and `main` releases only
  when release-please's Release PR is merged.
- release-please owns `version.txt`, `.release-please-manifest.json` and `CHANGELOG.md`; never edit them by hand.
  Commit messages decide the next version, so keep them Conventional.
- CI runs the latest stable Rust. A new clippy can report warnings that an older local toolchain misses, so run
  `rustup update` before chasing a CI-only failure.
- Pin actions to a major version (`actions/checkout@v7`), and keep them on releases that run on the current Node
  runtime.
- The 32-bit and ARM Windows builds are experimental. They must not block a release.
