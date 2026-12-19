# Instructions for AI coding agents

This file is for any AI coding assistant (Codex, Copilot, Cursor, Gemini, Claude Code and others)
working in this repository. Claude Code reads `CLAUDE.md`, which holds the same rules in more detail;
**read `CLAUDE.md` too**, it applies to every agent.

## What this repository is

Peripheral Studio: a Rust (Tauri 2) and React desktop app that controls RGB keyboards, mice,
mousepads and laptop backlights. Licence Apache-2.0.

- `crates/`: Rust. `ps-core` (device traits), `ps-discovery`, `ps-devices` (device database),
  `ps-rgb` (lighting engine), `ps-fx` (the PSFX effect language), `ps-extensions` (community
  packages), `adapters/*` (one driver per device family).
- `app/`: the React interface (`app/src`) and the Tauri shell (`app/src-tauri`).
- `community-kit/`: everything for community packages: schemas, docs, AI prompts, validators,
  registry builder, example packages. Its own README explains it.
- `site/`: the website (downloads and community pages), deployed to the `gh-pages` branch.

## If you were asked to make a community package

You probably want the community repository, not this one:
<https://github.com/beeters2345-cloud/Peripheral-Studio-Community>. Follow the prompt you were
given and `community-kit/README.md`. Packages are data and sandboxed PSFX effects only.

## Rules that are not negotiable

1. **Hardware safety.** Never send a command to a device that is not documented or captured from
   the manufacturer's own software. Never write firmware, bootloaders or permanent device memory.
   Ask the person before any test that changes their device's lighting.
2. **Honesty.** Say exactly what was tested on physical hardware and what was only compiled or
   simulated. Never mark a device "verified" without a physical test.
3. **No copied GPL code.** OpenRGB, OpenRazer and similar projects may be read for facts only.
4. **Privacy.** No serial numbers, personal paths, e-mail addresses, tokens or keys in commits.
5. **Design.** Reuse the components in `app/src/components` and the tokens in
   `app/src/styles/tokens.css`. No new UI libraries, no fake numbers, no simulated progress.
6. **Ask before** installing software, forking, pushing, opening pull requests or publishing.

## Checks before you finish

```sh
cargo test --workspace
cd app && npx tsc --noEmit && pnpm test
node community-kit/tools/check-kit.mjs
node --test community-kit/tests/psfx.test.mjs community-kit/tests/prompts.test.mjs community-kit/tests/registry.test.mjs
```
