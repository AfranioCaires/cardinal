# Releasing

Work moves through three steps. `.github/workflows/build.yml` does the publishing; the tests run on every push and
pull request.

1. **Feature branches** merge into `next`.
2. **Cardinal Next** (`next`) is the beta. Every push to it builds every platform into a GitHub pre-release
   `vX.Y.Z-next.N` and deploys the site to <https://next-cardinal.afran.io>. `X.Y.Z` is one minor step past the last
   stable version in `version.txt`; `N` is the run number.
3. **Release candidate.** When `next` is ready, run the Build workflow by hand on `next` with `rc` ticked
   (Actions → Build → Run workflow). It publishes `vX.Y.Z-rc.N` the same way.
4. **Stable** (`main`). Merge `next` into `main`. release-please opens or updates a Release PR with the version and
   `CHANGELOG.md`, both read from the Conventional Commits. Merging that PR tags `vX.Y.Z`, builds every platform into
   the release, and deploys the site to <https://cardinal.afran.io>. Other pushes to `main` only run the tests.

Pre-releases never become the latest release, so the in-app updater keeps stable installs on stable versions.

## One-time setup

- **Vercel:** in the project, add the domain `next-cardinal.afran.io`. At the DNS of `afran.io`, add a CNAME
  `next-cardinal` pointing to `cname.vercel-dns.com`.
- **GitHub:** Settings → Actions → General → Workflow permissions: allow GitHub Actions to create and approve pull
  requests, so release-please can open the Release PR.
- **Branch:** create `next` from `main` the first time.
