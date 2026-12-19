# Automatic updates

Built on [tauri-plugin-updater](https://v2.tauri.app/plugin/updater/) (MIT/Apache-2.0). The code is in `app/src-tauri/src/updates.rs`.

## How it works

1. **Check.** The first check runs 45 s after start-up, then every 6 h, and whenever the user asks. Failures retry after 1, 2, 4 … minutes (at most every hour), which also covers a connection coming back. A check is one HTTPS request for a small static JSON file on GitHub (`releases/download/update-feed/stable-<os>.json` or `beta-<os>.json`, where `<os>` is `windows`, `linux` or `macos`; 0.1.0 reads `stable.json` / `beta.json`, which are still written). It is not an API call, so there are no rate limits.
2. **Select.** The updater picks the entry for the operating system, CPU architecture and installation type (`windows-x86_64-nsis`, `linux-x86_64-appimage`, `-deb`, `-rpm`, `darwin-aarch64-app`, `darwin-x86_64-app`). An update is offered only if its version is strictly newer by semver, so there are no automatic downgrades. Users choose between two options in **Settings › Updates › Release channel**:

   - **Stable** reads only the stable feed and never sees a pre-release.
   - **Latest Release** reads the alpha, beta and stable feeds and takes the newest version of all three by semantic version (`newest()` in `updates.rs`). A newly promoted stable release (for example 0.4.0 after 0.4.0-alpha.5) or a new alpha line (0.5.0-alpha.1) is offered as soon as it is the newest.

   Each feed always names the newest release of its line, so the app never pages through GitHub's release list. GitHub still publishes three lines (stable, beta and alpha releases, from the `main`, `beta` and `alpha` branches); only the choice in the app is simplified. The installed version shows an **Alpha** or **Beta** badge when it is one.

   **Migration from the three-channel versions:** a stored `"stable"` stays Stable; `"alpha"` becomes Latest Release; `"beta"` becomes Latest Release with `beta_notice` set: the user is told once that alphas are now included and can choose Stable, and until they answer they keep receiving only beta and stable releases. Nothing else in `updates.json`, and no setting, profile or calibration, changes.

   **Switching:** choosing Latest Release asks for confirmation first. Choosing Stable on a beta or alpha build offers the latest Stable version when it is older; it is installed only if the user confirms, with the same signature and signed-version checks and the settings backup as any update (`install_stable`). Nothing is ever downgraded silently.
3. **Download and verify.** The package is downloaded in the background, with progress figures from real byte counts. It is then checked against the minisign public key built into the app, and the signature must name the announced version (`requireSignedVersion`). A package that fails is discarded and never installed.
4. **Stage.** The verified package is written atomically to the cache folder. After a restart it is verified again before use. Packages that are installed or no longer wanted are deleted.
5. **Ready.** "Update ready" appears inside the window. The app never takes focus or comes to the front.
6. **Install.** On **Restart Now**, settings are backed up to `backups/pre-update-<version>-<time>` and live output stops, so the devices return to their own lighting. Then:
   - **Windows:** the NSIS installer runs in passive mode (a small progress window, no questions), and the app restarts.
   - **AppImage:** the file is replaced in place, and the app restarts.
   - **DEB/RPM:** installed through `pkexec`, so your system asks for your password. The app never installs these silently.
   After **Later**, the update installs when you next quit from the tray menu, if "Finish updating when I quit" is on.
7. **Confirm.** The new version records success only after its start-up has finished (the UI loaded, devices listed, settings read). It then shows "Peripheral Studio has been updated" once, with the release notes. If a new version fails to finish starting three times, the update is recorded as failed and automatic installs of that version pause.

## Not updated automatically

| Installation | Behaviour |
|---|---|
| Portable ZIP | Shows the new version and a link to the Releases page. It never changes itself. |
| Development builds | No checks. |

## Recovery

- A failed download or verification leaves the current version untouched. The error and a Retry button appear in Settings › Updates.
- A failed install (for example, when the installer is cancelled) is detected at the next start and recorded in the update history. The update is offered again.
- Settings are backed up before every update. The last 3 backups are kept in the data folder's `backups/`.
- Restoring an earlier version is manual: install it from the Releases page. Newer settings are never rewritten in an older format.

## Testing

`cargo test -p peripheral-studio updates` covers version ordering, the newest-of-all choice for Latest Release (including promotions to stable and new alpha lines), the migration of three-channel preferences, downgrade staging, start-up verdicts, crash-loop detection, backoff and state compatibility. The end-to-end test in `.github/workflows/update-e2e.yml` builds two versions signed with a throwaway key, serves them from a local feed and updates the old one to the new one on a Windows runner.
