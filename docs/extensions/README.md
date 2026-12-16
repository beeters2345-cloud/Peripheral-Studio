# Extensions (foundation, API version 1)

The long-term plan is a **free, community-run marketplace**. People will be able to add device definitions, layouts, effects and presets without changing the core app, and without paid hosting. This version defines the formats and the storage. Extensions cannot be installed from the app yet, and **extensions never run code** in API version 1.

## Manifest

Every extension is a folder with an `extension.json` file. See the [JSON Schema](manifest.schema.json) and the [example](example/extension.json).

| Field | Meaning |
|---|---|
| `apiVersion` | Extension API version (1) |
| `id` | Reverse-domain id, e.g. `io.github.you.naga-presets` |
| `name`, `description`, `author`, `license` (SPDX) | Shown to users before installing |
| `version` | Semver of the extension |
| `minAppVersion` | Oldest Peripheral Studio it works with |
| `platforms` | `windows`, `linux` (empty = both) |
| `devices` | USB `vid`/`pid` pairs it applies to (four hex digits each) |
| `permissions` | Reserved for the sandbox: `hid-devices`, `screen-capture`, `audio-capture`, `network` |
| `dependencies` | Other extension ids, each with a semver requirement |
| `contents` | Files and their kind: `device-definition`, `device-layout`, `lighting-effect`, `ambient-preset`, `audio-preset`, `calibration-profile`, `theme`, `preset` |
| `repository` | `owner/name` on GitHub, where updates are released |

`device-driver` and `integration` contents are reserved. API version 1 refuses them because they would execute code.

## Registry

A registry is a GitHub repository with an `index.json`, for example:

```json
{ "registryVersion": 1, "extensions": [ { "manifest": { … }, "download": "https://github.com/…/releases/download/v1.0.0/ext.zip", "sha256": "…" } ] }
```

The app matches connected devices (VID/PID) against registry entries, filters them by platform and app version, and shows the newest compatible version. Downloads come over HTTPS and must match the SHA-256 in the index. Additions to the community registry are reviewed through pull requests on GitHub, so no server is needed.

## Storage

Installed extensions live in `<data>/extensions/<id>/<version>/`, outside the program folder. Updates, reinstalls and the portable copy leave them alone. Uninstalling removes them only if you tick "Delete the application data".

## Isolation (planned)

Executable extensions (community drivers) will run as WebAssembly with no direct system access. Hardware will be reachable only through the core's permission-checked HID calls, limited to the VID/PID pairs in the manifest, after the user approves the listed permissions. Until that exists, the core interprets declarative content only.

The code is in `crates/ps-extensions`: manifest validation, registry matching, integrity checks and the local store, with tests.
