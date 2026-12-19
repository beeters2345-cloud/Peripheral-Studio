<!-- fields
FEATURE_NAME | Feature name | e.g. Macro recorder
FEATURE_DESCRIPTION | What it does |
USERS | Who it is for |
AFFECTED_AREAS | Areas it touches | lighting, devices, interface, updates, …
DEVICES | Devices to test with |
-->
# Contribute a feature to Peripheral Studio

You are improving Peripheral Studio itself: a free, open-source (Apache-2.0) desktop app in Rust (Tauri 2) and React that controls RGB peripherals without manufacturer software.

## The feature

- **Feature:** {{FEATURE_NAME}}
- **What it does:** {{FEATURE_DESCRIPTION}}
- **For whom:** {{USERS}}
- **Areas it touches:** {{AFFECTED_AREAS}}
- **Devices to test with:** {{DEVICES}}

{{include:_rules.md}}

## 1. Set up

1. `git clone https://github.com/beeters2345-cloud/Peripheral-Studio`, `git switch alpha` (new work lands on `alpha`, tested work moves to `beta`, stable releases come from `main`).
2. Install Rust (stable), Node 20+ and pnpm (`corepack enable`). Windows needs WebView2 (built in); Linux needs the packages in `docs/linux.md`. Read `docs/building.md` and `docs/dev-environment.md`.
3. Baseline: `cargo test --workspace`; in `app/`: `pnpm install`, `npx tsc --noEmit`, `node --test tests/layout.test.mjs`; run the app with `pnpm tauri dev` (or open `app/` with `pnpm dev` for the interface alone in demo mode).

## 2. Learn the architecture

Read `CLAUDE.md`, `docs/architecture.md`, `CONTRIBUTING.md` and `community-kit/README.md`. In short:

- `crates/ps-core` (shared types, the `Adapter` trait), `crates/ps-hid` (HID access), `crates/ps-discovery` (finding devices), `crates/ps-devices` (the device database), `crates/adapters/*` (one crate per protocol), `crates/ps-rgb` (layer engine, effects, Ambient Awareness, calibration), `crates/ps-fx` (community effect language), `crates/ps-capture` (screen and audio), `crates/ps-profiles` (saved settings), `crates/ps-extensions` (community packages).
- `app/src-tauri/src/` — the desktop shell: `main.rs` (commands), `lighting.rs` (controller and output threads per device), `community.rs` (packages), `updates.rs` (Stable/Beta/Alpha updates), `shell.rs` (tray, start-up).
- `app/src/` — the interface: `App.tsx` (navigation), `pages/`, `components/` (shared controls: reuse them), `lighting/`, `community/`, `styles/app.css` (design tokens).

## 3. Core or community package?

Put it in a **community package** if it can be data or a PSFX effect: a device that fits an existing protocol family, a layout, an effect, a profile. Put it in the **core** if it needs new code: a protocol, a driver, an engine capability, a new input, a new interface area, platform integration. If a core feature creates something users could share (keybinds, macros, DPI profiles …), also make it community-extensible:

1. add a category or content kind to `community-kit/features.json` (and `ContentKind` in `crates/ps-extensions/src/lib.rs`);
2. add its schema in `community-kit/schemas/`, validation in `crates/ps-extensions/src/content.rs` with tests, and the install path in `crates/ps-extensions/src/store.rs`;
3. add documentation in `community-kit/docs/`, an AI prompt in `community-kit/prompts/`, and an example package in the community repository;
4. run `node community-kit/tools/check-kit.mjs` — it fails until all of these exist and agree.

## 4. Build it well

- Design: reuse `app/src/components/` and the tokens in `app/src/styles/app.css`; match spacing, typography and motion; no new colours, gradients or component libraries.
- Performance: nothing may slow the lighting threads; no polling where an event exists; measure CPU and memory before and after (see `docs/performance.md`).
- Security: no new network hosts without need (the web view's CSP in `app/src-tauri/tauri.conf.json` lists them), no execution of downloaded content, permissions for any new input.
- Tests for every new rule; no regressions for existing devices.

## 5. Submit

Record user-visible changes in `CHANGELOG.md` under `## [Unreleased]`. Ask before pushing, then open a pull request against `alpha` with what changed, why, the tests run, measurements and what was not tested.
