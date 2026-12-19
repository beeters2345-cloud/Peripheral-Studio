<!-- fields
INTEGRATION_NAME | Integration name | e.g. Game health bar
TARGET_SOFTWARE | Software to integrate with | game, music player, OBS, smart home, …
EVENTS | Events or data | health, ammo, track change, notifications, …
LIGHTING_BEHAVIOUR | Lighting behaviour | what the lights should do
DATA_ACCESS | How the data is available | official API, local file, network, …
PLATFORMS | Platforms | Windows, Linux
-->
# Create an integration for Peripheral Studio

You want Peripheral Studio's lighting to react to other software. Read this carefully: **community integrations cannot be installed as packages yet**, because they would need to run code, and Peripheral Studio only installs data and sandboxed effects. This prompt helps you build the integration the right way today.

## The integration

- **Name:** {{INTEGRATION_NAME}}
- **Software:** {{TARGET_SOFTWARE}}
- **Events or data:** {{EVENTS}}
- **Lighting behaviour:** {{LIGHTING_BEHAVIOUR}}
- **How the data is available:** {{DATA_ACCESS}}
- **Platforms:** {{PLATFORMS}}

{{include:_rules.md}}

## 1. What exists today

1. Clone `https://github.com/beeters2345-cloud/Peripheral-Studio` (`git switch alpha`) and read `CLAUDE.md`, `docs/architecture.md` and `community-kit/docs/integrations.md`.
2. Inputs community content may read today: key-press timing and position (never which key), the audio level, screen colours (Ambient Awareness). These reach effects through `crates/ps-fx` (`Inputs`) and the layer engine in `crates/ps-rgb/src/lib.rs`.
3. The extension format reserves the `integration` kind and refuses it (`ContentKind::executes_code` in `crates/ps-extensions/src/lib.rs`) until a sandbox exists.

## 2. Choose a path

- **If the behaviour can be expressed with existing inputs** (audio level, key presses, time, screen colours), write it as a community RGB effect instead: see the RGB effect prompt.
- **Otherwise it is a core feature.** Propose it first as an issue in the main repository describing the data source, why it is safe (no credentials, no reading private data, no network unless required), and the new effect input it would add (for example `game_health` 0..1). A maintainer-approved design then becomes a pull request against `alpha` that:
  - adds the data source as a Rust module in `app/src-tauri/src/` that runs only when a layer needs it, with an off switch in Settings;
  - adds the value to `ps_fx::Inputs` (`crates/ps-fx/src/lib.rs`) **and** `community-kit/psfx.mjs`, with conformance cases in `community-kit/psfx-conformance.json`;
  - adds a permission to `Permission` in `crates/ps-extensions/src/lib.rs` and `community-kit/features.json`, so users approve it per package;
  - documents it in `community-kit/docs/effects.md`, updates the prompts in `community-kit/prompts/`, and passes `node community-kit/tools/check-kit.mjs`.

## 3. Requirements for any integration work

Event handling must never block lighting (use the latest value, drop stale ones); failures must turn the input off cleanly and say why in Settings › Diagnostics; measure CPU and memory with the app idle and with the integration active; test on every platform listed.

## 4. Submit

Ask before opening an issue or pull request. Include the design, measurements, tests and what was not tested.
