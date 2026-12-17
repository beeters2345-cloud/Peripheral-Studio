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
| `WINDOWS_CERTIFICATE`, `WINDOWS_CERTIFICATE_PASSWORD` | A code-signing certificate (base64 of the `.pfx`) and its password. Signs the program, its uninstaller and `PeripheralStudio-Setup.exe`, so SmartScreen stops warning. Free for open-source projects through the SignPath Foundation, otherwise a paid certificate. |
| `APPLE_CERTIFICATE`, `APPLE_CERTIFICATE_PASSWORD`, `APPLE_SIGNING_IDENTITY` | A Developer ID Application certificate (base64 `.p12`). Without it, macOS builds are signed ad hoc and users approve them once in System Settings. Needs a paid Apple Developer membership. |
| `APPLE_ID`, `APPLE_PASSWORD`, `APPLE_TEAM_ID` | Notarises and staples the DMG (with the certificate above). `APPLE_PASSWORD` is an app-specific password. |

Recommended: in **Settings › Rules**, protect `main` and tags matching `v*` so that only maintainers can push them.

## Publishing a version

1. Update the version in **one place**, `[workspace.package] version` in `Cargo.toml`. Then run `node tools/release/sync-version.mjs`, which copies it to `app/package.json`.
2. In `CHANGELOG.md`, move the **Unreleased** notes under `## [X.Y.Z] - YYYY-MM-DD`.
3. Commit and push to `main`. Then either push a tag (`git tag vX.Y.Z && git push origin vX.Y.Z`), or start the **Release** workflow from the Actions tab with **draft** ticked. A pre-release suffix (`v1.2.0-beta.1`) makes a **beta** release.
4. The **Release** workflow runs the tests on Windows and Linux. Then **Build installers** builds on Windows, Linux and macOS runners and installs, checks and removes each download before anything is uploaded:
   - `PeripheralStudio-Setup.exe`: fresh install, repair, the updater's silent hand-off, change options, uninstall, and an upgrade from the published 0.1.0 that must keep settings, profiles and shortcuts and restart the app.
   - `PeripheralStudio.deb`: installed and removed with APT.
   - `PeripheralStudio.dmg`: mounted, copied into Applications, version and architectures checked, removed.

   Each update package is signed with the update key and checked against the public key. The workflow uploads them, with their metadata `release-X.Y.Z.json`, to the `update-feed` release (not active yet: no feed points to them), and creates a **draft** release with only the three downloads, Windows first. Users see nothing yet.
5. Open the draft on GitHub, check it, then **Publish** it.
6. Publishing triggers **Publish update feed**. It verifies every signature against the public key, then points the feeds at the new packages: `stable-windows.json`, `stable-linux.json`, `stable-macos.json` (or `beta-*` for a pre-release), and `stable.json` / `beta.json`, which copies on 0.1.0 read. It then removes older packages no feed uses. Installed copies pick the update up at their next start or within six hours, or at once with **Check for Updates**.

A failed build never reaches users. Only a published release changes a feed, and the feed workflow refuses packages whose signatures do not verify. Windows is required for a release. If only the Linux or macOS beta build fails, the draft is created without that download; its users keep their working version, because each system has its own feed.

## Channels

| Tag | GitHub release | Feed | Who gets it |
|---|---|---|---|
| `v1.3.0` | Release | `stable-<os>.json` (and `beta-<os>.json` when newer) | Everyone |
| `v1.4.0-beta.1` | Pre-release | `beta-<os>.json` | Only users who chose the Beta channel |

Platform maturity is separate from the channel. Linux and macOS are labelled **Beta** in the installer and in the app until they are promoted on purpose (`beta_platform` in `app/src-tauri/src/main.rs`), whichever channel a user is on.

## What a release contains

The release people download from has exactly three files:

| File | For |
|---|---|
| `PeripheralStudio-Setup.exe` | Windows: Peripheral Studio's own installer (install, update, repair, change options, uninstall) |
| `PeripheralStudio.deb` | Linux (beta): Debian, Ubuntu, Linux Mint; 64-bit x86; includes the device-access rule |
| `PeripheralStudio.dmg` | macOS (beta): the universal app, to drag into Applications |

Automatic updates use the separate `update-feed` release, which people do not need to open:

| File | For |
|---|---|
| `stable-<os>.json`, `beta-<os>.json`, `stable.json`, `beta.json` | The feeds installed copies read |
| `release-X.Y.Z.json` | Metadata of one version, written with its draft |
| `update-X.Y.Z-windows-x64-setup.exe` (+ `.sig`) | Windows (the same file as `PeripheralStudio-Setup.exe`, started with `/UPDATE`) |
| `update-X.Y.Z-linux-amd64.deb`, `-linux-x64.AppImage`, `-linux-x86_64.rpm` (+ `.sig`) | Linux; the AppImage and RPM only for copies of 0.1.0 installed that way |
| `update-X.Y.Z-macos-universal.app.tar.gz` (+ `.sig`) | macOS |

Older releases keep their files: nothing is deleted from a version's release.

## Testing installers without releasing

Run **Installer end-to-end test** from the Actions tab (it also runs on pull requests that touch the installer). It builds the three downloads unsigned, runs the same install tests as a release, and measures a silent background start on Windows. **Update end-to-end test** installs a test 0.0.1, serves it a tampered and then a correctly signed 0.0.2 from a local feed, and checks the update, the restart and that settings are kept. The results are in the run summary.
