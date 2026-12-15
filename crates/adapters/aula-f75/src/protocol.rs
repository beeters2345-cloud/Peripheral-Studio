//! AULA F75 wired protocol: pure encoders and decoders, no I/O.
//!
//! Every frame here was taken from the official AULA app's own USB traffic on the owner's board
//! (capture of 2026-12-11, research/aula-f75.md) and is tested against those captured bytes in
//! `tests/protocol_captures.rs`. Nothing is guessed: offsets without a captured meaning are kept
//! byte for byte (read-modify-write).

use ps_core::{Error, Result, Rgb};

pub const REPORT_ID: u8 = 0x06;
pub const REPORT_LEN: usize = 520;
pub const HEADER_LEN: usize = 8;

pub mod cmd {
    pub const ID_READ: u8 = 0x82;
    pub const KEYMAP_READ: u8 = 0x83;
    pub const LED_WRITE: u8 = 0x04;
    pub const LED_READ: u8 = 0x84;
    pub const PERKEY_WRITE: u8 = 0x06;
    pub const PERKEY_READ: u8 = 0x86;
    pub const LIVE_WRITE: u8 = 0x08;
    pub const PALETTE_WRITE: u8 = 0x0A;
    pub const PALETTE_READ: u8 = 0x8A;
}

pub const ID_LEN: u16 = 6;
pub const LED_LEN: usize = 128;
pub const KEYMAP_LEN: usize = 512;
pub const PALETTE_LEN: usize = 512;
pub const PERKEY_LEN: usize = 378;
/// The app pads the per-key payload to 384 bytes and puts 0x180 in the length field.
pub const PERKEY_WRITE_LEN: usize = 384;
pub const LIVE_LEN: usize = 378;
pub const SLOTS: usize = 126;

/// Reply to the id query for the tri-mode F75 (`Psd=3,0,0,0,0,cd`).
pub const TRI_MODE_ID: [u8; 6] = [0x03, 0x00, 0x00, 0x00, 0x00, 0xCD];
pub const SIGNATURE: [u8; 2] = [0x5A, 0xA5];

/// Wired live frames need at least 46 ms between writes (≤ 21.7 fps). The official app streams at
/// 46.5-47 ms; faster starves the keyboard's key scanning (reported by Keylux).
pub const MIN_LIVE_GAP_MS: u64 = 47;
/// Live frames are an overlay: the firmware drops back to its stored per-key table when they stop
/// arriving. The official app therefore sends every frame, changed or not, at its fixed cadence
/// (capture 2026-12-11: consecutive identical music-mode frames 46.5-47 ms apart). Peripheral
/// Studio does the same and never skips a repeated frame.
pub const LIVE_REPEATS_UNCHANGED: bool = true;

/// 8-byte header: `06 cmd sub 00 total=1 index=0 lenLE`.
pub fn header(cmd: u8, sub: u8, len: u16) -> [u8; HEADER_LEN] {
    [REPORT_ID, cmd, sub, 0x00, 0x01, 0x00, len as u8, (len >> 8) as u8]
}

/// Full 520-byte feature report. `payload` may be shorter than the length field (zero padded).
pub fn packet(cmd: u8, sub: u8, len: u16, payload: &[u8]) -> [u8; REPORT_LEN] {
    let mut p = [0u8; REPORT_LEN];
    p[..HEADER_LEN].copy_from_slice(&header(cmd, sub, len));
    let n = payload.len().min(REPORT_LEN - HEADER_LEN);
    p[HEADER_LEN..HEADER_LEN + n].copy_from_slice(&payload[..n]);
    p
}

// ---------------------------------------------------------------------------------------------
// Effects
// ---------------------------------------------------------------------------------------------

pub const EFFECT_OFF: u8 = 0;
pub const EFFECT_SELF_DEFINE: u8 = 21;
pub const BRIGHTNESS_MAX: u8 = 9;
pub const SPEED_MAX: u8 = 4;
pub const PALETTE_SLOTS: usize = 7;
/// Colour value meaning "multicolour" (the app's "Colourful").
pub const COLOURFUL: u8 = 7;

#[derive(Debug, Clone, Copy, serde::Serialize)]
pub struct EffectInfo {
    /// Firmware id (lighting block offset 10).
    pub id: u8,
    /// Name in Peripheral Studio.
    pub label: &'static str,
    /// Name in the official app, for users switching over.
    pub app_name: &'static str,
    pub speed: bool,
    pub colour: bool,
    pub brightness: bool,
}

const fn fx(id: u8, label: &'static str, app_name: &'static str, speed: bool, colour: bool) -> EffectInfo {
    EffectInfo { id, label, app_name, speed, colour, brightness: true }
}

/// The effects the official app offers for this keyboard, in its order. Capabilities per effect
/// come from the app's `LedOpt` table; none of the firmware effects has a direction setting.
pub const EFFECTS: &[EffectInfo] = &[
    fx(1, "Static", "Fixed_on", false, true),
    fx(2, "Breathing", "Respire", true, true),
    fx(3, "Spectrum cycling", "Rainbow", true, false),
    fx(4, "Flash away", "Flash_away", true, true),
    fx(5, "Raindrops", "Raindrops", true, true),
    fx(7, "Ripples", "Ripples_shining", true, true),
    fx(8, "Starlight", "Stars_twinkle", true, true),
    fx(10, "Retro snake", "Retro_snake", true, true),
    fx(11, "Neon stream", "Neon_stream", true, true),
    fx(12, "Reactive", "Reaction", true, true),
    fx(13, "Wave", "Sine_wave", true, true),
    fx(15, "Rotating windmill", "Rotating windmill", true, false),
    fx(16, "Colourful waterfall", "Colorful waterfall", true, false),
    fx(17, "Blossoming", "Blossoming", true, false),
    EffectInfo { id: EFFECT_SELF_DEFINE, label: "Per-key colours", app_name: "Self-define", speed: false, colour: false, brightness: false },
    EffectInfo { id: EFFECT_OFF, label: "Off", app_name: "OFF", speed: false, colour: false, brightness: false },
];

pub fn effect(id: u8) -> Option<&'static EffectInfo> {
    EFFECTS.iter().find(|e| e.id == id)
}

// ---------------------------------------------------------------------------------------------
// Lighting block (0x04 / 0x84)
// ---------------------------------------------------------------------------------------------

/// Offsets this crate may change in the lighting block. Everything else (debounce, tap, sleep,
/// Win lock, side bar, knob, OS mode, unknown bytes) is preserved from the keyboard's own copy.
pub fn is_lighting_offset(i: usize) -> bool {
    i == 9 || i == 10 || (58..=125).contains(&i)
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LedBlock(pub [u8; LED_LEN]);

impl LedBlock {
    pub fn from_bytes(b: &[u8]) -> Result<Self> {
        if b.len() < LED_LEN {
            return Err(Error::Reply(format!("lighting block is {} bytes, expected {LED_LEN}", b.len())));
        }
        let mut a = [0u8; LED_LEN];
        a.copy_from_slice(&b[..LED_LEN]);
        if a[LED_LEN - 2..] != SIGNATURE {
            return Err(Error::Reply("lighting block lacks the 5A A5 signature".into()));
        }
        Ok(Self(a))
    }

    pub fn effect(&self) -> u8 {
        if self.0[9] == 1 { EFFECT_SELF_DEFINE } else { self.0[10] }
    }

    /// Selects an effect the way the app's Save does: Self-define sets offset 9 = 1 and offset
    /// 10 = 0x15 (captured `[9]00>01 [10]0b>15`); other effects clear offset 9.
    pub fn set_effect(&mut self, id: u8) {
        if id == EFFECT_SELF_DEFINE {
            self.0[9] = 1;
            self.0[10] = EFFECT_SELF_DEFINE;
        } else {
            self.0[9] = 0;
            self.0[10] = id;
        }
    }

    /// Offset of an effect's brightness byte (its `speed << 4 | colour` byte follows).
    ///
    /// The official app writes one pair per entry of KB.ini's `LedOpt` list at `0x3A + 2·i`,
    /// where `i` is the entry's position in that list (decompiled `FUN_0048d810`), not the
    /// firmware id: ids 1..=18 sit at positions 0..=17, Self-define (21) at 18 (`GaoshouIndex`)
    /// and Off (0) at 19. Effect 11 at offset 78 matches the app capture.
    fn slot(id: u8) -> Option<usize> {
        let i = match id {
            1..=18 => id as usize - 1,
            EFFECT_SELF_DEFINE => 18,
            EFFECT_OFF => 19,
            _ => return None,
        };
        Some(0x3A + 2 * i)
    }

    pub fn brightness(&self, id: u8) -> Option<u8> {
        Self::slot(id).map(|o| self.0[o])
    }

    pub fn speed(&self, id: u8) -> Option<u8> {
        Self::slot(id).map(|o| self.0[o + 1] >> 4)
    }

    /// Palette slot 0..6, or [`COLOURFUL`].
    pub fn colour(&self, id: u8) -> Option<u8> {
        Self::slot(id).map(|o| self.0[o + 1] & 0x0F)
    }

    pub fn set_brightness(&mut self, id: u8, v: u8) {
        if let Some(o) = Self::slot(id) {
            self.0[o] = v.min(BRIGHTNESS_MAX);
        }
    }

    pub fn set_speed(&mut self, id: u8, v: u8) {
        if let Some(o) = Self::slot(id) {
            self.0[o + 1] = (v.min(SPEED_MAX) << 4) | (self.0[o + 1] & 0x0F);
        }
    }

    pub fn set_colour(&mut self, id: u8, v: u8) {
        if let Some(o) = Self::slot(id) {
            self.0[o + 1] = (self.0[o + 1] & 0xF0) | v.min(COLOURFUL);
        }
    }

    /// Side light bar mode (offset 18; shown read-only: no captured write).
    pub fn side_bar(&self) -> u8 {
        self.0[18]
    }

    /// Offsets that differ from `other`.
    pub fn diff(&self, other: &LedBlock) -> Vec<usize> {
        (0..LED_LEN).filter(|&i| self.0[i] != other.0[i]).collect()
    }
}

// ---------------------------------------------------------------------------------------------
// Palette (0x0A / 0x8A): effect e uses bytes 21e .. 21e+20, 7 colours of R,G,B
// ---------------------------------------------------------------------------------------------

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Palette(pub [u8; PALETTE_LEN]);

impl Palette {
    pub fn from_bytes(b: &[u8]) -> Result<Self> {
        if b.len() < PALETTE_LEN {
            return Err(Error::Reply(format!("palette is {} bytes, expected {PALETTE_LEN}", b.len())));
        }
        let mut a = [0u8; PALETTE_LEN];
        a.copy_from_slice(&b[..PALETTE_LEN]);
        Ok(Self(a))
    }

    fn at(effect: u8, slot: usize) -> Option<usize> {
        let o = 21 * effect as usize + 3 * slot;
        (slot < PALETTE_SLOTS && o + 3 <= PALETTE_LEN).then_some(o)
    }

    pub fn get(&self, effect: u8, slot: usize) -> Option<Rgb> {
        Self::at(effect, slot).map(|o| Rgb::new(self.0[o], self.0[o + 1], self.0[o + 2]))
    }

    pub fn set(&mut self, effect: u8, slot: usize, c: Rgb) {
        if let Some(o) = Self::at(effect, slot) {
            self.0[o..o + 3].copy_from_slice(&[c.r, c.g, c.b]);
        }
    }

    pub fn colours(&self, effect: u8) -> Vec<Rgb> {
        (0..PALETTE_SLOTS).filter_map(|s| self.get(effect, s)).collect()
    }
}

// ---------------------------------------------------------------------------------------------
// Per-key colours (0x06 / 0x86): three planes of 126 bytes, R | G | B, indexed by LED slot
// ---------------------------------------------------------------------------------------------

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PerKey(pub [u8; PERKEY_LEN]);

impl Default for PerKey {
    fn default() -> Self {
        Self([0; PERKEY_LEN])
    }
}

impl PerKey {
    /// Accepts the 378-byte read reply or the app's 384-byte padded write payload.
    pub fn from_bytes(b: &[u8]) -> Result<Self> {
        if b.len() < PERKEY_LEN {
            return Err(Error::Reply(format!("per-key table is {} bytes, expected {PERKEY_LEN}", b.len())));
        }
        let mut a = [0u8; PERKEY_LEN];
        a.copy_from_slice(&b[..PERKEY_LEN]);
        Ok(Self(a))
    }

    pub fn get(&self, slot: usize) -> Rgb {
        if slot >= SLOTS {
            return Rgb::BLACK;
        }
        Rgb::new(self.0[slot], self.0[SLOTS + slot], self.0[2 * SLOTS + slot])
    }

    pub fn set(&mut self, slot: usize, c: Rgb) {
        if slot < SLOTS {
            self.0[slot] = c.r;
            self.0[SLOTS + slot] = c.g;
            self.0[2 * SLOTS + slot] = c.b;
        }
    }

    /// Payload exactly as the app sends it: 378 data bytes + 6 zero bytes.
    pub fn write_payload(&self) -> [u8; PERKEY_WRITE_LEN] {
        let mut p = [0u8; PERKEY_WRITE_LEN];
        p[..PERKEY_LEN].copy_from_slice(&self.0);
        p
    }
}

// ---------------------------------------------------------------------------------------------
// Live frame (0x08): 126 × interleaved R,G,B indexed by LED slot
// ---------------------------------------------------------------------------------------------

/// `colors[slot]`; missing slots are black.
pub fn live_payload(colors: &[Rgb]) -> [u8; LIVE_LEN] {
    let mut p = [0u8; LIVE_LEN];
    for (slot, c) in colors.iter().take(SLOTS).enumerate() {
        p[3 * slot..3 * slot + 3].copy_from_slice(&[c.r, c.g, c.b]);
    }
    p
}

pub fn decode_live(p: &[u8]) -> Vec<Rgb> {
    p.as_chunks::<3>().0.iter().take(SLOTS).map(|c| Rgb::new(c[0], c[1], c[2])).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn headers_match_the_official_app() {
        assert_eq!(header(cmd::LED_WRITE, 0, LED_LEN as u16), [0x06, 0x04, 0, 0, 1, 0, 0x80, 0x00]);
        assert_eq!(header(cmd::PALETTE_WRITE, 0, PALETTE_LEN as u16), [0x06, 0x0A, 0, 0, 1, 0, 0x00, 0x02]);
        assert_eq!(header(cmd::PERKEY_WRITE, 0, PERKEY_WRITE_LEN as u16), [0x06, 0x06, 0, 0, 1, 0, 0x80, 0x01]);
        assert_eq!(header(cmd::LIVE_WRITE, 0, LIVE_LEN as u16), [0x06, 0x08, 0, 0, 1, 0, 0x7A, 0x01]);
        assert_eq!(header(cmd::ID_READ, 1, ID_LEN), [0x06, 0x82, 1, 0, 1, 0, 0x06, 0x00]);
    }

    #[test]
    fn effect_table_matches_the_app_list() {
        let ids: Vec<u8> = EFFECTS.iter().map(|e| e.id).collect();
        assert_eq!(ids, [1, 2, 3, 4, 5, 7, 8, 10, 11, 12, 13, 15, 16, 17, 21, 0]);
    }

    #[test]
    fn speed_and_colour_share_a_byte() {
        let mut b = [0u8; LED_LEN];
        b[126] = 0x5A;
        b[127] = 0xA5;
        let mut blk = LedBlock::from_bytes(&b).unwrap();
        blk.set_speed(11, 3);
        blk.set_colour(11, 0);
        assert_eq!(blk.0[59 + 20], 0x30);
        blk.set_colour(11, COLOURFUL);
        assert_eq!(blk.speed(11), Some(3));
        assert_eq!(blk.colour(11), Some(7));
        blk.set_speed(11, 9);
        assert_eq!(blk.speed(11), Some(SPEED_MAX));
    }
}
