//! Simulated wired F75 for tests and hardware-free development.
//!
//! It answers the read commands from in-memory tables and applies writes the way the captures
//! show the real board does (read-back returns what was written). It is a model of observed
//! behaviour, not of the firmware: passing tests here does not replace a hardware test.

use std::time::Instant;

use ps_core::{Error, Result};

use crate::device::FeatureIo;
use crate::protocol::{self as p, cmd};

#[derive(Debug, Clone)]
pub struct SimKeyboard {
    pub id: [u8; 6],
    pub led: [u8; p::LED_LEN],
    pub keymaps: [[u8; p::KEYMAP_LEN]; 4],
    pub palette: [u8; p::PALETTE_LEN],
    pub perkey: [u8; p::PERKEY_LEN],
    /// Every SET_FEATURE received: (time, command byte, length field).
    pub log: Vec<(Instant, u8, u16)>,
    /// Live frames received, decoded payloads.
    pub live: Vec<(Instant, [u8; p::LIVE_LEN])>,
    pending: Option<[u8; p::REPORT_LEN]>,
    last: Option<[u8; p::REPORT_LEN]>,
}

impl SimKeyboard {
    /// A board holding the given tables. Keymaps are filled with the signature only.
    pub fn new(led: &[u8], palette: &[u8], perkey: &[u8]) -> Self {
        let mut s = Self {
            id: p::TRI_MODE_ID,
            led: [0; p::LED_LEN],
            keymaps: [[0; p::KEYMAP_LEN]; 4],
            palette: [0; p::PALETTE_LEN],
            perkey: [0; p::PERKEY_LEN],
            log: Vec::new(),
            live: Vec::new(),
            pending: None,
            last: None,
        };
        s.led.copy_from_slice(&led[..p::LED_LEN]);
        s.palette.copy_from_slice(&palette[..p::PALETTE_LEN]);
        s.perkey.copy_from_slice(&perkey[..p::PERKEY_LEN]);
        for k in &mut s.keymaps {
            k[p::KEYMAP_LEN - 2..].copy_from_slice(&p::SIGNATURE);
        }
        s
    }

    /// A board with blank tables that answers the identity query with `id` (another AULA model).
    pub fn with_identity(id: [u8; 6]) -> Self {
        let mut s = Self::new(&[0; p::LED_LEN], &[0; p::PALETTE_LEN], &[0; p::PERKEY_LEN]);
        s.id = id;
        s
    }

    /// The command byte of every report received, in order.
    pub fn sent_commands(&self) -> Vec<u8> {
        self.log.iter().map(|(_, c, _)| *c).collect()
    }

    /// The last live frame, decoded.
    pub fn last_live(&self) -> Option<Vec<ps_core::Rgb>> {
        self.live.last().map(|(_, f)| p::decode_live(f))
    }

    /// The last report received, as sent.
    pub fn last_report(&self) -> Option<&[u8; p::REPORT_LEN]> {
        self.last.as_ref()
    }

    pub fn writes(&self, c: u8) -> usize {
        self.log.iter().filter(|(_, x, _)| *x == c).count()
    }
}

impl FeatureIo for SimKeyboard {
    fn set_feature(&mut self, r: &[u8]) -> Result<()> {
        if r.len() != p::REPORT_LEN || r[0] != p::REPORT_ID {
            return Err(Error::Hid("sim: malformed report".into()));
        }
        let (c, sub) = (r[1], r[2]);
        let len = u16::from_le_bytes([r[6], r[7]]);
        let now = Instant::now();
        self.log.push((now, c, len));
        let mut copy = [0u8; p::REPORT_LEN];
        copy.copy_from_slice(r);
        self.last = Some(copy);
        let body = &r[p::HEADER_LEN..];
        let reply = |data: &[u8]| {
            let mut out = [0u8; p::REPORT_LEN];
            out[..p::HEADER_LEN].copy_from_slice(&r[..p::HEADER_LEN]);
            out[p::HEADER_LEN..p::HEADER_LEN + data.len()].copy_from_slice(data);
            out
        };
        match c {
            cmd::ID_READ => self.pending = Some(reply(&self.id)),
            cmd::LED_READ => self.pending = Some(reply(&self.led)),
            cmd::PALETTE_READ => self.pending = Some(reply(&self.palette)),
            cmd::PERKEY_READ => self.pending = Some(reply(&self.perkey)),
            cmd::KEYMAP_READ if sub < 4 => self.pending = Some(reply(&self.keymaps[sub as usize])),
            cmd::LED_WRITE => self.led.copy_from_slice(&body[..p::LED_LEN]),
            cmd::PALETTE_WRITE => self.palette.copy_from_slice(&body[..p::PALETTE_LEN]),
            cmd::PERKEY_WRITE => self.perkey.copy_from_slice(&body[..p::PERKEY_LEN]),
            cmd::LIVE_WRITE => {
                let mut f = [0u8; p::LIVE_LEN];
                f.copy_from_slice(&body[..p::LIVE_LEN]);
                self.live.push((now, f));
            }
            other => return Err(Error::Hid(format!("sim: command 0x{other:02X} not modelled"))),
        }
        Ok(())
    }

    fn get_feature(&mut self, buf: &mut [u8]) -> Result<usize> {
        let r = self.pending.take().ok_or_else(|| Error::Hid("sim: GET without a read request".into()))?;
        let n = buf.len().min(p::REPORT_LEN);
        buf[..n].copy_from_slice(&r[..n]);
        Ok(n)
    }
}
