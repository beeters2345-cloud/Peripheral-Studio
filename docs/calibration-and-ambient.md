# Keyboard colour calibration and Ambient Awareness (AULA F75)

Built 2026-12-12. **Not yet tested on the keyboard**: nothing in this file has been seen on the physical F75. The hardware steps are in [stage3-hardware-tests.md](stage3-hardware-tests.md) sections E and F.

## Colour pipeline

```
RGB effect (Quick Effect, Chroma Studio layer, Ambient Awareness, …)
  → layer compositing (masks, opacity, blend, order)
  → global brightness
  → colour calibration            (ps_rgb::calibration::Corrector, this keyboard model only)
  → hardware encoding             (aula-f75: 0x08 live frame, or 0x04/0x06/0x0A stored tables)
  → keyboard
```

- Calibration is not an effect or a layer. It is applied in `app/src-tauri/src/lighting.rs` to the frames and tables that go to the keyboard, after everything else.
- The on-screen preview stays uncorrected: it shows what the colours are meant to look like.
- Calibration is stored per keyboard model (adapter), not per profile: `%APPDATA%\PeripheralStudio\profiles\calibration\aula-f75.json`. A missing file means no calibration, and the keyboard keeps its original colours.
- There are no built-in presets. A preset exists only after the owner saves one in the wizard.
- Nothing on the computer's display side is changed: no monitor settings, no Windows colour profiles, no GPU or display calibration. The display only shows reference colours in a normal window.

## The calibration model

Chosen for stability and low cost. It is evaluated once per LED per frame, so about 84 LEDs × 21 frames/s on the F75.

1. **White balance**: diagonal gains from the red, green and blue levels, temperature (warm ↔ cool) and tint (green ↔ magenta), normalised so the strongest channel is never above 1, times overall intensity.
2. **Hue-anchored colour adjustments**: nine anchors (red 0°, orange 30°, yellow 60°, green 120°, cyan 180°, blue 240°, purple 270°, magenta 300°, pink 330°). Each anchor has a hue shift (±30°), saturation (50–150 %) and intensity (50–150 %).
   - Adjustments are interpolated linearly between neighbouring anchors, so secondaries refine the wheel instead of replacing single colours. The hue sweep test checks there are no jumps.
   - Intensity is weighted by saturation, so whites and greys are never tinted by colour adjustments.
3. **Tone curve**: the LED level for 10, 25, 50, 75 and 100 % grey. A monotone cubic (Fritsch–Carlson) through (0,0) and those five points, stored as a 1024-entry lookup table. It corrects the LEDs' non-linear brightness response.
4. Colours pushed out of range are scaled down as a whole, keeping their hue rather than clipping one channel. A lit input never becomes black, and the identity calibration is skipped exactly.

Alternatives considered:
- A full 3×3 matrix is cheap but cannot fix hue errors that differ around the wheel.
- A 3D LUT can fix anything but needs many measured points and interpolates poorly from a handful of eye-matched adjustments.

The anchor model plus a 1D tone LUT is what can be adjusted by eye in a wizard. All values are sanitised (clamped, tone strictly increasing) when loaded and saved.

## What calibration can reach on the F75

| Lighting | Calibrated | Why |
|---|---|---|
| Chroma Studio (any layer, including Ambient Awareness) | **Full** | Rendered by Peripheral Studio and streamed; every frame is corrected |
| Quick Effect "Custom" (per-key) | **Full** | Each key colour is corrected before the table is written |
| Quick Effect with a chosen colour (static, breathing, …) | **Partial** | The colour written to the palette is corrected. The keyboard computes the effect's fades and brightness steps itself, and those cannot be corrected |
| Quick Effect with Random Color (colour 7) | **Not calibrated** | The keyboard generates the colours itself |
| Quick Effects without a colour choice (ids 3, 15, 16, 17) | **Not calibrated** | The keyboard generates the colours itself |
| Off | n/a | |

- The card on the Lighting page shows the level for the current lighting. Hardware effects are never silently replaced: the card suggests Chroma Studio for calibrated colours.
- "Read from keyboard" while a calibration is active reads back the corrected stored colours. This is a known limitation.
- Calibration never adds a write: corrected native tables go through the same debounced, only-if-different write path as before.

## The wizard

Seven steps: display, white balance, primaries, secondaries, brightness and gamma, verify, save.

- **Display step**: displays come from Windows' DisplayConfig and DXGI, read only, and show name, resolution and HDR state.
  - On a display other than the app's, the reference colour is shown full screen in a borderless window. Click it or press Esc to hide it.
  - On the app's own display it is shown large inside the wizard.
- **Keyboard output**: test colours are streamed as live frames (`0x08`) through the override scene and are never written to keyboard memory. The working calibration is a preview that replaces the stored one only while the wizard is open.
- **Cancel, Esc, or the window hidden to the tray**: the override, the preview and the reference window are removed. The keyboard returns to the previous effect, brightness and calibration, which were never changed.
- **Save**: stores the preset and makes it active, then removes the override.

## Ambient Awareness

A Chroma Studio effect, so it gets masks, order, visibility, duplicate, delete, opacity and blend like any other layer.

### Capture

Implemented in `crates/ps-capture`, Windows only, in the backend process.

- **API**: DXGI Desktop Duplication (`DuplicateOutput1` with FP16 or BGRA, falling back to `DuplicateOutput`).
  - Windows Graphics Capture was considered. It needs a WinRT frame pool, draws a capture border unless the app is allowed to turn it off, and gives nothing extra for a whole-display, low-resolution sample. Desktop Duplication also reports when nothing changed, which makes still screens nearly free.
- **Downsampling on the GPU**: a small pixel shader samples 64 points per output pixel into a 128-pixel-wide target.
  - Only that target (about 74 KB at 16:9, FP16) is copied to the CPU.
  - No full-resolution copy or mip chain: a 4K HDR mip chain would cost about 88 MB of video memory and a full-frame copy per sample.
- **HDR displays**: scRGB is divided by the display's SDR white level, highlights are soft-compressed, and the result is encoded as sRGB.
- **Rate**:
  - The sampler asks for a new frame at the target rate (Eco 10/s, Balanced 24/s, High 60/s, Custom 5–60/s).
  - Unchanged desktops and cursor-only moves cost almost nothing, and near-identical frames are dropped.
  - It slows to 10/s when sampling takes over 25 % of its interval or the system CPU is above 90 %.
  - It pauses while the display is off.
  - The GPU thread runs at a lowered priority.
- **Sharing**: one sampler thread per display, shared by all Ambient layers. It stops 2 s after no visible Ambient layer asks for frames: the layer hidden, the profile switched to a Quick Effect, or the keyboard disconnected.
- **Stale frames**: only the latest frame is kept and nothing is queued.
- **Privacy**: no screen image is stored, saved, logged or sent anywhere, and no image reaches the interface. The interface only receives numbers (rate, time per sample, display name).

### Analysis

In `ps_rgb::ambient`.

- Each frame becomes a 32×18 grid with the mean colour, a "vivid" colour (weighted by saturation² × value, so white text, subtitles and grey UI count little) and a salience value per cell.
- **Black bars**: rows and columns with luma below 0.04 at the edges, each up to 35 % of the frame, are removed (letterbox and pillarbox).
- **Modes**:
  - Spatial: Gaussian weights from each key's position over the grid.
  - Dominant: a 24-bin hue histogram.
  - Average.
  - Edges: the nearest screen edge.
  - Custom region: a rectangle mapped onto the layer's keys.
- **Appearance**: brightness, saturation, sensitivity (mean ↔ vivid), minimum brightness, and dark scenes (Follow dims with the screen; Hold keeps the last colours while the screen is nearly black).
- **Motion**: adaptive smoothing. Small changes are smoothed strongly (no flicker), large changes such as scene cuts follow quickly. Set by smoothing, response speed and transition duration.

### Keyboard output

- The F75 accepts live frames no faster than the verified gap of about 47 ms, so at most about 21 frames/s reach the keyboard whatever the sampling rate. High mode only shortens the delay between the screen and the keys.
- Ambient frames are streamed with the volatile live command `0x08` only. Nothing is written to the keyboard's memory while it runs. Only the latest frame is sent: frames never queue.
- Ambient output passes through calibration like any other effect.

## Benchmark (2026-12-12, this laptop, no keyboard involved)

Measured with `cargo run --release -p ps-capture --example bench -- <seconds> [display]`.
- The bench runs the same sampler and analysis as the app; nothing is sent to a device or saved.
- Machine: 24 logical cores, two displays: `\\.\DISPLAY1` 2560×1600 SDR (laptop panel, primary) and `\\.\DISPLAY2` 2160×3840 SDR (portrait TV).
- GPU use was read from Windows' "GPU Engine" counters for the bench process, about once a second.
- Warm-up (device creation, shader compile, first frame) is excluded from each mode.

**Moving content** (DISPLAY2, a full-window colour animation at the display's refresh rate, 5 s per mode):

| Mode | Target | Samples/s | New frames | CPU per sample | Present → analysed | CPU (one core) | CPU (whole machine) | Working set |
|---|---|---|---|---|---|---|---|---|
| Eco | 10 | 10.0 | 49 | 1.9 ms | 7.8 ms | 0.9 % | 0.04 % | 48 MB |
| Balanced | 24 | 24.0 | 120 | 1.5 ms | 7.4 ms | 15.9 % | 0.66 % | 47 MB |
| High | 60 | 60.0 | 294 | 1.9 ms | 8.2 ms | 9.1 % | 0.38 % | 47 MB |

- GPU engine use for the bench process stayed between 0.1 % and 1.0 % across the run.
- The CPU figures come from process times over 5 s and are noisy: Balanced measured higher than High in this run. Treat them as "low single digits to about 16 % of one core", not as exact values.
- "CPU per sample" is the wall time of one capture, downsample, read-back and analysis, including the wait for the GPU.

**Still desktop** (DISPLAY1, nothing changing, 8 s per mode): 10.0, 24.0 and 60.0 ticks per second with 0 new frames. CPU was 0.00 %, 0.00 % and 1.6 % of one core.

**Memory and idle**:
- The process working set grew from about 15 MB to about 47 MB while sampling. After sampling stopped it settled at about 27 MB with 0.00 % CPU (D3D runtime and cached shaders stay loaded).
- In the app, the sampler thread and its device are released 2 s after no Ambient layer asks for frames.

Not measured yet:
- End-to-end latency to the keyboard LEDs. This needs the F75; the transmit rate is capped at about 21 frames/s by the verified 47 ms gap.
- An HDR display, since none is connected.
- Load inside the full app while streaming to the keyboard.
- Results on other GPUs.

These belong to the hardware tests (section F).

## Black handling and tone controls (Stage 4)

Black means off. The rules that guarantee it:
- **No white or grey fallback.** Empty zones, NaN pixels and missing frames are black.
- **Minimum brightness only lifts lit colours.** It lifts black too only if you turn Preserve Pure Black off.
- **Spatial lightness is each key's own.** Lightness is the plain local mean, refined per cell for colourful cells only. Hue and chroma come from the vivid colours, so white text and subtitles don't bleach a scene and red beside green doesn't turn brown.
- **Tone controls work in OKLab.** Saturation and vibrance scale only chroma, and out-of-gamut colours lose chroma rather than hue.
- **Notifications don't flash the keys.** A change counts as a scene cut only when most keys change. Moves towards black follow the response speed.
