# Security policy

## Supported versions

Only the latest stable release, and the latest beta if one exists, receive security fixes. The app updates itself, so please stay on the current version.

## Reporting a vulnerability

Please **do not open a public issue**. Use GitHub's private reporting instead: **Security › Report a vulnerability** on this repository. We aim to reply within 7 days.

Please include the version, the operating system, the steps to reproduce, and the impact you expect.

## What is in scope

- **The update system** (`app/src-tauri/src/updates.rs`, the release workflows). Updates are accepted only if they carry a minisign signature from the project key built into the app, and the signature must name the version being installed. Feeds and packages come only from this repository's GitHub Releases over HTTPS. Bypasses of any of this are critical.
- **Device access.** Peripheral Studio may send only allow-listed commands, and only to devices the user has allowed. Anything that sends other commands, or writes to a device's persistent memory without consent, is in scope.
- **Extension loading.** Extension API 1 accepts declarative content only. Anything that makes the app execute extension-supplied code is in scope.
- Local privilege issues in the installer or packages, including the udev rules.

## Signing keys

The update signing key's private half is kept outside the repository, as GitHub Actions secrets and an offline backup held by the maintainer. If it is ever exposed, a new key will be issued in a release signed with the old key, and the exposure will be announced in the release notes.
