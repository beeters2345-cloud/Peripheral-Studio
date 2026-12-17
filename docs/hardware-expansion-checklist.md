# Hardware expansion: implementation checklist

Branch `feature/hardware-expansion`.
Update this file as items finish, so work survives context compaction.

Hard rules: no undocumented commands, no firmware or persistent writes for animation, no device
writes during development (the owner's F75, Naga Pro and ASUS keyboard are in daily use), keep the
verified F75 / Naga Pro / ASUS paths unchanged, GPL projects are fact references only.

## Research (research/devices/)
- [x] Razer protocol and device table (razer-openrazer-facts.json, razer-protocol.md)
- [x] Razer geometry and lighting topology (razer-geometry.json)
- [x] AULA models, IDs, protocol and F75 / F75 Max layouts (aula-keyboards.json, aula-layouts.md)

## Architecture
- [x] Device database crate `ps-devices` (declarative definitions, schema, validation, lazy parse)
- [x] DeviceKind::Mousepad, definition-driven layouts (mm coordinates), verification status per feature
- [x] Generic Razer protocol adapter (extended + standard matrix, volatile only) for non-Naga-Pro devices
- [x] Discovery: multiple interfaces grouped, receivers, duplicate prevention, ambiguity handling
- [x] Lighting service: drive the generic Razer adapter (frames, rate limits, dedup)
- [x] DPI / polling / battery for the Razer family (documented commands only, permission-gated)

## Drawings
- [x] Keyboard: F75 (existing) checked against reference; F75 Max own layout
- [x] Mouse outlines per model (priority: Naga Pro plates, Cobra Pro)
- [x] Mousepad drawings (Firefly V2 perimeter LEDs in hardware order)

## Quality
- [x] Dev-only simulation for every definition (?demo)
- [x] Tests: identification, duplicates, LED mapping, layouts, calibration isolation, encoders
- [x] Performance: database load and layout time measured; app startup, memory and CPU not measured (the running app was not restarted)
- [x] docs/hardware-compatibility.md generated from the database
- [x] Report

## Still open
- [ ] Physical tests of every new model (none done: no new hardware connected)
- [ ] LED order of generated Razer and Firefly drawings (estimated, checked only by simulation)
- [ ] F75 Max control (SONiX protocol not documented well enough: detection only)
- [ ] Key remapping and macros for the new families
- [ ] Linux: the new devices need the udev rule extended once each is verified
