# Verification levels

The registry, not the package, decides a package's level (`registry/status.json`, changed only by maintainers through reviewed pull requests). A manifest cannot declare its own level.

| Level | Meaning | How a package gets it |
|---|---|---|
| Official | Maintained by Peripheral Studio. | Packages under `io.github.peripheral-studio.*`. |
| Community verified | Reviewed and tested on real hardware. | A maintainer, or a trusted tester with the device, follows the checklist below and records the result in the pull request. |
| Community | Accepted, with documented testing. | Default after review when the README documents how it was tested. |
| Experimental | Early or incomplete; needs testing. | Default for device packages without a physical test, and for anything marked experimental by its author. |
| Unverified | Local development package or pending submission. | Shown in the app for packages imported from a folder. |
| Revoked | Removed for a security, compatibility or reliability problem. | Set by maintainers; installed copies stop loading. |

## Checklist for community verified

- Device packages: every listed USB id seen on the device; drawing compared with the device; every zone lit individually (if driven); unplug and replug; no effect on other devices.
- Layouts: compared with the physical device or an official drawing; LED slots checked by lighting single keys.
- Effects and profiles: run on at least one keyboard and one mouse or mousepad, on the desk, and on a white-only keyboard if available; CPU checked in Settings › Diagnostics.
