# Releasing

Releases are built, signed and uploaded by GitHub Actions. Nothing is compiled by hand.

## One-time setup (done once per repository)

Repository **Settings › Secrets and variables › Actions** needs two secrets:

| Secret | Value |
|---|---|
| `TAURI_SIGNING_PRIVATE_KEY` | Contents of the update signing key file (`updater.key`) |
| `TAURI_SIGNING_PRIVATE_KEY_PASSWORD` | Its password |

The matching public key is in `app/src-tauri/tauri.conf.json` (`plugins.updater.pubkey`), so every installed copy trusts only packages signed with this key. **Keep an offline backup of the private key.** Without it, installed copies cannot be updated automatically and users would have to reinstall by hand.

Recommended: in **Settings › Rules**, protect `main` and tags matching `v*` so that only maintainers can push them.

## Publishing a version

1. Update the version in **one place**, `[workspace.package] version` in `Cargo.toml`. Then run `node tools/release/sync-version.mjs`, which copies it to `app/package.json`.
2. In `CHANGELOG.md`, move the **Unreleased** notes under `## [X.Y.Z] - YYYY-MM-DD`.
3. Commit, then tag and push:
   ```sh
   git commit -am "Release vX.Y.Z"
   git tag vX.Y.Z
   git push origin main vX.Y.Z
   ```
   A tag with a pre-release suffix (`v1.2.0-beta.1`) makes a **beta** release.
4. The **Release** workflow builds on Windows and Linux runners, runs the tests, signs the packages and writes SHA-256 checksums. It creates a **draft** release with the notes from `CHANGELOG.md`. Users see nothing yet.
5. Open the draft on GitHub and check the assets. Then **Publish** it.
6. Publishing triggers **Publish update feed**. It verifies every signature against the public key, then writes `stable.json` (for a release) or `beta.json` (for a pre-release) to the `update-feed` release. Installed copies pick the update up within six hours, or at once when a user chooses **Check for Updates**.

A failed build never reaches users. Only a published release updates the feed, and the feed workflow refuses to publish packages whose signatures do not verify.

## Channels

| Tag | GitHub release | Feed | Who gets it |
|---|---|---|---|
| `v1.3.0` | Release | `stable.json` (and `beta.json` when newer) | Everyone |
| `v1.4.0-beta.1` | Pre-release | `beta.json` | Only users who chose the Beta channel |

Linux packages are labelled **Linux-Beta** in their file names until Linux is promoted on purpose.

## Assets of a release

`PeripheralStudio-Setup-x64.exe` (+ `.sig`), `PeripheralStudio-Portable-x64.zip`, `PeripheralStudio-Linux-Beta-x64.AppImage` (+ `.sig`), `PeripheralStudio-Linux-Beta-amd64.deb` (+ `.sig`), `PeripheralStudio-Linux-Beta-x86_64.rpm` (+ `.sig`), `SHA256SUMS.txt`, `latest.json`.
