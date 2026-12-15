# Stage 3 verification table: AULA F75 lighting

Every lighting state Peripheral Studio can put on the F75, the exact commands it sends, and the physical result. Sources: official app capture (2026-12-11), OemDrv.exe decompile (2026-12-12), `research/aula-f75.md`.

**Status on 2026-12-12: no row has been tested on the keyboard yet.** The *Physical result* column is filled in only from a test the owner watched. "Pending" means not run.

## How a Quick Effect is written

Every native change runs the official app's sequence, 350 ms after the last change (a slider drag becomes one write):

1. Backup of the lighting block, palettes and per-key table (first write of a connection only).
2. If the effect's palette differs: `0x8A` read, `0x0A` write of the 7 × 3 palette bytes at offset `21·id`, read-back compare.
3. `0x84` read of the 128-byte block, change only offsets 9, 10 and the effect's slot, `0x04` write (skipped if nothing changed), `0x84` read-back compare.

On any failure the keyboard keeps what it showed: nothing is reset or blanked, the error is shown, and the write is retried after 3 s.

| Id | AULA app name | Peripheral Studio name | Block changes | Speed | Colour | Physical result |
|---|---|---|---|---|---|---|
| 1 | Fixed_on | Static | `[9]=0 [10]=1 [58]=bri [59]=spd<<4\|col` | – | slot or random | Pending |
| 2 | Respire | Breathing | `[10]=2 [60] [61]` | 0..4 | slot or random | Pending |
| 3 | Rainbow | Spectrum cycling | `[10]=3 [62] [63]` | 0..4 | own colours | Pending |
| 4 | Flash_away | Flash away | `[10]=4 [64] [65]` | 0..4 | slot or random | Pending |
| 5 | Raindrops | Raindrops | `[10]=5 [66] [67]` | 0..4 | slot or random | Pending |
| 7 | Ripples_shining | Ripples | `[10]=7 [70] [71]` | 0..4 | slot or random | Pending |
| 8 | Stars_twinkle | Starlight | `[10]=8 [72] [73]` | 0..4 | slot or random | Pending |
| 10 | Retro_snake | Retro snake | `[10]=10 [76] [77]` | 0..4 | slot or random | Pending |
| 11 | Neon_stream | Neon stream | `[10]=11 [78] [79]` | 0..4 | slot or random | Pending (owner's stored effect: orange, bri 8, spd 3) |
| 12 | Reaction | Reactive | `[10]=12 [80] [81]` | 0..4 | slot or random | Pending (dark until a key is pressed) |
| 13 | Sine_wave | Wave | `[10]=13 [82] [83]` | 0..4 | slot or random | Pending |
| 15 | Rotating windmill | Rotating windmill | `[10]=15 [86] [87]` | 0..4 | own colours | Pending |
| 16 | Colorful waterfall | Colourful waterfall | `[10]=16 [88] [89]` | 0..4 | own colours | Pending |
| 17 | Blossoming | Blossoming | `[10]=17 [90] [91]` | 0..4 | own colours | Pending |
| 21 | Self-define | Custom (per key) | per-key `0x06` write if different (378 planar bytes, padded to 384), then `[9]=1 [10]=21` | – | per key | Pending |
| 0 | OFF | Off | `[9]=0 [10]=0` | – | – | Pending |

Not offered (hidden by the official app's `LedMask`, and 18 was dark in the owner's earlier probe): 6 Rainbow wheel, 9 Shadow disappear, 14 Retinue scanning, 18 Rotating storm.

Controls shown per effect follow the table: no direction control exists for any effect (the firmware has none), speed only where the firmware has it, colour only where the effect uses the palette. Brightness 0–100 in the UI maps to the firmware's 0–9.

## Advanced Effects (Chroma Studio)

| Path | Commands | Physical result |
|---|---|---|
| Start streaming | `0x84` read; block with `[9]=1 [10]=21` written once (read-modify-write) | Pending |
| Each frame | `0x08` live frame, 378 bytes interleaved RGB per LED slot, every ≥ 47 ms, **repeated even when unchanged** | Pending |
| Stop (switch back to a Quick Effect, quit, unplug) | Previous `[9]` and `[10]` restored with one block write | Pending |
| Store in keyboard (static scenes only, on request) | per-key `0x06` write if different; Self-define stays selected | Pending |
| Lighting toggle off / switch-off rules | Streaming: black frames (nothing stored). Quick Effect: `[10]=0` | Pending |

## Other checks to record

| Check | Physical result |
|---|---|
| Key positions: Esc, Space, Enter, Right, Fn painted different colours | Pending |
| Typing for a minute during streaming: no dropped, doubled or stuck keys | Pending |
| Unplug and replug during streaming: no error loop, profile re-applied on reconnect | Pending |
| Profile switch applies at once | Pending |
| Every effect compared with the same setting chosen in the official AULA app | Pending |
| Speed 0 slower or faster than 4 | Pending |
| Brightness 0 dim or dark | Pending |
