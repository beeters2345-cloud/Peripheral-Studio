# Releasing

Releases are built, signed and uploaded by GitHub Actions. Nothing is compiled by hand.

## One-time setup (done once per repository)

Repository **Settings › Secrets and variables › Actions** needs two secrets:

| Secret | Value |
|---|---|
| `TAURI_SIGNING_PRIVATE_KEY` | Contents of the update signing key file (`updater.key`) |
| `TAURI_SIGNING_PRIVATE_KEY_PASSWORD` | Its password |

The matching public key is in `app/src-tauri/tauri.conf.json` (`plugins.updater.pubkey`), so every installed copy trusts only packages signed with this key. **Keep an offline backup of the private key.** Without it, installed copies cannot be updated automatically and users would have to reinstall by hand.

Optional secrets (each step is skipped when its secret is missing; nothing else changes):

| Secret | What it does |
|---|---|
| `WINDOWS_CERTIFICATE`, `WINDOWS_CERTIFICATE_PASSWORD` | A code-signing certificate (base64 of the `.pfx`) and its password. Signs the program, its package and `PeripheralStudio.exe`, so SmartScreen stops warning. Free for open-source projects through the SignPath Foundation, otherwise a paid certificate. |
| `APPLE_CERTIFICATE`, `APPLE_CERTIFICATE_PASSWORD`, `APPLE_SIGNING_IDENTITY` | A Developer ID Application certificate (base64 `.p12`). Without it, macOS builds are signed ad hoc and users approve them once in System Settings. Needs a paid Apple Developer membership. |
| `APPLE_ID`, `APPLE_PASSWORD`, `APPLE_TEAM_ID` | Notarises and staples the DMG (with the certificate above). `APPLE_PASSWORD` is an app-specific password. |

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
4. The **Release** workflow runs the tests on Windows and Linux. Then **Build installers** builds, on Windows, Linux and macOS runners:
   - `PeripheralStudio.exe`, `PeripheralStudio.run` and `PeripheralStudio.dmg`. Each runner first installs and uninstalls its own installer silently, so a broken installer never reaches the release.
   - the `update-*` packages that installed copies download, each signed with the update key and checked against the public key.

   The workflow writes `latest.json` and `SHA256SUMS.txt`, and creates a **draft** release with the notes from `CHANGELOG.md` and a download table. Users see nothing yet.
5. Open the draft on GitHub and check the assets. Then **Publish** it.
6. Publishing triggers **Publish update feed**. It verifies every signature against the public key, then writes one feed per operating system to the `update-feed` release: `stable-windows.json`, `stable-linux.json` and `stable-macos.json` (or the `beta-*` files for a pre-release). It also writes `stable.json` / `beta.json`, which copies on 0.1.0 still read. Installed copies pick the update up at their next start or within six hours, or at once when a user chooses **Check for Updates**.

A failed build never reaches users. Only a published release updates the feed, and the feed workflow refuses to publish packages whose signatures do not verify. Windows is required for a release. If only the Linux or macOS beta build fails, the draft is created without that platform. Its users keep their working version, because each system has its own feed and a feed is only written for systems the release contains.

## Channels

| Tag | GitHub release | Feed | Who gets it |
|---|---|---|---|
| `v1.3.0` | Release | `stable-<os>.json` (and `beta-<os>.json` when newer) | Everyone |
| `v1.4.0-beta.1` | Pre-release | `beta-<os>.json` | Only users who chose the Beta channel |

Platform maturity is separate from the channel. Linux and macOS are labelled **Beta** in the installer and in the app until they are promoted on purpose (`beta_platform` in `app/src-tauri/src/main.rs` and `beta` in `app/installer/src/{linux,mac}.rs`), whichever channel a user is on.

## Assets of a release

| File | For |
|---|---|
| `PeripheralStudio.exe` | People on Windows: the installer, with the Windows package and portable files inside |
| `PeripheralStudio.run` | People on Linux: the installer, with the AppImage, DEB, RPM and device-access rule inside |
| `PeripheralStudio.dmg` | People on macOS: the installer app, with the universal app inside |
| `update-windows-x64-setup.exe` (+ `.sig`) | Automatic updates on Windows (the NSIS package; also used inside `PeripheralStudio.exe`) |
| `update-linux-x64.AppImage`, `update-linux-amd64.deb`, `update-linux-x86_64.rpm` (+ `.sig`) | Automatic updates on Linux |
| `update-macos-universal.app.tar.gz` (+ `.sig`) | Automatic updates on macOS |
| `latest.json` | Update metadata for this version (split per system into the feed on publishing) |
| `SHA256SUMS.txt` | Checksums of everything above |

## Testing installers without releasing

Run **Installer end-to-end test** from the Actions tab (it also runs on pull requests that touch the installer). It builds all three installers unsigned, installs and uninstalls each one silently, and measures a silent background start on Windows. The results are in the run summary.
