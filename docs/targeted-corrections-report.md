# Targeted feature corrections: development report

Date: 2026-12-16. Branch `update/comprehensive` in the worktree `C:\Projects\PeripheralStudio-update`.

- **Updated build:** `C:\Projects\PeripheralStudio-update\build\peripheral-studio.exe` (same file as `target\release\peripheral-studio.exe`, SHA-256 `5fe3a411…2619`). It has **not been launched**. The running app (`C:\Projects\PeripheralStudio\bin\app`) and the main checkout were not touched.
- **Physical verification:** none done. No device was written to, and no lighting was changed during development.

## 1. ASUS TUF A14 Ambient Awareness

### Root causes
1. **The brightness was measured inside the detected letterbox, not across the whole screen.** Your ASUS ambient layers have `black_bars: true`. The single-zone (monochrome) path measured white coverage inside the content rectangle that the black-bar detector found. A window or video with dark surroundings was therefore read as a mostly white "screen", which pushed the keyboard to High. The monochrome reading now always samples the whole selected display. Black bars and regions only affect the RGB devices' spatial layout, as before.
2. **Smoothing used the colour layers' transition settings.** Those settings were tuned for RGB colour fades, so the single-zone value lagged and then jumped. The monochrome path now has its own response model.
3. **There was no dwell and no configurable hysteresis between the 4 hardware levels.** Small changes near a threshold could flip between levels, and a level was never held long enough to look stable.

A synthetic replay of your exact saved profile produced correct values for plain black and white frames, so "always maximum" on every kind of content could not be reproduced without the hardware. Cause 1 explains it for typical content (a bright window on a dark desktop, letterboxed video). Please confirm it on the keyboard.

### What was corrected or added
- Two detection modes: **White coverage** (default; the share of near-white pixels weighted by intensity) and **Perceived brightness** (mean perceptual lightness, OKLab L, over the whole display, colour included).
- Logical target response: black 0 %, then 10 / 25 / 50 / 75 / 100 % white gives the same logical target. A black-screen threshold, sensitivity, response curve with gamma, and minimum and maximum brightness are applied to that target.
- Transitions (`mono_step`): response speed, independent brightening and dimming speeds, and transition smoothness. Big changes are followed at once; small fluctuations are damped; the value never overshoots; a black screen fades out quickly.
- Hardware quantizer: configurable hysteresis, plus a dwell time (derived from smoothness) before stepping to a neighbouring level. Switching off and jumps of two or more levels happen immediately.
- UI (Ambient editor → keyboard section): Monitor selection (existing selector), Detection mode, White detection threshold, Tint tolerance, Black screen threshold, Sensitivity, Response curve, Curve gamma, Min, Max, Response speed, Brightening speed, Dimming speed, Transition smoothness, Level hysteresis, and Reset to defaults. All are persisted in the lighting profile, as before.
- Live view: white coverage, perceived brightness, **requested (logical)** brightness and the **hardware level** (marked as confirmed when it was read back from the keyboard), with a 15-second graph. It polls only while the window is visible.

### Reused implementations
- The same ATK ACPI brightness write, read-back and 100 ms minimum write interval used by the Audio Meter and Breathing effects.
- The existing screen capture (one DXGI capture shared by all devices), downsampled sampler grid and white histogram. No second capture was added.

### Hardware limitation
The keyboard has **4 discrete backlight levels** (Off / Low / Medium / High). The Audio Meter also steps between these 4 levels. The only smooth fade the firmware offers is its own Breathe mode, which is a periodic animation and unsuitable here. Continuous brightness is therefore not possible. The logical 0–100 % target is mapped to the nearest level, and anything visible is at least Low. So 10 % and 25 % white both show Low, 50 % and 75 % show Medium, and 90 % or more shows High. The UI states this.

## 2. Razer Naga Pro adaptive hardware calibration

### Root causes
- The earlier build selected the zone labelled "side" by default and stored one calibration for the whole device.
- Compare Original and the test colours were applied to every LED.

### What was corrected or added
- **Per-zone calibration.** Each side panel profile now holds a list of zone calibrations, one per protocol LED slot (0, 1, 2), each with its own enable switch, thresholds, custom points and margin. **By default no zone is compensated.**
- **Rendering pipeline** (`finish_frame`), applied per LED for every effect: effect → standard colour calibration → brightness → adaptive compensation **only for covered, enabled slots** → transmit. Unselected slots skip the adaptive stage entirely. Compare modes and the calibration test colours affect only the selected zone.
- **Identify lighting zones.** This runs only when you press the button. It lights one LED at a time in dim grey (#404040, about 25 %) with the others off, highlights the slot in the preview and shows its hardware id (LED n). You confirm, can give the zone your own name, move to the next zone, and pick a zone to calibrate. Your previous lighting is restored when you finish or close the dialog. The app cannot see the physical light; it relies on your confirmation. Manual selection from the zone list always works.
- **Zone UI.** Interactive mouse preview, zone list, Selected zone indicator, per-zone toggle, per-zone curve, points and margin, Run calibration test, Reset selected zone calibration, Clear zone selection, Rename.
- **Wizard and spectrum test.** Retained, and scoped to the selected zone. Other zones keep the panel's existing compensation during preview.
- **Side panel profiles.** Chosen manually, because the protocol has no panel detection. They are saved per device → panel profile → zone.
- **Migration.** A version-1 (global) file is backed up as `razer-naga-pro.adaptive.v1-backup.json`. Its data is kept as a *pending* calibration attached to no zone, shown with an **Assign to zone** / **Discard** banner. (No such file exists on this computer today.)

### Hardware limitation
The custom frame addresses 3 LEDs. The labels wheel, logo and side are layout positions, not names reported by the hardware, so the UI shows "LED n" alongside them.

## 3. Files modified
- Rust:
  - `crates/ps-rgb/src/ambient.rs`
  - `crates/ps-rgb/src/adaptive.rs`
  - `crates/ps-rgb/src/lib.rs`
  - `crates/ps-profiles/src/lib.rs`
  - `crates/adapters/asus-tuf-a14/src/keyboard.rs`
  - `app/src-tauri/src/lighting.rs`
  - `app/src-tauri/src/main.rs`
- Frontend:
  - `app/src/lighting/AmbientEditor.tsx`
  - `app/src/lighting/AdaptiveCard.tsx`
  - `app/src/lighting/AdaptiveWizard.tsx`
  - `app/src/lighting/IdentifyZones.tsx` (new)
  - `app/src/lighting/adaptive.ts`
  - `app/src/lighting/api.ts`
  - `app/src/lighting/calibration.ts`
  - `app/src/pages/SoftLightingPage.tsx`
  - `app/src/styles/app.css`
  - `app/src/dev/demo.ts` (demo mocks only)

AULA F75 code was not changed.

## 4. Automated tests (all passing)
- `cargo test --workspace`: 176 tests passed, 0 failed. New or changed tests:
  - **Ambient:**
    - `white_coverage_follows_the_requested_table`
    - `regression_a_letterboxed_white_centre_is_not_a_white_screen`
    - `grayscale_and_coloured_content`
    - `resolution_and_aspect_do_not_change_the_result`
    - `black_screen_threshold`
    - `engine_uses_the_selected_display` (multi-monitor)
    - `transitions_are_smooth_fast_for_big_changes_and_never_overshoot`
    - `small_fluctuations_are_calmed`
  - **Quantizer:** `logical_brightness_maps_to_the_nearest_real_level`, `quantizer_dwell_prevents_oscillation`
  - **Adaptive:**
    - `a_new_profile_compensates_no_zone`
    - `only_selected_zones_are_compensated_each_with_its_own_settings`
    - `a_disabled_zone_passes_unchanged`
    - `unaffected_zones_keep_every_colour_and_brightness`
    - `switching_side_panel_profiles_changes_only_their_own_zones`
    - `legacy_state_migrates_without_losing_data_and_applies_nowhere`
    - `zone_slots_are_unique_and_names_are_cleaned`
  - **Profiles:** `adaptive_profiles_persist_per_adapter`, `legacy_adaptive_file_is_migrated_kept_and_applies_nowhere`
  - **App pipeline, mocked Naga, all 15 effect types and ambient frames:**
    - `adaptive_compensation_reaches_only_the_selected_zone_in_every_effect` (regression)
    - `no_zone_selected_means_calibration_only_everywhere`
    - `compare_modes_and_tests_affect_only_the_compensated_zone`
- TypeScript `tsc --noEmit`: no errors. UI layout tests: 6 of 6 pass.

## 5. Performance
- The ambient path adds one pass over the already downsampled grid per frame. There is no new capture, and the queues are unchanged.
- Keyboard writes happen only when the quantized level changes, at most 10 per second, and dwell reduces them further. Capture keeps running while the app is minimized.
- The live view polls only while the page is visible.
- The Naga compensation uses precomputed lookup tables per zone, and identity tables are skipped. Unselected slots do no extra work. The frame rate (23 ms wired, 46 ms receiver) is unchanged and no extra USB writes were added.

## 6. Needs physical verification
1. ASUS: with your profile, a dark desktop with one bright window should now give Off or Low rather than High. A full white page should give High; black should give Off. Check the speed and steadiness of the changes, and that the live view's hardware level matches the keyboard.
2. Naga: Identify lighting zones lights the expected single LED at low brightness, and the previous lighting returns afterwards.
3. Naga: with only the side panel zone selected and enabled, the logo and wheel look exactly as before, and the side panel no longer turns red on the colours you mark.

Notes: the existing engine applies master brightness before standard colour calibration. That order was kept so the F75's behaviour does not change. Nothing has been committed.
