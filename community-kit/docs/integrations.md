# Integrations (planned)

Integrations would let lighting react to games, music players and other software. They need to run code, and Peripheral Studio only installs data and sandboxed effects, so the `integration` content kind is reserved and refused (`ContentKind::executes_code` in `crates/ps-extensions/src/lib.rs`).

What is possible today:

- Effects can react to the audio level, key-press timing, time and position (PSFX inputs), and profiles can include Ambient Awareness (screen colours).
- A new data source becomes a **core feature**: a reviewed module in the app that exposes one new, permission-checked PSFX input. The *Create an integration* AI prompt describes the steps.

A sandbox for community integrations (WebAssembly with no ambient authority, reaching only declared inputs) is planned. Until it exists, there are no fake integration controls in the app.
