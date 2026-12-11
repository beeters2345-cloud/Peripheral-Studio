# Progress log

Read this first when resuming. The full scope is in [project-brief.md](project-brief.md). Tool versions and locations are in [dev-environment.md](dev-environment.md).

## Stage 0: Environment setup (2026-12-11), complete apart from post-reboot checks

- All toolchains, USB/HID analysis tools and UI automation tools are installed and verified. See dev-environment.md.
- USBPcap 1.5.4.0 is installed. A restart is required. Run the **post-reboot checklist** in dev-environment.md before any USB capture.
- No application development has started. The stack is not final: Tauri 2 (Rust backend + WebView2 UI) is the leading candidate, and Stage 1 decides.

## Facts gathered so far (not yet investigated in depth)

- Reference apps installed:
  - Razer Synapse 4.0.896
  - Razer Chroma 4.0.896
  - Razer Cortex 11.12.0.14
  - AULA "F75" 2.0
  - AULA "F75 Max Gasket" 1.0.0.3
- The AULA app runs as process `OemDrv` (window title "AULA F75"). The Razer background process `RazerAppEngine` is running.
- HID devices seen by enumeration only (nothing opened):
  - `258A:010C` "BY Tech Gaming Keyboard", 6 interfaces: likely the F75
  - `1532:008F` Razer, 8 interfaces: likely the Naga Pro
- Machine: ASUS laptop (built-in PS/2 keyboard plus I2C HID), Windows 11 Home 26300. Two monitors, 2160x3840 (portrait) and 2560x1600. HVCI on.

## Next: Stage 1

1. Post-reboot USBPcap checks.
2. Inspect the AULA app(s): which one matches the keyboard, versions, every page and feature.
3. Inspect Synapse 4 and Chroma Studio: UI structure, Naga Pro pages.
4. Research Lumen75, Keylux, TrueIG F75 Configurator, Aula Control, OpenRGB, OpenRazer: protocols, IDs, licenses.
5. Read-only HID descriptor capture for the F75. USB traffic capture of the AULA app's own operations.
6. Write a feature matrix and the technical architecture. Finalise the stack.
