# Project brief: Universal Open Source Peripheral Studio

The owner's original brief, saved here so development can resume without re-supplying it. This file is authoritative for scope and priorities.

## 1. Primary objective
Develop a fully functional, open source alternative to Razer Synapse and Razer Chroma Studio that supports peripherals from multiple manufacturers through a unified interface.
Use the locally installed Razer Synapse software as the primary visual, functional and interaction reference.
Reproduce the Synapse experience as closely as possible, with independently implemented code, original assets, neutral branding and one major visual difference: replace Razer's green interface accent with white.
This is not simply an RGB controller. It must eventually become a complete replacement for manufacturer-specific peripheral configuration software.

## 2. Development priorities
1. AULA F75 keyboard.
2. Advanced RGB customization studio.
3. Real time screen reactive lighting.
4. Razer Naga Pro mouse.
5. Expandable support for additional peripherals.

The AULA F75 is the highest priority. Do not sacrifice its functionality to implement additional devices prematurely.

## 3. Study the existing software
Locate and thoroughly inspect the AULA F75 configuration software, Razer Synapse, and Razer Chroma App / Chroma Studio installed on this machine.
Use desktop inspection, screenshots, UI automation, public documentation and authorized hardware communication analysis.
Study every accessible page, tab, setting, dropdown, slider, interaction, animation, popup, device visualization and customization feature.
Document exact installed versions. Create a comprehensive feature comparison and identify how every AULA-specific feature can be integrated naturally into the Synapse interface.
Do not rely solely on online screenshots or assumptions.
Do not modify the original applications or extract their proprietary source code or protected assets.

## 4. Visual design
Reproduce the overall Razer Synapse experience with extremely high visual fidelity: navigation structure and positioning, device dashboard, device cards and previews, configuration tabs, settings hierarchy, typography proportions, spacing and alignment, dropdowns/sliders/toggles, context menus and tooltips, panel arrangements, profile selectors, advanced lighting editor, window behavior and resizing.
Replace all green accents with white or neutral grayscale. RGB lighting previews keep full color.
Dark, predominantly black and charcoal interface.
No generic AI-generated dashboard designs, excessive rounded corners, gradients, glass effects, unnecessary cards or decorative elements.
Create original device illustrations and branding. Do not distribute proprietary Razer assets.
Every page should feel like part of the same professional desktop application.

## 5. Automatic device detection
Robust discovery of supported keyboards, mice and other peripherals via wired USB, 2.4 GHz receivers, and Bluetooth (where configuration communication is supported).
Identify devices using verified hardware identifiers, HID interfaces, firmware information and connection properties.
Update the dashboard live on connect/disconnect. Show correct name, illustration, connection status and battery where available.
Never show multiple copies of one physical device because it exposes multiple HID interfaces.
Never send unverified configuration commands to unsupported devices.

## 6. Universal device architecture
Modular hardware integration. Each device has an independently maintainable adapter containing: identifiers, connection compatibility, protocol, physical layout, RGB zones and LED coordinates, supported commands, hardware effects, supported features, firmware compatibility, configuration limits, read/write operations, recovery/restoration procedures.
The UI is generated from the device's capability definitions. Adding a device must not require re-architecting.
Provide a documented device integration SDK and an example adapter.

## 7. Unsupported features
Keep the familiar Synapse layout even when a device lacks a feature; show such controls disabled/gray with a clear explanation.
Differentiate: supported natively by hardware; supported through software emulation; requires wired connection; requires background service; physically unsupported; not yet implemented; not yet verified.
Never confuse unimplemented with physically unsupported. Never present a functional-looking control that does nothing.

## 8. AULA F75 integration
Implement every configuration feature in the installed AULA F75 software, including where supported: every factory RGB effect, per-key lighting, custom colors, brightness, effect speed, effect direction, lighting zones, key remapping, function layer customization, multimedia assignments, macro recording/playback, profile management, onboard memory, sleep settings, battery information, rotary knob configuration — plus anything else found in the manufacturer app.
Reorganize into corresponding Synapse-style pages.
Accurate interactive visualization of the owner's specific F75 (physical layout, legends, knob, LED positions), updating in real time with lighting/assignment changes.

## 9. Advanced RGB Studio
Recreate Razer Chroma Studio workflows. Independent real-time RGB rendering engine.
Features: interactive keyboard and mouse canvas; individual LED / key selection; rectangle selection; multi-select; whole-device selection; preset key groups; independent effect layers; drag-to-reorder layers; layer visibility, duplication, opacity, blending; effect editing; gradients; custom palettes; RGB and hex input; effect previews; undo/redo; import/export of lighting profiles; multiple saved configurations; synchronized lighting across devices.
Effects: Static, Breathing, Spectrum cycling, Wave, Reactive, Ripple, Starlight, Fire, Wheel, Audio visualization, Ambient awareness, Custom animations — plus every native AULA effect.
Distinguish firmware-rendered from software-rendered effects; manage both through one interface.

## 10. Screen reactive RGB (critical)
The F75 reacts to on-screen content, like Razer Ambient Awareness. Real-time screen sampling with an efficient Windows capture API; map screen regions to physical LEDs (left-blue → left keys blue; explosions → orange/red; sunsets → warm gradient; fast changes reflected smoothly).
Settings: monitor selection, capture region, entire screen, app/window capture where supported, per-region mapping, brightness, saturation, contrast, color intensity, temporal smoothing, response speed, black-level threshold, target refresh rate, performance mode, automatic letterbox/black-bar handling. Multi-monitor support. Accurate preview of region→LED mapping.
Use DXGI Desktop Duplication or Windows Graphics Capture based on measured performance/compatibility.
Aim for 30–60 FPS internal rendering; adapt hardware transmission to the keyboard's verified capabilities.
Typing responsiveness takes priority over RGB rate: no typing delay, missed keys, or excessive USB traffic.
Screen capture stays local. Never save or transmit screen contents.

## 11. Music reactive lighting
Windows system-audio (loopback) capture, no microphone. Spectrum visualization, bass-reactive, beat detection, waveform, volume-reactive, adjustable frequency sensitivity, smoothing, multiple styles. Combinable with other effects via the layer system.

## 12. Keyboard customization
Synapse-style interactive key configuration: standard assignments, mouse actions, multimedia, app launching, shortcuts, macros, secondary function layers, profile switching, lighting controls, disabling keys.
Software-based alternatives for advanced functionality where practical, clearly distinguished from firmware assignments.
Prevent accidental lockout of essential keys; provide an accessible recovery mechanism.

## 13. Razer Naga Pro integration
After the F75 is complete and validated. Inspect how local Synapse configures the mouse.
Features: button remapping, interchangeable side plate layouts, DPI stages, polling rate, sensitivity, secondary assignments (Hypershift), RGB, battery, sleep, low-power, surface calibration, onboard profiles, macros. Wired and wireless where possible. Auto-detect active side plate if exposed by the protocol. Integrates with the lighting studio. Must not require Synapse to be installed/running for independently supported functionality.

## 14. Profiles and automation
Profiles contain device settings, key mappings, macros and lighting. Support auto-switching by active application, game profiles, work profiles, duplication, import/export, local backups, manual switching, cross-device sync, restoring manufacturer defaults.
All local. No mandatory account, cloud service or internet connection.

## 15. Research existing open source implementations
Before writing protocols from scratch, investigate: Lumen75 (whiskey00), Keylux (SibteProf), AULA F75 Configurator (TrueIG), Aula Control (FaizAsta), OpenRGB, OpenRazer.
Study architecture, hardware communication, verified device IDs, connection methods, limitations. Pay particular attention to Lumen75 (reportedly has screen ambience, audio visualization, macros, remapping, per-key lighting for the F75).
Verify each matches the owner's exact hardware revision. Review licenses before incorporating code; use a compatible open source license; maintain attribution and third-party license docs. Do not blindly combine incompatible repos or assume Linux drivers work unchanged on Windows.

## 16. Hardware safety
Never flash or modify peripheral firmware.
Never replace essential Windows keyboard/mouse drivers without explicit approval.
Start hardware investigation read-only.
Back up existing configuration before modifying persistent hardware settings, wherever possible.
Only send commands verified against the correct device and firmware.
Prevent conflicts with Razer Synapse, OpenRGB and AULA software. Implement exclusive device access management, command rate limiting, timeouts and safe recovery.
Never continuously write animation frames to persistent device memory; keep real-time lighting separate from persistent configuration.
Handle unexpected disconnects, crashes, sleep and wake safely.

## 17. Performance and architecture
Production-quality desktop application, not a website disguised as a device manager.
Choose the stack on measured performance, hardware access and maintainability; consider a Rust backend with a lightweight desktop UI framework.
Separate components: desktop UI, device discovery service, hardware adapters, RGB rendering engine, screen capture engine, audio capture engine, profile manager, background service, macro engine.
Responsive during intensive rendering. Tray minimization with lighting continuing when the window is closed. Optional launch at startup. Minimal CPU/GPU/RAM/USB usage. Backend designed so future Linux support doesn't need a rewrite.

## 18. Development stages
1. Inspect existing software, hardware, public repos and device capabilities. Produce a feature matrix and technical architecture.
2. Desktop interface, navigation, design system and automatic device discovery.
3. Implement and physically verify complete AULA F75 integration.
4. Advanced RGB studio and layered effect engine.
5. Screen-reactive and audio-reactive lighting, optimized.
6. Razer Naga Pro integration.
7. Testing, performance optimization, documentation and Windows installer.

Save progress and technical findings after every stage so development can resume without repeating research.

## 19. Testing requirements
Test with the actual connected hardware. Rendering UI is not completion; physical devices must respond correctly.
Test connect/disconnect, app restarts, profile persistence, RGB streaming, simultaneous typing, sleep/wake, manufacturer software conflicts, restoring defaults.
Measure actual RGB update rates, resource use and input responsiveness.
Simulation only when hardware is unavailable, explicitly marked unverified. Never fabricate hardware test results.

## 20. Immediate instructions
Inspect the Windows environment, installed manufacturer apps and connected devices. Research existing open source implementations before choosing the final architecture. Build a complete feature inventory and determine the safest, most efficient way to support the owner's exact F75. Create the project structure and develop in priority order.
No superficial mockup, generic RGB controller or collection of nonfunctional settings. The final product should feel like a complete, manufacturer-independent Synapse with white accents, advanced RGB customization and expandable hardware support.
