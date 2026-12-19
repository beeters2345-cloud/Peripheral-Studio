# Community ecosystem: progress and status

The checklist for the community ecosystem (Community tab, community packages, PSFX effects, the
community repository and registry, the AI prompt library). Keep it current: future sessions
continue from here.

Legend: **Done** = implemented and tested as described; **Awaiting hardware** = implemented, not
yet run on physical devices; **Partial**; **Planned** = designed, not implemented.

## Package format and security

| Item | Status | Evidence |
|---|---|---|
| Manifest (`extension.json`, apiVersion 1), schemas for manifest, effect, layout, profile, desk, device | Done | `community-kit/schemas/`, checked by `check-kit.mjs` |
| Content kinds: device definition, device layout, lighting effect (PSFX), lighting profile, desk profile | Done | Rust `crates/ps-extensions/src/content.rs`; JS `community-kit/tools/validate.mjs` |
| Validation in Rust (install time) and JavaScript (community repo CI), same rules | Done | `cargo test -p ps-extensions` (13 tests), kit tests (8), both validate the 6 examples |
| Dependencies with semver ranges, resolved at install; refusal when missing | Done | `store_tests.rs`, layout example depends on the 60HE device package |
| Size limits (files, package, source), path checks, no executables or unknown files | Done | `validate.mjs` LIMITS, Rust validator, registry tests |
| SHA-256 and size checked for every downloaded file before install | Done | `community_install` with `expected`; `store_tests.rs` |
| Permissions (`key-presses`, `audio-level`), asked before install, never auto-approved on update | Done | `state.tsx` permission dialog, auto-update skips new permissions |
| Revocation from the registry; revoked packages stop loading | Done | `community_set_revoked`, registry `status.json` |
| Version history kept, rollback to any installed version, enable/disable, uninstall without touching user profiles | Done | store tests; tried in the `?demo` UI |
| Packages cannot run native code, start programs, read files, use the network or write to devices | Done (by design) | Packages are data plus PSFX; PSFX has no I/O (`community-kit/docs/security.md`) |

## PSFX effects

| Item | Status | Evidence |
|---|---|---|
| Language, 37 functions, 15 inputs, limits; Rust engine and JS twin | Done | `crates/ps-fx`, `community-kit/psfx.mjs`, parity checked by `check-kit.mjs` |
| `Effect::Script` in the lighting engine, per key, zone and desk | Done | ps-rgb tests |
| Settings UI generated from the effect's parameters (number, colour, palette, choice, toggle) | Done | `ScriptSettings`; tried with Aurora Drift in Chroma Studio (`?demo`) |
| Live preview before install (keyboard, mouse, mousepad, whole desk) | Done | `community/Preview.tsx`; website previews |
| Key-press and audio-reactive effects | Done (engine), awaiting hardware | Ripple Rain, Night Focus; not yet run on the physical F75 / Naga Pro |
| Community effects on physical devices | Awaiting hardware | Engine path is the same as built-in effects; no physical run yet |

## In-app Community section

| Page | Status |
|---|---|
| Discover (search, recently updated, categories, connected-device matches) | Done |
| Devices, RGB Effects, Layouts, Profiles (search, verification, installed, sort filters) | Done |
| Package page (install, update, enable, uninstall, versions and rollback, permissions, preview with editable settings, profile apply, desk create) | Done; apply/create tried only in `?demo` |
| Integrations (planned extension points only, no fake controls) | Done (planned state) |
| Installed, Updates (update all, automatic updates, check now) | Done |
| Create (AI prompt generator, fill from connected device, copy, export, regenerate, documentation, example, contribution guide) | Done |
| My Contributions (development packages, Submit via export plus GitHub upload page) | Done; the GitHub upload step not exercised end to end |
| Developer (developer mode, validate folder, import local package, effect playground, resources) | Done |
| Offline: last registry copy kept, refresh every 6 h only while open, no polling | Done |

## Community repository and registry

| Item | Status |
|---|---|
| <https://github.com/beeters2345-cloud/Peripheral-Studio-Community> with README, CONTRIBUTING, SECURITY, templates, CODEOWNERS | Done |
| `validate.yml`: JS rules plus the app's Rust validator, no secrets, read-only token | Done; the Rust job needs the main repo's `alpha` with `validate --with` |
| `publish.yml`: registry rebuilt after every merge to `main`, deployed to Pages | Done; first run succeeded, index serves 6 packages |
| Verification levels from `registry/status.json` only | Done |

## AI prompt library

| Item | Status |
|---|---|
| Seven prompts plus shared rules and submission steps | Done (`community-kit/prompts/`) |
| Generator shared by the app and the website, scrubs personal data, works offline | Done |
| README section "Make your device work with Peripheral Studio" | Done |
| Website Community page with registry browsing, previews and the generator | Done (`site/community/`) |

## Maintenance

| Item | Status |
|---|---|
| `features.json` as the single list of categories, permissions, levels and prompts | Done |
| `check-kit.mjs` consistency check (paths, schemas, prompt fields, PSFX parity, examples) in CI | Done |
| `CLAUDE.md`, `AGENTS.md`, `CONTRIBUTING.md`, PR template updated | Done |

## Not implemented

- Integrations (game events, system state, media): need a sandbox for code. Listed as planned.
- Native or scripted drivers from packages: deliberately not allowed. Community device packages
  add recognition and drawings for devices; lighting control still needs a driver in this repository.
- Ratings, download counts, comments: no trustworthy source, so none are shown.
- Signed packages (per-author keys): integrity comes from registry checksums pinned to commits.
