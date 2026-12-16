//! Keyboard backlight control: four levels (Off, Low, Medium, High), written with rate limiting,
//! deduplication and read-back of changes made with the Fn keys.
//!
//! The hardware has exactly four levels (Linux `asus-wmi` reports `max_brightness = 3` for this
//! device; G-Helper names them Off/Low/Mid/Max). There is no finer control, and Peripheral Studio
//! never simulates more levels by switching quickly between them.

use std::time::{Duration, Instant};

use ps_core::{Error, Result};

use crate::acpi::{self, Acpi, PRESENCE, TUF_KB_BRIGHTNESS};

pub const LEVELS: u8 = 4;
pub const LEVEL_NAMES: [&str; 4] = ["Off", "Low", "Medium", "High"];

/// Minimum time between two level writes: animated effects change the backlight at most ten times
/// a second; static settings write once. Measured on the FA401WV: a write takes about 1 ms and the
/// keyboard read back every level correctly with writes 50 ms apart, so 100 ms keeps a 2x margin.
pub const MIN_WRITE_INTERVAL: Duration = Duration::from_millis(100);

pub struct Backlight<A: Acpi> {
    acpi: A,
    min_interval: Duration,
    /// Last level written by us.
    written: Option<u8>,
    last_write: Option<Instant>,
    /// Level found before our first write (restored when Peripheral Studio stops).
    initial: Option<u8>,
    /// Lighting mode set by us this session (`None`: not set yet, so unknown).
    mode: Option<(acpi::Mode, acpi::Speed)>,
    pub writes: u64,
}

/// Result of [`Backlight::set_level`].
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SetResult {
    Written,
    /// Already at this level: nothing sent.
    Unchanged,
    /// Too soon after the last write: try again later.
    TooSoon,
}

impl<A: Acpi> Backlight<A> {
    pub fn new(acpi: A) -> Self {
        Self::with_interval(acpi, MIN_WRITE_INTERVAL)
    }

    pub fn with_interval(acpi: A, min_interval: Duration) -> Self {
        Self { acpi, min_interval, written: None, last_write: None, initial: None, mode: None, writes: 0 }
    }

    /// Puts the keyboard in `mode` (temporary, see [`acpi::set_mode`]) unless this session already
    /// did. The first call always writes, since a mode left by other software cannot be read.
    pub fn ensure_mode(&mut self, mode: acpi::Mode, speed: acpi::Speed) -> Result<bool> {
        if self.mode == Some((mode, speed)) {
            return Ok(false);
        }
        match acpi::set_mode(&mut self.acpi, mode, speed)? {
            1 => {
                self.mode = Some((mode, speed));
                self.writes += 1;
                Ok(true)
            }
            r => Err(Error::Reply(format!("the keyboard refused lighting mode {mode:?} (reply {r})"))),
        }
    }

    pub fn into_inner(self) -> A {
        self.acpi
    }

    /// Read-only check: the backlight device must report itself present. Returns the level.
    pub fn probe(&mut self) -> Result<u8> {
        let v = acpi::device_get(&mut self.acpi, TUF_KB_BRIGHTNESS)?;
        if v & PRESENCE == 0 {
            return Err(Error::Reply(format!("the keyboard backlight device is not present (status {v:#010X})")));
        }
        let level = (v & 0x7F) as u8;
        if level >= LEVELS {
            return Err(Error::Reply(format!("unexpected backlight level {level} (status {v:#010X})")));
        }
        if self.initial.is_none() {
            self.initial = Some(level);
        }
        Ok(level)
    }

    /// Current level as the firmware reports it (follows the Fn brightness keys).
    pub fn read_level(&mut self) -> Result<u8> {
        self.probe()
    }

    /// Sets the level (0..=3) unless it is already set or a write happened too recently.
    pub fn set_level(&mut self, level: u8) -> Result<SetResult> {
        let level = level.min(LEVELS - 1);
        if self.written == Some(level) {
            return Ok(SetResult::Unchanged);
        }
        if let Some(at) = self.last_write
            && at.elapsed() < self.min_interval
        {
            return Ok(SetResult::TooSoon);
        }
        if self.initial.is_none() {
            // Remember what to restore; a failed read does not block the write.
            let _ = self.probe();
        }
        acpi::device_set(&mut self.acpi, TUF_KB_BRIGHTNESS, 0x80 | u32::from(level & 0x7F))?;
        self.last_write = Some(Instant::now());
        // The driver accepting the call is not proof: read the level back (verified on the
        // FA401WV: DSTS reports the level just written).
        let now = (acpi::device_get(&mut self.acpi, TUF_KB_BRIGHTNESS)? & 0x7F) as u8;
        if now != level {
            return Err(Error::Reply(format!("wrote level {level}, but the keyboard reports level {now}")));
        }
        self.written = Some(level);
        self.writes += 1;
        Ok(SetResult::Written)
    }

    /// Adopts a level changed outside Peripheral Studio (Fn keys) without writing it back.
    pub fn adopt(&mut self, level: u8) {
        self.written = Some(level.min(LEVELS - 1));
    }

    pub fn written(&self) -> Option<u8> {
        self.written
    }

    /// Puts back the level found before the first write.
    pub fn restore(&mut self) -> Result<()> {
        if let Some(l) = self.initial {
            self.last_write = None;
            self.set_level(l)?;
        }
        Ok(())
    }
}

/// Maps a requested brightness (0..=1) to a level with hysteresis, so values near a step boundary
/// (screen-driven effects) do not toggle between two levels.
///
/// * Exactly 0 is Off; anything above 0 is at least Low (only a black screen switches it off).
/// * Otherwise the nearest of Low, Medium, High (boundaries at 50 % and 83 %).
/// * Hysteresis: a level changes only once the value is clearly past the boundary.
/// * Dwell: a step to a neighbouring level waits until the current one has been shown for the
///   dwell time, so a value wandering around a boundary cannot make the backlight oscillate.
///   Jumps of two or more levels and switching off are followed at once.
#[derive(Debug, Clone)]
pub struct Quantizer {
    current: Option<u8>,
    hysteresis: f32,
    dwell: f32,
    since: f32,
}

impl Default for Quantizer {
    fn default() -> Self {
        Self { current: None, hysteresis: Self::HYSTERESIS, dwell: 0.0, since: 0.0 }
    }
}

impl Quantizer {
    /// Default half-width of the dead band around each boundary, in brightness units.
    pub const HYSTERESIS: f32 = 0.06;

    /// Dead band (0..=0.15) and dwell time in seconds (0..=2).
    pub fn configure(&mut self, hysteresis: f32, dwell: f32) {
        self.hysteresis = if hysteresis.is_finite() { hysteresis.clamp(0.0, 0.15) } else { Self::HYSTERESIS };
        self.dwell = if dwell.is_finite() { dwell.clamp(0.0, 2.0) } else { 0.0 };
    }

    /// The level shown last (`None` before the first value).
    pub fn current(&self) -> Option<u8> {
        self.current
    }

    /// Level for `v` without a dwell time.
    pub fn level(&mut self, v: f32) -> u8 {
        let dwell = std::mem::replace(&mut self.dwell, 0.0);
        let l = self.level_at(v, 0.0);
        self.dwell = dwell;
        l
    }

    /// Level for `v` at time `t` (seconds, monotonic).
    pub fn level_at(&mut self, v: f32, t: f32) -> u8 {
        let v = if v.is_finite() { v.clamp(0.0, 1.0) } else { 0.0 };
        let max = f32::from(LEVELS - 1);
        // Exactly 0 is off; anything visible is at least Low.
        let raw = if v <= 0.0 { 0 } else { ((v * max).round() as u8).clamp(1, LEVELS - 1) };
        let mut next = match self.current {
            Some(c) if c != raw && raw != 0 && c != 0 => {
                // Move only once the value is clearly past the boundary between the two levels.
                let boundary = (f32::from(c.min(raw)) + 0.5) / max;
                if (v - boundary).abs() > self.hysteresis { raw } else { c }
            }
            _ => raw,
        };
        if let Some(c) = self.current
            && next != c
            && next != 0
            && c != 0
            && next.abs_diff(c) == 1
            && self.dwell > 0.0
            && t - self.since < self.dwell
        {
            next = c;
        }
        if self.current != Some(next) {
            self.since = t;
        }
        self.current = Some(next);
        next
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::sim::SimAcpi;

    #[test]
    fn writes_use_the_g_helper_encoding_and_are_deduplicated() {
        let mut b = Backlight::with_interval(SimAcpi::new(1), Duration::ZERO);
        assert_eq!(b.probe().unwrap(), 1);
        assert_eq!(b.set_level(3).unwrap(), SetResult::Written);
        assert_eq!(b.set_level(3).unwrap(), SetResult::Unchanged);
        assert_eq!(b.set_level(9).unwrap(), SetResult::Unchanged, "clamped to High");
        let sim = b.into_inner();
        assert_eq!(sim.level, 3);
        assert_eq!(sim.sets, vec![0x83]);
    }

    #[test]
    fn writes_are_rate_limited() {
        let mut b = Backlight::with_interval(SimAcpi::new(0), Duration::from_secs(10));
        assert_eq!(b.set_level(1).unwrap(), SetResult::Written);
        assert_eq!(b.set_level(2).unwrap(), SetResult::TooSoon);
        assert_eq!(b.into_inner().sets.len(), 1);
    }

    #[test]
    fn restore_puts_back_the_initial_level() {
        let mut b = Backlight::with_interval(SimAcpi::new(2), Duration::ZERO);
        b.set_level(0).unwrap();
        b.restore().unwrap();
        assert_eq!(b.into_inner().level, 2);
    }

    #[test]
    fn absent_device_is_refused() {
        let mut sim = SimAcpi::new(1);
        sim.present = false;
        let mut b = Backlight::new(sim);
        assert!(b.probe().is_err());
    }

    #[test]
    fn fn_key_changes_are_seen_and_adopted() {
        let mut b = Backlight::with_interval(SimAcpi::new(1), Duration::ZERO);
        b.set_level(1).unwrap();
        // The owner presses Fn+F3: the firmware raises the level itself.
        let mut sim = b.into_inner();
        sim.level = 2;
        let mut b = Backlight::with_interval(sim, Duration::ZERO);
        assert_eq!(b.read_level().unwrap(), 2);
        b.adopt(2);
        assert_eq!(b.set_level(2).unwrap(), SetResult::Unchanged, "no write fighting the Fn key");
    }

    #[test]
    fn quantizer_steps_and_hysteresis() {
        let mut q = Quantizer::default();
        assert_eq!(q.level(0.0), 0);
        assert_eq!(q.level(0.05), 1, "anything visible is at least Low");
        assert_eq!(q.level(1.0), 3);
        let mut q = Quantizer::default();
        assert_eq!(q.level(0.30), 1);
        // Boundary Low/Medium is at 0.5: small wobble around it keeps Low.
        for v in [0.52, 0.48, 0.54, 0.47] {
            assert_eq!(q.level(v), 1, "{v}");
        }
        assert_eq!(q.level(0.62), 2);
        assert_eq!(q.level(0.55), 2);
        assert_eq!(q.level(0.40), 1);
        // 25 / 50 / 100 % white → Low / Medium / High.
        let mut q = Quantizer::default();
        assert_eq!((q.level(0.25), q.level(0.5).max(1), q.level(1.0)), (1, 1, 3));
        assert_eq!(Quantizer::default().level(0.5), 2);
        assert_eq!(Quantizer::default().level(f32::NAN), 0);
    }

    #[test]
    fn logical_brightness_maps_to_the_nearest_real_level() {
        // Black → Off; any lit amount → at least Low; then the nearest of the four levels.
        for (v, want) in [(0.0, 0), (0.1, 1), (0.25, 1), (0.5, 2), (0.75, 2), (0.9, 3), (1.0, 3)] {
            assert_eq!(Quantizer::default().level(v), want, "{v}");
        }
    }

    #[test]
    fn quantizer_dwell_prevents_oscillation() {
        let mut q = Quantizer::default();
        q.configure(0.02, 0.4);
        assert_eq!(q.level_at(0.30, 0.0), 1);
        // Wandering just across the Low/Medium boundary: held until the dwell time has passed.
        assert_eq!(q.level_at(0.56, 0.1), 1);
        assert_eq!(q.level_at(0.44, 0.2), 1);
        assert_eq!(q.level_at(0.56, 0.45), 2, "dwell over");
        assert_eq!(q.level_at(0.44, 0.5), 2, "held again after the change");
        // Big jumps and black are followed at once.
        assert_eq!(q.level_at(0.30, 0.6), 2, "one level down still waits");
        assert_eq!(q.level_at(0.0, 0.61), 0, "black: off at once");
        assert_eq!(q.level_at(1.0, 0.62), 3, "off to High at once");
        assert_eq!(q.level_at(0.2, 0.63), 1, "two levels down at once");
    }
}
