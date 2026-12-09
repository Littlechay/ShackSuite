# Making a release

Releases are built and published by GitHub Actions (`.github/workflows/release.yml`) when a
version tag is pushed. Nothing needs building on your own computer.

## What gets built

| Download | What it is | Platforms |
|---|---|---|
| `ShackSuite_…` | The Logbook with the Shack Server beside it. The Logbook starts the server when it opens (unless one is already running) and stops it when it closes | Windows (`-setup.exe`, `.msi`), Linux (`.deb`, `.rpm`, `.AppImage`), macOS (`.dmg`, Apple silicon) |
| `ShackSuite-Logbook_…` | The Logbook on its own | The same |
| `ShackSuite-Server_…` | The server on its own, zipped with `LICENSE` and `packaging/README-SERVER.txt` | Windows x64, Linux x64 and ARM64 (Raspberry Pi), macOS ARM64 |

Both installers come from the one Tauri app in `clients/logbook`. `tauri.conf.json` is the
Logbook on its own; `tauri.suite.conf.json` is laid over it for Shack Suite, adding the server
as an external binary (`src-tauri/binaries/shack-server-<target triple>`, copied in by the
workflow and ignored by Git) and giving the package its own name and identifier. The code that
starts and stops the server is `src-tauri/src/server.rs`; it does nothing when there is no
server beside the Logbook.

## Steps

1. **Set the version** in all five places, the same in each:
   `Cargo.toml` (workspace), `clients/logbook/src-tauri/Cargo.toml`,
   `clients/logbook/src-tauri/tauri.conf.json`, `clients/logbook/package.json` and
   `frontend/shack-ui/package.json`. Run `npm install` so `package-lock.json` follows,
   `cargo build` so the `Cargo.lock` files do, and `npm run gen:api` so the API description
   (`frontend/shack-ui/openapi.json`, which carries the version) does; CI fails if it is out of
   date. `node scripts/check-version.mjs v1.2.3` checks the five places.
2. **Write the release notes** in `release-notes/v1.2.3.md` (Markdown, shown on the release page).
   Without one, GitHub writes notes from the commits.
3. **Optionally, try the build first:** on GitHub, Actions, **Release**, **Run workflow**. It
   builds everything without publishing; the downloads are in the run's artifacts.
4. **Commit, push, then tag and push the tag:**

   ```sh
   git tag v1.2.3
   git push origin v1.2.3
   ```

   The workflow checks the tag matches the version, builds everything (about 20 to 30 minutes),
   and publishes a release named *Shack Suite 1.2.3* with every download and `SHA256SUMS.txt`.
   A `0.x` version is marked as a pre-release.

If a build fails, fix it, delete the tag (`git tag -d v1.2.3` and
`git push origin :refs/tags/v1.2.3`), and tag again. If the release was published, delete it on
GitHub first.

## Not done yet

- **Signing.** The Windows installers and the macOS app are unsigned, so Windows SmartScreen and
  macOS Gatekeeper warn on first run (the release notes say how to get past them). Signing needs a
  code-signing certificate (Windows) and an Apple Developer account (macOS), kept as Actions secrets.
- **Updates in the app.** Tauri's updater could check the releases for a new version; it needs a
  signing key for the update files.
- **Intel Macs.** Only Apple silicon is built; add `x86_64-apple-darwin` to the matrix if wanted.
- **Hamlib** is not bundled; radio control needs it installed.
