//! AULA F75 adapter.
//!
//! Protocol reference: the official AULA F75 v2.0 app's own USB traffic, captured on the owner's
//! board (firmware V11.0.0) on 2026-12-11, see `research/aula-f75.md`. Stage 2 uses only the
//! read-only identity query; configuration reads and writes arrive in Stage 3.

use ps_core::{
    feature, page, Adapter, Capabilities, Collection, Connection, DeviceInfo, DeviceKind, Error,
    Identity, ProbeContext, Result, Support,
};
use ps_hid::FeatureChannel;

pub const VID_WIRED: u16 = 0x258A;
pub const PID_WIRED: u16 = 0x010C;
pub const VID_WIRELESS: u16 = 0x3554;
pub const PID_RECEIVER: u16 = 0xFA09;
pub const PID_BT_LE: u16 = 0xFA07;
pub const PID_BT_CLASSIC: u16 = 0xFA08;

const REPORT_ID: u8 = 0x06;
const REPORT_LEN: usize = 520;
const HEADER: usize = 8;
/// Reply to the id query for the tri-mode F75 (`Dev\kb\1\KB.ini`, `Psd=3,0,0,0,0,cd`).
const TRI_MODE_ID: [u8; 6] = [0x03, 0x00, 0x00, 0x00, 0x00, 0xCD];
const OFFICIAL_APP: &str = "oemdrv.exe";

/// Wired commands this adapter may send in the current stage. Everything else is refused before it
/// reaches the transport. (Firmware-region reads 0x88/0x8B/0x8E/0x91 and reset 0x11 never appear.)
const ALLOWED: &[u8] = &[0x82];

/// Wired feature-report channel with the allow-list applied.
pub struct Wired {
    ch: FeatureChannel,
}

impl Wired {
    /// Opens the configuration collection among a device's collections: the vendor (0xFF00)
    /// collection whose descriptor declares feature report 6 with 519 data bytes.
    /// Exactly one such collection must exist, as in `tools/f75_backup.py`.
    pub fn open(collections: &[Collection]) -> Result<Self> {
        let mut found = Vec::new();
        for c in collections.iter().filter(|c| c.usage_page == 0xFF00) {
            let Ok(ch) = FeatureChannel::open(&c.path) else { continue };
            let Ok(desc) = ch.report_descriptor() else { continue };
            // 85 06 (report id 6) ... 96 07 02 (report count 519)
            if contains(&desc, &[0x85, 0x06]) && contains(&desc, &[0x96, 0x07, 0x02]) {
                found.push(ch);
            }
        }
        match found.len() {
            1 => Ok(Self { ch: found.pop().expect("one") }),
            n => Err(Error::Hid(format!("expected one configuration collection, found {n}"))),
        }
    }

    /// SET_FEATURE with the read request, then GET_FEATURE (the official app's read pattern).
    pub fn read(&self, cmd: u8, sub: u8, len: u16) -> Result<Vec<u8>> {
        if !ALLOWED.contains(&cmd) || cmd & 0x80 == 0 {
            return Err(Error::NotAllowed(cmd));
        }
        let mut pkt = [0u8; REPORT_LEN];
        pkt[..HEADER].copy_from_slice(&[REPORT_ID, cmd, sub, 0, 1, 0, len as u8, (len >> 8) as u8]);
        self.ch.set_feature(&pkt)?;
        std::thread::sleep(std::time::Duration::from_millis(30));
        let mut buf = [0u8; REPORT_LEN];
        buf[0] = REPORT_ID;
        let n = self.ch.get_feature(&mut buf)?;
        if n < HEADER || buf[0] != REPORT_ID || buf[1] != cmd || buf[2] != sub {
            return Err(Error::Reply(format!("0x{cmd:02X} reply did not echo the request")));
        }
        Ok(buf[HEADER..HEADER + len as usize].to_vec())
    }
}

fn contains(hay: &[u8], needle: &[u8]) -> bool {
    hay.windows(needle.len()).any(|w| w == needle)
}

/// bcdDevice 0x1100 → "V11.0.0", as the official app displays it.
fn firmware(release: u16) -> String {
    format!("V{:X}.{:X}.{:X}", release >> 8, (release >> 4) & 0xF, release & 0xF)
}

pub struct AulaF75;

impl Adapter for AulaF75 {
    fn id(&self) -> &'static str {
        "aula-f75"
    }

    fn claims(&self, vid: u16, pid: u16) -> bool {
        (vid, pid) == (VID_WIRED, PID_WIRED)
            || (vid == VID_WIRELESS && matches!(pid, PID_RECEIVER | PID_BT_LE | PID_BT_CLASSIC))
    }

    fn describe(&self, physical_id: &str, cols: &[Collection], ctx: &ProbeContext) -> DeviceInfo {
        let first = &cols[0];
        let connection = match (first.vid, first.pid) {
            (VID_WIRED, PID_WIRED) => Connection::Wired,
            (_, PID_RECEIVER) => Connection::Receiver,
            _ => Connection::Bluetooth,
        };
        let mut conflicts = Vec::new();
        if ctx.running(OFFICIAL_APP) {
            conflicts.push("AULA F75 app".to_string());
        }
        let identity = match connection {
            Connection::Wired if conflicts.is_empty() && ctx.allow_probe => probe(cols),
            Connection::Wired if !conflicts.is_empty() => Identity::Deferred(
                "The AULA F75 app is running and shares the keyboard's configuration channel. Quit it to let Peripheral Studio check the keyboard.".into(),
            ),
            Connection::Wired => Identity::Deferred("Identity check pending".into()),
            Connection::Receiver => Identity::IdsOnly(
                "2.4 GHz receiver recognised by its USB ids. Its protocol is documented by other projects but not yet verified here.".into(),
            ),
            Connection::Bluetooth => Identity::IdsOnly(
                "Bluetooth connection recognised by its ids. Configuration over Bluetooth is not verified.".into(),
            ),
        };
        DeviceInfo {
            id: physical_id.to_string(),
            adapter: Some(self.id().into()),
            name: match connection {
                Connection::Receiver => "AULA F75 (2.4 GHz)".into(),
                Connection::Bluetooth => "AULA F75 (Bluetooth)".into(),
                Connection::Wired => "AULA F75".into(),
            },
            vendor: "AULA".into(),
            kind: DeviceKind::Keyboard,
            connection,
            vid: first.vid,
            pid: first.pid,
            firmware: (connection == Connection::Wired).then(|| firmware(first.release)),
            identity,
            battery: None,
            interfaces: cols.len(),
            conflicts,
            capabilities: capabilities(connection),
        }
    }
}

fn probe(cols: &[Collection]) -> Identity {
    let wired = match Wired::open(cols) {
        Ok(w) => w,
        Err(e) => return Identity::Deferred(format!("Configuration channel unavailable: {e}")),
    };
    match wired.read(0x82, 0x01, 6) {
        Ok(id) if id == TRI_MODE_ID => Identity::Confirmed("Tri-mode AULA F75 (id 03 00 00 00 00 CD)".into()),
        Ok(id) => Identity::Mismatch(format!("Unexpected id {:02X?}: treated as unsupported, read-only", id)),
        Err(e) => Identity::Deferred(format!("Identity query failed: {e}")),
    }
}

/// Feature list per connection. Support classes reflect what Peripheral Studio does *today*.
pub fn capabilities(connection: Connection) -> Capabilities {
    use Support::*;
    let verified = Some("Protocol verified from the official app's USB traffic on this keyboard. Arrives in Stage 3.");
    let unverified = Some("Not yet verified on this connection. Connect the cable to configure.");
    let wired = connection == Connection::Wired;
    let pick = |s: Support| if wired { s } else { NotVerified };
    let note = |n: Option<&'static str>| if wired { n } else { unverified };
    Capabilities {
        pages: vec![
            page("customize", "CUSTOMIZE"),
            page("lighting", "LIGHTING"),
            page("performance", "PERFORMANCE"),
            page("power", "POWER"),
        ],
        features: vec![
            feature("keys.remap", "customize", "Key assignment (base layer)", pick(NotImplemented), note(verified)),
            feature("keys.fn_layer", "customize", "Fn layer", pick(NotImplemented), note(verified)),
            feature("keys.media", "customize", "Multimedia, mouse and shortcut assignments", pick(NotImplemented), note(verified)),
            feature("keys.macro", "customize", "Hardware macros", pick(NotImplemented), note(verified)),
            feature("keys.knob", "customize", "Rotary knob mode", pick(NotImplemented),
                note(Some("Stored in the keyboard (lighting block offset 26); set with Fn combinations. Arrives in Stage 3."))),
            feature("keys.win_lock", "customize", "Windows key lock", pick(NotImplemented), note(verified)),
            feature("lighting.effect", "lighting", "Hardware effects", pick(NotImplemented), note(verified)),
            feature("lighting.brightness", "lighting", "Brightness", pick(NotImplemented), note(verified)),
            feature("lighting.speed", "lighting", "Effect speed", pick(NotImplemented), note(verified)),
            feature("lighting.color", "lighting", "Effect colour and palette", pick(NotImplemented), note(verified)),
            feature("lighting.per_key", "lighting", "Per-key colours (saved to keyboard)", pick(NotImplemented), note(verified)),
            feature("lighting.live", "lighting", "Live effects (Studio, screen and audio reactive)", pick(NotImplemented),
                note(Some("Software-rendered frames at up to 21 fps over the cable. Arrives in Stages 4-5."))),
            feature("lighting.side_bar", "lighting", "Side light bar", pick(NotImplemented),
                note(Some("Stored in the keyboard (offset 18); the official app has no control for it. Arrives in Stage 3."))),
            feature("performance.debounce", "performance", "Debounce", pick(NotImplemented), note(verified)),
            feature("performance.tap", "performance", "Tap", pick(NotImplemented), note(verified)),
            feature("power.sleep", "power", "Sleep timer (wireless)", pick(NotImplemented), note(verified)),
            feature("power.battery", "power", "Battery level", NotVerified,
                Some("Battery is reported over the 2.4 GHz receiver by other projects; not verified here.")),
        ],
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn firmware_matches_official_app_display() {
        assert_eq!(firmware(0x1100), "V11.0.0");
    }

    #[test]
    fn writes_and_firmware_reads_are_refused() {
        for cmd in [0x04u8, 0x03, 0x11, 0x88, 0x8B, 0x8E, 0x91, 0x84] {
            assert!(!ALLOWED.contains(&cmd), "0x{cmd:02X} must not be allowed in Stage 2");
        }
    }

    #[test]
    fn every_feature_has_a_page_and_disabled_features_explain_why() {
        for conn in [Connection::Wired, Connection::Receiver, Connection::Bluetooth] {
            let caps = capabilities(conn);
            for f in &caps.features {
                assert!(caps.pages.iter().any(|p| p.id == f.page), "{} has no page", f.id);
                assert!(f.support.usable() || f.note.is_some(), "{} needs a note", f.id);
            }
        }
    }
}
