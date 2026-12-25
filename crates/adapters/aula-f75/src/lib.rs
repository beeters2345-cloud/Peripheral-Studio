//! AULA F75 adapter.
//!
//! Protocol reference: the official AULA F75 v2.0 app's own USB traffic, captured on the owner's
//! board (firmware V11.0.0) on 2026-12-11, see `research/aula-f75.md`.
//!
//! * [`protocol`]: pure encoders/decoders, tested against the captured bytes.
//! * [`device`]: allow-listed I/O, read-modify-write with read-back, backup, live frames.
//! * [`layout`]: physical layout and LED slots.
//! * [`sim`]: a simulated board for tests.
//!
//! Stage 3 covers lighting only. Keymap and macro writes are not on the allow-list.

pub mod device;
pub mod layout;
pub mod lighting;
pub mod live;
pub mod protocol;
pub mod sim;

use ps_core::{
    feature, page, Adapter, Capabilities, Collection, Connection, DeviceInfo, DeviceKind, Error,
    Identity, ProbeContext, Result, Support,
};
use ps_hid::FeatureChannel;

pub use device::{F75, FeatureIo, Timing};

pub const VID_WIRED: u16 = 0x258A;
pub const PID_WIRED: u16 = 0x010C;
pub const VID_WIRELESS: u16 = 0x3554;
pub const PID_RECEIVER: u16 = 0xFA09;
pub const PID_BT_LE: u16 = 0xFA07;
pub const PID_BT_CLASSIC: u16 = 0xFA08;

pub const OFFICIAL_APP: &str = "oemdrv.exe";

/// Opens the configuration collection among a device's collections: the vendor (0xFF00)
/// collection whose descriptor declares feature report 6 with 519 data bytes. Exactly one must
/// exist, as in `tools/f75_backup.py`.
pub fn open_config_channel(collections: &[Collection]) -> Result<FeatureChannel> {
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
        1 => Ok(found.pop().expect("one")),
        n => Err(Error::Hid(format!("expected one configuration collection, found {n}"))),
    }
}

/// Opens and verifies a wired F75 from its collections.
/// Whether this definition is an AULA keyboard driven by live frames only (see [`live`]).
pub fn is_live_model(adapter: &str) -> bool {
    ps_devices::get(adapter).is_some_and(|d| matches!(d.protocol, ps_devices::Protocol::AulaLive) && d.soft_lighting())
}

/// Opens a live-only AULA keyboard after reading its model id back.
pub fn open_live(def: &ps_devices::Definition, collections: &[Collection]) -> Result<live::LiveKeyboard<FeatureChannel>> {
    if !is_live_model(&def.id) {
        return Err(Error::Unsupported(format!("{} is not a live-only AULA keyboard", def.model)));
    }
    let ids: Vec<u16> = def.model_ids.iter().filter_map(|m| u16::from_str_radix(m, 16).ok()).collect();
    live::LiveKeyboard::open_verified(open_config_channel(collections)?, Timing::default(), &ids)
}

/// A sibling recognised by its model id and driven by live frames only.
fn live_info(def: &ps_devices::Definition, model: u16, physical_id: &str, cols: &[Collection], ctx: &ProbeContext) -> DeviceInfo {
    let first = &cols[0];
    let mut conflicts = Vec::new();
    if ctx.running(OFFICIAL_APP) {
        conflicts.push("AULA keyboard app".to_string());
    }
    let mut i = ps_devices::detection_info(def, physical_id, first, cols.len(), Connection::Wired, Vec::new());
    i.identity = Identity::Confirmed(format!(
        "AULA {} (model id {model:04X} in the read-only identity reply). Live per-key lighting only: nothing is written to its stored settings.",
        def.model
    ));
    i.firmware = Some(firmware(first.release));
    i.capabilities = ps_devices::soft_capabilities(def);
    i.lighting = Some(ps_core::LightingModel::PerKeyRgb);
    i.conflicts = conflicts;
    i
}

pub fn open_wired(collections: &[Collection]) -> Result<F75<FeatureChannel>> {
    F75::open_verified(open_config_channel(collections)?, Timing::default())
}

/// [`open_wired`] behind the transport trait, for code that also runs against the simulator.
pub fn open_wired_boxed(collections: &[Collection]) -> Result<F75<Box<dyn device::FeatureIo>>> {
    F75::open_verified(Box::new(open_config_channel(collections)?), Timing::default())
}

fn contains(hay: &[u8], needle: &[u8]) -> bool {
    hay.windows(needle.len()).any(|w| w == needle)
}

/// bcdDevice 0x1100 → "V11.0.0", as the official app displays it.
fn firmware(release: u16) -> String {
    format!("V{:X}.{:X}.{:X}", release >> 8, (release >> 4) & 0xF, release & 0xF)
}

pub fn connection_of(vid: u16, pid: u16) -> Connection {
    match (vid, pid) {
        (VID_WIRED, PID_WIRED) => Connection::Wired,
        (_, PID_RECEIVER) => Connection::Receiver,
        _ => Connection::Bluetooth,
    }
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
        let info = self.describe_f75(physical_id, cols, ctx);
        let first = &cols[0];
        // Other AULA keyboards share these ids. Over the cable the identity reply names the model;
        // over the receiver or Bluetooth the owner picks it.
        let siblings: Vec<String> = ps_devices::lookup(first.vid, first.pid).iter().filter(|d| d.id != "aula-f75").map(|d| d.id.clone()).collect();
        if matches!(info.identity, Identity::Mismatch(_)) && info.connection == Connection::Wired {
            let sibling = open_config_channel(cols)
                .and_then(|io| device::read_identity(io, Timing::default()))
                .ok()
                .and_then(|id| device::model_id(&id))
                .and_then(|m| ps_devices::by_model_id(m).map(|d| (d, m)));
            if let Some((def, m)) = sibling.filter(|(d, _)| d.id != "aula-f75") {
                if is_live_model(&def.id) {
                    return live_info(def, m, physical_id, cols, ctx);
                }
                let mut i = ps_devices::detection_info(def, physical_id, first, cols.len(), Connection::Wired, Vec::new());
                i.identity = Identity::IdsOnly(format!(
                    "Recognised as the AULA {} by its model id ({m:04X}) in the read-only identity reply. {} Nothing is sent to it.",
                    def.model,
                    def.limitations.first().cloned().unwrap_or_default()
                ));
                return i;
            }
            return info;
        }
        if info.connection != Connection::Wired && !siblings.is_empty() {
            if let Some(def) = ctx.chosen(first.vid, first.pid).filter(|c| *c != "aula-f75").and_then(ps_devices::get) {
                let mut alts = vec!["aula-f75".to_string()];
                alts.extend(siblings.into_iter().filter(|s| *s != def.id));
                return ps_devices::detection_info(def, physical_id, first, cols.len(), info.connection, alts);
            }
            return DeviceInfo { alternatives: siblings, ..info };
        }
        info
    }
}

impl AulaF75 {
    fn describe_f75(&self, physical_id: &str, cols: &[Collection], ctx: &ProbeContext) -> DeviceInfo {
        let first = &cols[0];
        let connection = connection_of(first.vid, first.pid);
        let mut conflicts = Vec::new();
        if ctx.running(OFFICIAL_APP) {
            conflicts.push("AULA F75 app".to_string());
        }
        let identity = match connection {
            Connection::Wired if conflicts.is_empty() && ctx.allow_probe => match open_wired(cols) {
                Ok(_) => Identity::Confirmed("Tri-mode AULA F75 (id 03 00 00 00 00 CD, lighting block signed 5A A5)".into()),
                Err(Error::Reply(m)) => Identity::Mismatch(format!("{m}: treated as unsupported, read-only")),
                Err(e) => Identity::Deferred(format!("Identity check could not run: {e}")),
            },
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
            notices: Vec::new(),
            capabilities: capabilities(connection),
            layout: Some(layout::layout()),
            lighting: Some(ps_core::LightingModel::PerKeyRgb),
            definition: Some("aula-f75".into()),
            alternatives: Vec::new(),
            support: Default::default(),
            serial: None,
            twin: None,
            unit: None,
            physical: None,
            standby: Vec::new(),
        }
    }
}

/// Feature list per connection. Support classes reflect what Peripheral Studio does *today*.
pub fn capabilities(connection: Connection) -> Capabilities {
    use Support::*;
    let later = Some("Protocol verified from the official app's USB traffic on this keyboard. Not part of the lighting stage.");
    let untested = Some("Implemented from the official app's captured protocol; awaiting a test on your keyboard. Editing and preview work now.");
    let wireless = Some("Not yet verified on this connection. Connect the cable to configure.");
    let wired = connection == Connection::Wired;
    let pick = |s: Support| if wired { s } else { NotVerified };
    let note = |n: Option<&'static str>| if wired { n } else { wireless };
    Capabilities {
        pages: vec![
            page("customize", "CUSTOMIZE"),
            page("lighting", "LIGHTING"),
            page("studio", "CHROMA STUDIO"),
            page("performance", "PERFORMANCE"),
            page("power", "POWER"),
        ],
        features: vec![
            feature("keys.remap", "customize", "Key assignment (base layer)", pick(NotImplemented), note(later)),
            feature("keys.fn_layer", "customize", "Fn layer", pick(NotImplemented), note(later)),
            feature("keys.media", "customize", "Multimedia, mouse and shortcut assignments", pick(NotImplemented), note(later)),
            feature("keys.macro", "customize", "Hardware macros", pick(NotImplemented), note(later)),
            feature("keys.knob", "customize", "Rotary knob mode", pick(NotImplemented),
                note(Some("Stored in the keyboard (lighting block offset 26); set with Fn combinations. No captured write yet."))),
            feature("keys.win_lock", "customize", "Windows key lock", pick(NotImplemented), note(later)),
            feature("lighting.effect", "lighting", "Hardware effects", NotVerified, note(untested)),
            feature("lighting.brightness", "lighting", "Brightness", NotVerified, note(untested)),
            feature("lighting.speed", "lighting", "Effect speed", NotVerified, note(untested)),
            feature("lighting.direction", "lighting", "Effect direction", PhysicallyUnsupported,
                Some("None of the F75's built-in effects has a direction setting. Directional effects are available in Studio (software-rendered).")),
            feature("lighting.color", "lighting", "Effect colour and palette", NotVerified, note(untested)),
            feature("lighting.per_key", "lighting", "Per-key colours (saved to keyboard)", NotVerified, note(untested)),
            feature("lighting.live", "studio", "Studio effects and layers (software-rendered, live)", NotVerified,
                note(Some("Rendered by Peripheral Studio and sent as live frames at up to 21 fps while the app runs. Awaiting a test on your keyboard."))),
            feature("lighting.side_bar", "lighting", "Side light bar", pick(NotImplemented),
                note(Some("Stored in the keyboard (offset 18); the official app has no control for it, so no write was captured."))),
            feature("performance.debounce", "performance", "Debounce", pick(NotImplemented), note(later)),
            feature("performance.tap", "performance", "Tap", pick(NotImplemented), note(later)),
            feature("power.sleep", "power", "Sleep timer (wireless)", pick(NotImplemented), note(later)),
            feature("power.battery", "power", "Battery level", NotVerified,
                Some("Battery is reported over the 2.4 GHz receiver by other projects; not verified here.")),
        ],
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use device::{READ_ALLOW, WRITE_ALLOW};

    #[test]
    fn firmware_matches_official_app_display() {
        assert_eq!(firmware(0x1100), "V11.0.0");
    }

    #[test]
    fn keymap_macro_reset_and_firmware_commands_are_refused() {
        for c in [0x03u8, 0x05, 0x11, 0x88, 0x8B, 0x8E, 0x91, 0x85] {
            assert!(!READ_ALLOW.contains(&c) && !WRITE_ALLOW.contains(&c), "0x{c:02X} must not be allowed");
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
