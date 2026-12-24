# Lighting performance: measurements

How fast frames reach each device, what it costs, and how to measure it again. Every number says
where it came from: **device** (the physical device on the test laptop), **simulated** (the real
driver code over a simulated USB link) or **CI**.

## How to measure

- **Settings › Diagnostics**, each device: *Lighting link* shows frames per second reaching the
  device, the protocol's allowed rate, write time (average and peak), frames replaced by a newer
  one before the device could take them, failed writes and the last error.
- **Timing log**: start the app with `RUST_LOG=peripheral_studio=debug`; every 5 s the log
  (Settings › Diagnostics › log file) gets median / p95 / max of each device's render period,
  render work, write or transaction time and send gap.
- **F75 Max pacing**: `cargo run --release -p aula-sonix --example pacing [-- <ms per report>]`
  compares the old and new output behaviour over a simulated link.
- **CPU per thread**: every thread is named (`output-<device>`, `lighting-<device>`,
  `ambient-<display>`, `ps-discovery`); Process Explorer or `GetThreadDescription` shows them.

## AULA F75 Max: slow, uneven animation (fixed in 0.4.0-alpha.1)

**Symptom (device, 2026-12-19):** animations on the F75 Max were slow, jerky and inconsistent.

**Cause (code):** two faults in the SONiX output path.

1. `Sonix::frame` answered "not due yet" with the same value as "unchanged", so the output loop
   marked the frame as sent and dropped it.
2. The 50 ms frame time was counted from the *end* of the previous write. A write takes 60–70 ms
   (8 pages plus the reference driver's 7/3/6 ms pauses and two replies), so almost every frame
   arrived "too soon" and was dropped.

**Fix:** a `TooSoon` result (the frame is kept and sent once due) and start-to-start pacing.
The reference driver's command timings are unchanged.

**Measured (simulated link, 2 ms per feature report, renderer at 20 frames/s, 6 s each):**

| | Frames/s reaching the keyboard | Gap between frames | Write |
|---|---|---|---|
| Before | 6.7 | median 150 ms (149–152) | 72 ms |
| After | 13.7 | median 74 ms (72–77) | 72 ms |

With 1 ms per report: 6.7 → 15.7 frames/s, 150 → 64 ms gaps.

**Not yet measured on the keyboard itself.** The keyboard was unplugged when the fix was made.
Re-test with Settings › Diagnostics open. The remaining limit is the write time itself (the
reference driver's fixed pauses). Shortening them needs testing on the device, one pause at a time.

## Even animation steps on slow devices

A device that takes frames more slowly than its protocol's frame time (for example the F75 Max at
about 72 ms per write against a nominal 50 ms) used to be sent whichever frame was newest. The
animation then advanced in steps of 50, 50, 100 ms. Rendering now follows the measured write time
(plus 2 ms), so every step is the same size. This applies to drivers that refuse early frames
(F75 Max, Razer, Naga Pro, Bloody). The F75 family paces inside its own write and is unchanged.

## Test laptop, 0.4.0-alpha.1 (device, 2026-12-19)

AULA F75 (wired), Razer Naga Pro (wired), ASUS TUF A14 keyboard backlight. The app was in the
tray with the owner's own lighting, timing logs on.

| Device | Render period | Render work | Write |
|---|---|---|---|
| AULA F75 | 33.4 ms (p95 33.6) | 0.1 ms (max 0.6) | 58.9 ms per frame (p95 59.9), about 17 frames/s, self-paced |
| Razer Naga Pro | 23.3 ms (p95 23.6) | ≤ 0.2 ms | 5 ms per frame; a still scene sends the once-a-second keepalive only |
| ASUS TUF A14 | 33.4 ms | ≤ 0.4 ms | level writes only when the level changes |

**Process:** 65 MB working set. CPU in the tray: 16.5 % of one core (0.7 % of the 24-thread
processor) over 30 s, split by thread over 20 s:

| Thread | Share of one core |
|---|---|
| `ambient-primary` (screen capture for Ambient) | 6.7 % |
| unnamed (runtime / window) | 3.9 % |
| `output-` Naga Pro | 1.6 % → fixed by the next change |
| `ps-discovery` | 1.1 % |
| `output-` F75, `output-` ASUS | 0.7 %, 0.6 % |
| `lighting-` (renderers) | 0.2–0.4 % each |

The Naga Pro's output thread polled for new frames every millisecond. Since 0.4.0-alpha.2 the
output threads sleep until a frame is pushed.

The Ambient capture uses DXGI desktop duplication with a GPU downscale, low thread priority,
duplicate-frame detection, and a cap of 25 % duty or 10 Hz under high system load. Its cost is
the price of live screen sampling.

## The whole application

The `simulation` feature builds the complete app with pretend devices. It lists and opens no real
device, shows no window or tray icon, reads no keys, captures no screen and needs its own data
folder. It is off in every normal build.

```powershell
$env:TAURI_CONFIG = '{"identifier":"dev.peripheralstudio.simulation"}'   # keeps away from an installed copy
cargo build --release -p peripheral-studio --features tauri/custom-protocol,simulation --locked
tools/measure/measure.ps1 -Exe target/release/peripheral-studio.exe -Work lit -Tag mine
```

`-Work` is `listed` (five devices, lighting off), `lit` (five devices, moving effect) or `ambient`.

**Measured 2026-12-24 (simulated)**, test laptop, below-normal priority, 10 s of CPU time per run.
"Before" is commit 6f6e8e9, the end of Phase 2. Two runs each, in turn.

| Five devices, lighting off | Before | After |
|---|---:|---:|
| App core started | 27 and 31 ms | 28 and 31 ms |
| Devices recognised | 34 and 37 ms | 33 and 37 ms |
| Window and web view created | 842 and 962 ms | 855 and 859 ms |
| Memory, app process | 11.6 MB | 11.3 and 11.4 MB |
| Memory, web view (6 processes) | 313 and 323 MB | 293 and 295 MB |
| CPU, app process | below 0.2 % of one thread | below 0.2 % |
| CPU, web view | 0.6 % | 0.3 and 1.1 % |

| Five devices lit (one run each) | Moving effect | Ambient |
|---|---:|---:|
| Memory, app process | 12.7 MB | 16.4 MB |
| CPU, app process | 5.0 % of one thread | 8.5 % |
| Frames/s: F75, Naga Pro, Corsair K70, ASUS Strix Scope | 20.0, 21.5, 17.0, 16.0 | 20.0, 21.5, 17.0, 15.5 |
| Failed writes | 0 | 0 |

Limits of these numbers:
- The USB scan every two seconds, screen capture and the tray are not in them, so real idle and
  ambient CPU are higher.
- The window was never visible. A visible window with an animated preview costs more.
- Pretend USB reports take 1 ms. Real devices differ.
- The K70 and the Strix Scope get fewer frames than their protocol allows (25 and 20). The output
  loop was built this way before Phase 2.5; there is no "before" run of the lit workload.

## 0.4.0 release candidate on the real devices (2026-12-24)

Release build with three real devices. Tray, USB scan, key hook and a visible window included.

| | Measured |
|---|---:|
| App core started / tray ready | 23 to 25 ms / 57 to 61 ms |
| Lighting restored on three devices | 676 and 690 ms |
| Window created at start / opened again after its release | 762 and 817 ms / 668 ms |
| App memory without / with screen capture | 23 MB / 71 MB (steady over five minutes) |
| Web view memory, window open or just hidden | 246 to 336 MB |
| Web view memory, hidden for more than five minutes | **0 MB** (was about 300 MB) |
| App CPU with lights on | 2 to 5 % of one thread |

About 210 MB of the web view's memory belongs to its graphics process. Switches to reduce it were tried: they made no difference or made it larger, so none is used. Direct-colour keyboards now count their frame time from the start of a write; the gain has not been measured on a real one.
