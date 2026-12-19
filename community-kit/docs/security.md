# Security of community packages

Community content is untrusted until checked. Peripheral Studio's rules:

1. **Data, not programs.** Installable kinds are JSON data and PSFX scripts. PSFX can only compute a colour from numbers: no loops, files, network, processes, input devices or hardware. Executable kinds (`device-driver`, `integration`) are refused.
2. **The app talks to hardware.** Packages never send anything to a device. Device definitions can only name protocols the app already implements, cannot claim verification, and their devices stay read-only until the owner allows the model in Settings.
3. **Integrity.** The registry lists every file's SHA-256 and size, pinned to the exact commit that was reviewed. The app verifies each download before installing; a corrupted or altered file is refused and the previous version stays active.
4. **Limits.** At most 64 files, 512 KB per file, 4 MB per package; only `.json`, `.psfx`, `.md`, `.txt`, `.png`, `.jpg`, `.jpeg`, `.webp`; files that look like executables are refused; paths stay inside the package. PSFX programs are limited in length, operations and nesting.
5. **Permissions.** Packages declare what they read (key-press timing, audio level, screen colours). The validator refuses content that reads more than it declares, the install dialog shows the permissions, and an update that adds one asks again.
6. **Atomic installs and rollback.** Files are staged and renamed into place only after every check passes. Earlier versions are kept for rollback.
7. **Revocation.** Maintainers can mark a package `revoked` in the registry's `registry/status.json`. Installed copies stop loading at the next registry refresh and say why.
8. **Review.** Pull requests are checked automatically (`validate.yml`, read-only, no secrets) and reviewed by maintainers before merging. Automated validation is not a guarantee of safety: report anything suspicious with the *Report a package* issue form.

Report a vulnerability in Peripheral Studio itself privately through GitHub's security advisories on the main repository.
