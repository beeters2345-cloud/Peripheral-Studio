//! Talking to a wired F75: allow-listed transactions, read-modify-write with read-back,
//! backup before the first write, and rate-limited live frames.
//!
//! The transport is a trait so the same logic runs against [`crate::sim::SimKeyboard`] in tests.

use std::path::{Path, PathBuf};
use std::sync::Mutex;
use std::time::{Duration, Instant};

use ps_core::{Error, Result, Rgb};
use sha2::{Digest, Sha256};

use crate::protocol::{self as p, cmd, LedBlock, Palette, PerKey};

/// Feature-report transport.
pub trait FeatureIo: Send {
    fn set_feature(&mut self, report: &[u8]) -> Result<()>;
    /// `buf[0]` holds the report id on entry.
    fn get_feature(&mut self, buf: &mut [u8]) -> Result<usize>;
}

impl FeatureIo for ps_hid::FeatureChannel {
    fn set_feature(&mut self, report: &[u8]) -> Result<()> {
        ps_hid::FeatureChannel::set_feature(self, report)
    }
    fn get_feature(&mut self, buf: &mut [u8]) -> Result<usize> {
        ps_hid::FeatureChannel::get_feature(self, buf)
    }
}

impl FeatureIo for Box<dyn FeatureIo> {
    fn set_feature(&mut self, report: &[u8]) -> Result<()> {
        (**self).set_feature(report)
    }
    fn get_feature(&mut self, buf: &mut [u8]) -> Result<usize> {
        (**self).get_feature(buf)
    }
}

/// Serialises transactions on the configuration channel across the whole process (discovery's
/// identity probe and the lighting service share it; an interleaved SET/GET pair would break).
pub static BUS: Mutex<()> = Mutex::new(());

/// Read commands this crate may send. Firmware-region reads (0x88/0x8B/0x8E/0x91) never appear.
pub const READ_ALLOW: &[u8] = &[cmd::ID_READ, cmd::KEYMAP_READ, cmd::LED_READ, cmd::PERKEY_READ, cmd::PALETTE_READ];
/// Write commands this crate may send: lighting only. Keymap (0x03), macros (0x05) and reset
/// (0x11) are not here.
pub const WRITE_ALLOW: &[u8] = &[cmd::LED_WRITE, cmd::PERKEY_WRITE, cmd::PALETTE_WRITE, cmd::LIVE_WRITE];

#[derive(Debug, Clone, Copy)]
pub struct Timing {
    /// Between a read request and its GET_FEATURE (app: 20 ms; our backup tool: 30 ms).
    pub read_delay: Duration,
    /// After a persistent write (our restore tool: 100 ms).
    pub write_settle: Duration,
    /// Before reading a persistent write back (our restore tool: 150 ms).
    pub verify_delay: Duration,
    pub live_gap: Duration,
}

impl Default for Timing {
    fn default() -> Self {
        Self {
            read_delay: Duration::from_millis(30),
            write_settle: Duration::from_millis(100),
            verify_delay: Duration::from_millis(150),
            live_gap: Duration::from_millis(p::MIN_LIVE_GAP_MS),
        }
    }
}

impl Timing {
    /// No waits, for the simulator.
    pub fn instant() -> Self {
        Self { read_delay: Duration::ZERO, write_settle: Duration::ZERO, verify_delay: Duration::ZERO, ..Self::default() }
    }
}

/// A wired F75 whose identity has been verified. Only [`F75::open_verified`] creates one, so every
/// write path below is reachable only after the identity check passed.
pub struct F75<IO: FeatureIo> {
    io: IO,
    timing: Timing,
    backup_dir: Option<PathBuf>,
    last_live: Option<Instant>,
    last_write: Option<Instant>,
}

/// The read-only `0x82` identity query on its own (no lighting-block read, no write). Used to
/// name AULA keyboards that share the F75's USB ids but are not F75s.
pub fn read_identity<IO: FeatureIo>(io: IO, timing: Timing) -> Result<Vec<u8>> {
    let mut dev = F75 { io, timing, backup_dir: None, last_live: None, last_write: None };
    dev.read(cmd::ID_READ, 1, p::ID_LEN)
}

/// The model id in an identity reply (bytes 4–5): 0x00CD for the F75.
pub fn model_id(id: &[u8]) -> Option<u16> {
    Some(u16::from_be_bytes([*id.get(4)?, *id.get(5)?]))
}

impl<IO: FeatureIo> F75<IO> {
    /// Runs the identity check: `0x82` must answer the tri-mode id and the lighting block must end
    /// in `5A A5` (research/aula-f75.md). Anything else is refused before any write is possible.
    pub fn open_verified(io: IO, timing: Timing) -> Result<Self> {
        let mut dev = Self { io, timing, backup_dir: None, last_live: None, last_write: None };
        let id = dev.read(cmd::ID_READ, 1, p::ID_LEN)?;
        if id != p::TRI_MODE_ID {
            return Err(Error::Reply(format!("device id {id:02X?} is not the tri-mode F75")));
        }
        dev.read_led()?;
        Ok(dev)
    }

    fn read(&mut self, c: u8, sub: u8, len: u16) -> Result<Vec<u8>> {
        if !READ_ALLOW.contains(&c) {
            return Err(Error::NotAllowed(c));
        }
        let _bus = BUS.lock().map_err(|_| Error::Hid("bus lock poisoned".into()))?;
        self.io.set_feature(&p::packet(c, sub, len, &[]))?;
        sleep(self.timing.read_delay);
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
        if !WRITE_ALLOW.contains(&c) {
            return Err(Error::NotAllowed(c));
        }
        let _bus = BUS.lock().map_err(|_| Error::Hid("bus lock poisoned".into()))?;
        self.io.set_feature(&p::packet(c, 0, len, payload))?;
        self.last_write = Some(Instant::now());
        Ok(())
    }

    pub fn read_led(&mut self) -> Result<LedBlock> {
        LedBlock::from_bytes(&self.read(cmd::LED_READ, 0, p::LED_LEN as u16)?)
    }

    pub fn read_palette(&mut self) -> Result<Palette> {
        Palette::from_bytes(&self.read(cmd::PALETTE_READ, 0, p::PALETTE_LEN as u16)?)
    }

    pub fn read_per_key(&mut self) -> Result<PerKey> {
        PerKey::from_bytes(&self.read(cmd::PERKEY_READ, 0, p::PERKEY_LEN as u16)?)
    }

    pub fn read_keymap(&mut self, layer: u8) -> Result<Vec<u8>> {
        if layer > 3 {
            return Err(Error::Reply(format!("no keymap layer {layer}")));
        }
        self.read(cmd::KEYMAP_READ, layer, p::KEYMAP_LEN as u16)
    }

    /// Reads every persistent table twice and writes them to a new folder under `root`, in the
    /// same format as `tools/f75_backup.py`, so `tools/f75_restore.py` can restore it.
    pub fn backup(&mut self, root: &Path) -> Result<PathBuf> {
        let mut blocks: Vec<(String, Vec<u8>)> = Vec::new();
        for pass in 0..2 {
            let mut b = vec![("led_block".to_string(), self.read_led()?.0.to_vec())];
            for layer in 0..4 {
                b.push((format!("keymap_layer{layer}"), self.read_keymap(layer)?));
            }
            b.push(("palette".into(), self.read_palette()?.0.to_vec()));
            b.push(("perkey_colors".into(), self.read_per_key()?.0.to_vec()));
            if pass == 0 {
                blocks = b;
            } else if b != blocks {
                return Err(Error::Reply("reads were not stable; no backup written".into()));
            }
        }
        let stamp = timestamp();
        let dir = root.join(format!("f75-{stamp}"));
        std::fs::create_dir_all(&dir).map_err(io_err)?;
        let mut files = serde_json::Map::new();
        for (name, data) in &blocks {
            std::fs::write(dir.join(format!("{name}.bin")), data).map_err(io_err)?;
            let hash = Sha256::digest(data);
            files.insert(format!("{name}.bin"), serde_json::json!({ "bytes": data.len(), "sha256": hex(&hash) }));
        }
        let manifest = serde_json::json!({
            "device": "258A:010C",
            "device_id": hex(&p::TRI_MODE_ID),
            "created": stamp,
            "tool": "peripheral-studio (aula-f75 crate)",
            "files": files,
        });
        std::fs::write(dir.join("manifest.json"), serde_json::to_vec_pretty(&manifest).expect("json")).map_err(io_err)?;
        self.backup_dir = Some(dir.clone());
        Ok(dir)
    }

    /// Folder of the backup taken by this connection, if any.
    pub fn backup_dir(&self) -> Option<&Path> {
        self.backup_dir.as_deref()
    }

    fn require_backup(&self) -> Result<()> {
        if self.backup_dir.is_none() {
            return Err(Error::Reply("no backup taken on this connection: persistent writes refused".into()));
        }
        Ok(())
    }

    /// Read-modify-write of the lighting block: reads the keyboard's copy, applies `edit`, refuses
    /// changes outside the lighting offsets, writes, and verifies by reading back.
    /// Returns the block now on the keyboard.
    pub fn update_led(&mut self, edit: impl FnOnce(&mut LedBlock)) -> Result<LedBlock> {
        self.require_backup()?;
        let current = self.read_led()?;
        let mut next = current.clone();
        edit(&mut next);
        if let Some(i) = next.diff(&current).into_iter().find(|&i| !p::is_lighting_offset(i)) {
            return Err(Error::Reply(format!("refusing to change lighting block offset {i} (not a lighting setting)")));
        }
        if next == current {
            return Ok(current);
        }
        self.write(cmd::LED_WRITE, p::LED_LEN as u16, &next.0)?;
        sleep(self.timing.write_settle);
        sleep(self.timing.verify_delay);
        let back = self.read_led()?;
        if back != next {
            return Err(Error::Reply(format!("lighting block read-back differs at offsets {:?}", back.diff(&next))));
        }
        Ok(back)
    }

    pub fn write_palette(&mut self, palette: &Palette) -> Result<()> {
        self.require_backup()?;
        self.write(cmd::PALETTE_WRITE, p::PALETTE_LEN as u16, &palette.0)?;
        sleep(self.timing.write_settle);
        sleep(self.timing.verify_delay);
        if &self.read_palette()? != palette {
            return Err(Error::Reply("palette read-back differs".into()));
        }
        Ok(())
    }

    /// Persistent per-key colours. Only on an explicit Save, never for animation.
    pub fn write_per_key(&mut self, colors: &PerKey) -> Result<()> {
        self.require_backup()?;
        self.write(cmd::PERKEY_WRITE, p::PERKEY_WRITE_LEN as u16, &colors.write_payload())?;
        sleep(self.timing.write_settle);
        sleep(self.timing.verify_delay);
        if &self.read_per_key()? != colors {
            return Err(Error::Reply("per-key read-back differs".into()));
        }
        Ok(())
    }

    /// Puts the board in per-key mode (as the app's Self-define Save does) so live frames show.
    /// Returns the previous block so the caller can restore the effect when streaming stops.
    pub fn enter_live_mode(&mut self) -> Result<LedBlock> {
        let before = self.read_led()?;
        if before.effect() != p::EFFECT_SELF_DEFINE {
            self.update_led(|b| b.set_effect(p::EFFECT_SELF_DEFINE))?;
        }
        self.last_live = None;
        Ok(before)
    }

    /// Restores the effect selection saved by [`F75::enter_live_mode`].
    pub fn leave_live_mode(&mut self, before: &LedBlock) -> Result<()> {
        let (flag, id) = (before.0[9], before.0[10]);
        self.update_led(|b| {
            b.0[9] = flag;
            b.0[10] = id;
        })?;
        self.last_live = None;
        Ok(())
    }

    /// Sends one live frame (`colors[slot]`), never sooner than the verified minimum gap after the
    /// previous write. Every frame is sent, including repeats: the firmware shows live frames only
    /// while they keep arriving (see [`p::LIVE_REPEATS_UNCHANGED`]).
    pub fn stream(&mut self, colors: &[Rgb]) -> Result<()> {
        let payload = p::live_payload(colors);
        if let Some(t) = self.last_write {
            let since = t.elapsed();
            if since < self.timing.live_gap {
                sleep(self.timing.live_gap - since);
            }
        }
        self.write(cmd::LIVE_WRITE, p::LIVE_LEN as u16, &payload)?;
        self.last_live = Some(Instant::now());
        Ok(())
    }

    /// When the last live frame went out, if any.
    pub fn last_frame_at(&self) -> Option<Instant> {
        self.last_live
    }

    pub fn into_io(self) -> IO {
        self.io
    }
}

fn sleep(d: Duration) {
    if !d.is_zero() {
        std::thread::sleep(d);
    }
}

fn io_err(e: std::io::Error) -> Error {
    Error::Hid(format!("backup: {e}"))
}

fn hex(b: &[u8]) -> String {
    b.iter().map(|x| format!("{x:02x}")).collect()
}

/// Local time is not needed: a UTC stamp keeps folders unique and sortable.
fn timestamp() -> String {
    let secs = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_secs()).unwrap_or(0);
    let (days, rem) = (secs / 86_400, secs % 86_400);
    let (y, m, d) = civil_from_days(days as i64);
    format!("{y:04}{m:02}{d:02}-{:02}{:02}{:02}Z", rem / 3600, rem / 60 % 60, rem % 60)
}

/// Howard Hinnant's days-to-civil algorithm.
fn civil_from_days(z: i64) -> (i64, u32, u32) {
    let z = z + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z.rem_euclid(146_097);
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let y = yoe + era * 400;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = (doy - (153 * mp + 2) / 5 + 1) as u32;
    let m = if mp < 10 { mp + 3 } else { mp - 9 } as u32;
    (if m <= 2 { y + 1 } else { y }, m, d)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn civil_date() {
        assert_eq!(civil_from_days(0), (1970, 1, 1));
        assert_eq!(civil_from_days(20_819), (2027, 1, 1));
    }

    #[test]
    fn model_id_reads_bytes_four_and_five() {
        // The F75's own identity (captured) is model 0x00CD, which the database maps to the F75.
        assert_eq!(model_id(&crate::protocol::TRI_MODE_ID), Some(0x00CD));
        assert_eq!(ps_devices::by_model_id(0x00CD).map(|d| d.id.as_str()), Some("aula-f75"));
        // A sibling on the same USB ids (the F87 Pro, 0x010B) is recognised by its model id and
        // driven by live frames only, never by this full F75 driver.
        let f87 = [0x03, 0x00, 0x00, 0x00, 0x01, 0x0B];
        let d = ps_devices::by_model_id(model_id(&f87).unwrap()).expect("F87 Pro is in the database");
        assert_eq!(d.id, "aula-f87-pro");
        assert!(crate::is_live_model(&d.id));
        assert!(matches!(d.protocol, ps_devices::Protocol::AulaLive));
        // A short reply is not a model id.
        assert_eq!(model_id(&[0x03, 0x00]), None);
    }
}
