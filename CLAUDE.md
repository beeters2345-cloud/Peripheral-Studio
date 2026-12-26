# Working on Peripheral Studio

Instructions for Claude Code sessions in this repository. They apply to every session.

## Release channels

| Branch | Channel | Published as |
|---|---|---|
| `main` | Stable | `vX.Y.Z` releases, published deliberately (`release.yml`, then `publish-feed.yml`) |
| `beta` | Beta | `vX.Y.Z-beta.N` prereleases, published automatically on every push (`prerelease.yml`) |
| `alpha` | Alpha | `vX.Y.Z-alpha.N` prereleases, published automatically on every push (`prerelease.yml`) |

Alphas are always numbered above every published beta (while betas of 0.3.0 are out, alphas are
0.4.0-alpha.N). In the app, users choose between two options: **Stable** (reads only the stable
feed) and **Latest Release** (reads the alpha, beta and stable feeds and takes the newest by
semver). GitHub keeps all three lines, branches, workflows and download categories.

- **Never merge into `main`, never create a stable tag and never publish a stable release without
  the owner's explicit authorisation in chat.**
- Never mark an alpha or beta as the latest release (`prerelease.yml` uses `--prerelease --latest=false`).
- Never force-push or rewrite published history. Never delete releases (`prerelease.yml` removes
  only the tag of a run that failed before anything was published).

## Every completed change is published

**Permanent rule from the owner (2026-12-26).** Every completed update is committed, pushed, built
and published to GitHub without being asked again. Experimental updates are published as
prereleases (`alpha` or `beta`); Stable stays protected from experimental builds, as described above.
An update is **not complete** until its publication has been verified on GitHub (step 7), and
publication is never reported as successful without checking the remote repository. Preserve
existing functionality, design, styling and user settings. Work in the background and continue
without asking, unless authentication, an authorisation required in this file or a genuine blocker
needs the owner.

The owner has standing authorisation to push completed project changes and to publish alpha and
beta prereleases. New and experimental work (new drivers, unverified hardware support, engine
changes) goes to `alpha` first; work that has passed testing is promoted to `beta` by merging
`alpha` (or the tested commits) into `beta`. After each meaningful feature, fix, hardware
integration or optimisation:

1. **Test** what the change touches, at low priority (`CARGO_BUILD_JOBS=2 nice -n 19`): `cargo test
   -p <crate>` for touched crates, `cargo test --workspace` before pushing Rust changes; in `app/`,
   `npx tsc --noEmit` and `node --test tests/layout.test.mjs tests/buttons.test.mjs` for interface changes. Do not push
   failing tests.
2. **Check before every push** (`git diff origin/<branch>..HEAD`):
   no API keys, tokens, signing keys (`.key`, `.pfx`, minisign secrets), passwords; no personal
   paths (`C:\Users\<name>`), names or e-mail addresses; no personal configuration or settings
   files; no device serial numbers or USB instance ids from the owner's machines (model VID:PID
   are fine); no manufacturer software, extracted installers or research downloads; no build
   output (`target/`, `dist/`, `stage/`, `dist-installers/`, installers).
3. **Commit** with a descriptive message, using the public identity only:
   `git -c user.email=237361581+beeters2345-cloud@users.noreply.github.com -c user.name=beeters2345-cloud commit`.
   Record user-visible changes under `## [Unreleased]` in `CHANGELOG.md`, and hardware status in
   `docs/development-checklist.md` (both feed the beta release notes).
4. **Push** to `alpha` (or `beta` when promoting tested work; merge, never rebase published
   commits). Push every finished local commit: no completed work stays only on the laptop.
5. GitHub Actions does the heavy work: `prerelease.yml` numbers the version, tests, audits dependencies,
   builds and signs the Windows installer and update packages, writes the release notes, publishes
   the prerelease and updates that channel's feed. Do not build installers locally just to publish.
6. After pushing, check the run (`gh run list --workflow prerelease.yml`). If it fails, read the log, fix
   the cause, and push the fix; a failed run publishes nothing. Pushes that change only documents
   do not start it; use `gh workflow run prerelease.yml --ref alpha` when a build is still needed.
7. **Verify the publication**, from the public addresses and without signing in:
   - the remote branch holds the pushed commit, and the release page opens, is marked as a
     prerelease and has the installer attached; `v0.2.1` or the current stable is still "latest";
   - the installer downloads completely and matches `SHA256SUMS.txt`;
   - `alpha-windows.json` (or `beta-windows.json`) on the `update-feed` release names the new
     version, and its update package downloads; `stable-windows.json` is unchanged.
   Then tell the owner the version, the commit hash, the release URL and the download URL, and what
   has not been tested on a physical device.

Signing credentials live only in GitHub Actions secrets (`TAURI_SIGNING_PRIVATE_KEY`,
`TAURI_SIGNING_PRIVATE_KEY_PASSWORD`). The local backup of the update key is outside the
repository and is never copied into it.

## Community ecosystem

The community kit (`community-kit/`) is the single source for the package format: schemas, docs,
AI prompts, the prompt generator, the JavaScript PSFX engine and validator, the registry builder
and example packages. `community-kit/features.json` lists every category, permission, verification
level and prompt; the app (`app/src/community/`), the website (`site/community/`) and the
community repository all read it.

- After changing anything in `community-kit/`, the Rust package code (`crates/ps-extensions`,
  `crates/ps-fx`) or the Community section, run `node community-kit/tools/check-kit.mjs` and the kit
  tests (`node --test community-kit/tests/psfx.test.mjs community-kit/tests/prompts.test.mjs
  community-kit/tests/registry.test.mjs`) as well as `cargo test -p ps-extensions -p ps-fx`.
- Keep Rust and JavaScript in step: the PSFX functions (`crates/ps-fx` ↔ `community-kit/psfx.mjs`)
  and the validation rules (`crates/ps-extensions` ↔ `community-kit/tools/validate.mjs`).
- Then copy the kit out: `node community-kit/tools/sync.mjs --community <checkout of
  Peripheral-Studio-Community>` (push there; its `publish.yml` rebuilds the registry) and
  `node community-kit/tools/sync.mjs --site site` (the website, deployed to the `gh-pages` branch).
- Community packages are data and sandboxed PSFX only. Never add a way for a package to run native
  code, start programs, read files, use the network or write to devices. New powers need a new
  permission, the owner's agreement and an entry in `community-kit/docs/security.md`.
- Never show invented numbers (downloads, ratings, users). Show empty states instead.
- Verification levels come only from `registry/status.json` in the community repository, never
  from a package. Promoting a package to Community Verified or Official is the owner's decision.
- The owner's connected devices and the Community section's "Create support for this device"
  prompt must never include serial numbers or personal paths (`prompt-generator.mjs` scrubs them).

## Working alongside the owner

The owner often uses the laptop (games, studying) while Claude works:

- Work in the background: no focus stealing, visible windows, mouse or keyboard input.
- Builds at low priority with two jobs; prefer CI for full builds.
- Never change the owner's lighting, restart device drivers, disconnect devices or stop vendor
  services while they are using the laptop. Hardware tests wait until the owner says they are free.
- Never install over, close or restart the owner's running Peripheral Studio, and never change
  start-up entries or shortcuts, without the owner's permission in chat.

## Hardware safety

- Send only documented, verified commands. Every driver uses an allow-list of exact command
  templates. Never send speculative packets, and never write firmware, bootloaders or permanent
  device memory.
- Discovery never depends on lighting support: a peripheral without a driver is still shown
  (`ps-discovery/src/generic.rs`), read-only, with its reason in Settings › Diagnostics.
- Facts from GPL or non-commercial sources may be used as facts only, never as copied code. MIT
  data is used with its notice in `THIRD_PARTY_NOTICES.md`.
- Mark support honestly: "verified" only after a test on the physical device.
