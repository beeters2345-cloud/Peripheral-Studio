//! Live-only control of AULA keyboards that share the F75's report-6 protocol (F87, F87 Pro, F99,
//! F99 Pro, F108, H108).
//!
//! These keyboards take the same live per-key frame as the F75 (`06 08 00 00 01 00 7A 01` + 126
//! interleaved R,G,B at slot = column·6 + row). Three independent projects drove it on hardware:
//! HowardJoness/aula-f87pro-rgb (F87 Pro, MIT), sainag7/aula-f65-mac (F65, MIT) and this
//! project's own F75 captures. The keyboard shows live frames while they keep arriving and
//! returns to its own stored effect about a second after they stop.
//!
//! What is *not* done here, on purpose: their stored lighting block is laid out differently from
//! the F75's (the official app finds the fields by a marker search and model-specific
//! arithmetic), so nothing writes it. The only write this type can send is the live frame
//! (`0x08`); the only read is the `0x82` identity query. Both are enforced by
//! [`LIVE_READ_ALLOW`] and [`LIVE_WRITE_ALLOW`].

use std::time::{Duration, Instant};

use ps_core::{Error, Result, Rgb};

use crate::device::{model_id, FeatureIo, Timing, BUS};
use crate::protocol::{self as p, cmd};

/// The one read a live-only keyboard gets: the identity query.
pub const LIVE_READ_ALLOW: &[u8] = &[cmd::ID_READ];
/// The one write a live-only keyboard gets: the live frame. No stored-settings command.
pub const LIVE_WRITE_ALLOW: &[u8] = &[cmd::LIVE_WRITE];

/// A keyboard whose model id was read back and matched the expected model.
pub struct LiveKeyboard<IO: FeatureIo> {
    io: IO,
    timing: Timing,
    model: u16,
    last_write: Option<Instant>,
}

impl<IO: FeatureIo> LiveKeyboard<IO> {
    /// Reads the identity (`0x82`) and accepts the keyboard only if its model id is one of
    /// `expected`. The F75 itself is refused: it has its own, fuller driver.
    pub fn open_verified(io: IO, timing: Timing, expected: &[u16]) -> Result<Self> {
        let mut k = Self { io, timing, model: 0, last_write: None };
        let id = k.read(cmd::ID_READ, 1, p::ID_LEN)?;
        let m = model_id(&id).ok_or_else(|| Error::Reply("short identity reply".into()))?;
        if id.first() != Some(&p::TRI_MODE_ID[0]) {
            return Err(Error::Reply(format!("identity {id:02X?} is not an AULA tri-mode keyboard")));
        }
        if m == 0x00CD || !expected.contains(&m) {
            return Err(Error::Reply(format!("model id {m:04X} is not the expected model")));
        }
        k.model = m;
        Ok(k)
    }

    pub fn model(&self) -> u16 {
        self.model
    }

    fn read(&mut self, c: u8, sub: u8, len: u16) -> Result<Vec<u8>> {
        if !LIVE_READ_ALLOW.contains(&c) {
            return Err(Error::NotAllowed(c));
        }
        let _bus = BUS.lock().map_err(|_| Error::Hid("bus lock poisoned".into()))?;
        self.io.set_feature(&p::packet(c, sub, len, &[]))?;
        if !self.timing.read_delay.is_zero() {
            std::thread::sleep(self.timing.read_delay);
        }
        let mut buf = [0u8; p::REPORT_LEN];
        buf[0] = p::REPORT_ID;
        let n = self.io.get_feature(&mut buf)?;
        if n < p::HEADER_LEN || buf[0] != p::REPORT_ID || buf[1] != c || buf[2] != sub {
            return Err(Error::Reply(format!("0x{c:02X}/{sub}: reply does not echo the request")));
        }
        let end = (p::HEADER_LEN + len as usize).min(n.max(p::HEADER_LEN));
        Ok(buf[p::HEADER_LEN..end].to_vec())
    }

    fn write(&mut self, c: u8, len: u16, payload: &[u8]) -> Result<()> {
        if !LIVE_WRITE_ALLOW.contains(&c) {
            return Err(Error::NotAllowed(c));
        }
        let _bus = BUS.lock().map_err(|_| Error::Hid("bus lock poisoned".into()))?;
        self.io.set_feature(&p::packet(c, 0, len, payload))?;
        self.last_write = Some(Instant::now());
        Ok(())
    }

    /// Sends one frame (`colors[slot]`), never sooner than the F75's verified minimum gap (46 ms)
    /// after the previous one. Repeats are sent too: the keyboard drops back to its own effect
    /// when frames stop.
    pub fn stream(&mut self, colors: &[Rgb]) -> Result<()> {
        if let Some(t) = self.last_write {
            let since = t.elapsed();
            if since < self.timing.live_gap {
                std::thread::sleep(self.timing.live_gap - since);
            }
        }
        let payload = p::live_payload(colors);
        self.write(cmd::LIVE_WRITE, p::LIVE_LEN as u16, &payload)
    }

    /// The verified pace for live frames.
    pub fn frame_interval() -> Duration {
        Duration::from_millis(p::MIN_LIVE_GAP_MS)
    }

    pub fn into_io(self) -> IO {
        self.io
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::sim::SimKeyboard;

    fn f87_pro_id() -> [u8; 6] {
        [0x03, 0x00, 0x00, 0x00, 0x01, 0x0B]
    }

    #[test]
    fn a_sibling_is_opened_by_its_model_id_and_only_gets_live_frames() {
        let sim = SimKeyboard::with_identity(f87_pro_id());
        let mut k = LiveKeyboard::open_verified(sim, Timing::instant(), &[0x010B, 0x00A9]).expect("F87 Pro");
        assert_eq!(k.model(), 0x010B);
        let mut colors = vec![Rgb::new(0, 0, 0); 126];
        colors[12] = Rgb::new(255, 0, 0); // F1 on the F87 Pro (column 2, row 0)
        k.stream(&colors).unwrap();
        let sim = k.into_io();
        // Only the identity read and one live frame went out: no stored-settings write.
        assert_eq!(sim.sent_commands(), vec![cmd::ID_READ, cmd::LIVE_WRITE]);
        let frame = sim.last_live().expect("a live frame");
        assert_eq!(frame[12], Rgb::new(255, 0, 0));
        assert!(frame.iter().enumerate().all(|(i, c)| i == 12 || *c == Rgb::new(0, 0, 0)));
        // The frame header is the one the F75 and the F87 Pro tools use.
        assert_eq!(&sim.last_report().unwrap()[..8], &[0x06, 0x08, 0, 0, 1, 0, 0x7A, 0x01]);
    }

    #[test]
    fn the_f75_and_unexpected_models_are_refused() {
        let f75 = SimKeyboard::with_identity(p::TRI_MODE_ID);
        assert!(LiveKeyboard::open_verified(f75, Timing::instant(), &[0x00CD]).is_err());
        let other = SimKeyboard::with_identity(f87_pro_id());
        assert!(LiveKeyboard::open_verified(other, Timing::instant(), &[0x0058]).is_err());
    }

    #[test]
    fn only_the_identity_read_and_the_live_frame_are_allowed() {
        assert_eq!(LIVE_READ_ALLOW, &[cmd::ID_READ]);
        assert_eq!(LIVE_WRITE_ALLOW, &[cmd::LIVE_WRITE]);
        let sim = SimKeyboard::with_identity(f87_pro_id());
        let mut k = LiveKeyboard::open_verified(sim, Timing::instant(), &[0x010B]).unwrap();
        for c in [cmd::LED_WRITE, cmd::PERKEY_WRITE, cmd::PALETTE_WRITE, 0x03, 0x05, 0x11] {
            assert!(matches!(k.write(c, 0, &[]), Err(Error::NotAllowed(_))), "0x{c:02X} must be refused");
        }
        for c in [cmd::LED_READ, cmd::KEYMAP_READ, 0x88] {
            assert!(matches!(k.read(c, 0, 0), Err(Error::NotAllowed(_))), "0x{c:02X} must be refused");
        }
    }
}
