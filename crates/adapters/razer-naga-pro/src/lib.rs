//! Razer Naga Pro (original, `1532:008F` wired / `1532:0090` HyperSpeed receiver) adapter.
//!
//! Lighting reproduces what Synapse does on this mouse (captured 2026-12-11, see
//! `research/razer-naga-pro.md`): every effect is rendered on the computer and streamed as
//! volatile 3-LED frames after one volatile mode switch. Nothing is stored in the mouse.
//!
//! * [`protocol`]: report encoders/decoders and the allow-list, tested against the capture.
//! * [`device`]: transactions, frame limiter and deduplication.
//! * [`sim`]: a simulated mouse for tests.
//!
//! Safety: no command reaches the mouse until the owner permits the first contact (Settings →
//! Hardware tests). Before that the mouse is recognised by its USB ids only.

pub mod device;
pub mod protocol;
pub mod sim;

use ps_core::{
    feature, page, Adapter, Capabilities, Collection, Connection, DeviceInfo, DeviceKind, Error,
    Identity, KeyPos, Layout, LightingModel, ProbeContext, Result, Support,
};
use ps_hid::FeatureChannel;

pub use device::{FrameResult, Io, Naga, Timing};

pub const VID: u16 = 0x1532;
pub const PID_WIRED: u16 = 0x008F;
pub const PID_WIRELESS: u16 = 0x0090;
/// Over Bluetooth the mouse uses another vendor id, which other Bluetooth devices share, so its
/// product name has to match too. Listed from a public device table, not seen on this mouse yet.
pub const BLUETOOTH: (u16, u16) = (0x068E, 0x0092);
pub const ADAPTER: &str = "razer-naga-pro";

/// Interchangeable side plates. Only the 12-button plate has lighting (the 2- and 6-button
/// plates are unlit). The mouse reports the plate it carries (`ps-remap`); the owner's choice is
/// used when it does not.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, serde::Serialize, serde::Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum SidePlate {
    Two,
    Six,
    #[default]
    Twelve,
}

impl SidePlate {
    pub fn lit(self) -> bool {
        self == SidePlate::Twelve
    }
}

/// Lighting zones drawn on the mouse illustration (units of its 150 × 230 drawing). Each entry is
/// one zone; the LED slot is the index in the custom frame.
pub fn layout() -> Layout {
    let z = |id: &str, label: &str, x: f32, y: f32, w: f32, h: f32, led: u16| KeyPos {
        id: id.into(),
        label: label.into(),
        x,
        y,
        w,
        h,
        led: Some(led),
        shape: "zone".into(),
    };
    Layout {
        width: 150.0,
        height: 230.0,
        led_slots: protocol::LEDS as u16,
        variants: Vec::new(),
        variant: String::new(),
        keys: vec![
            z("wheel", "Scroll wheel", 66.0, 28.0, 18.0, 40.0, protocol::LED_WHEEL as u16),
            z("logo", "Logo", 57.0, 160.0, 36.0, 36.0, protocol::LED_LOGO as u16),
            z("side", "Side panel (12-button plate)", 8.0, 94.0, 18.0, 72.0, protocol::LED_SIDE as u16),
        ],
        art: None,
    }
}

/// The control channel: interface 0, generic-desktop mouse collection (usage page 0x01, usage
/// 0x02). This is the collection that carries the 90-byte Razer control report (descriptor survey
/// 2026-12-11) and the one OpenRGB's detector selects for this mouse
/// (`REGISTER_HID_DETECTOR_IPU(..., 0x00, 0x01, 0x02)`). The report descriptor is not checked:
/// Windows rebuilds it from preparsed data and drops the constant 90-byte feature item, so a
/// descriptor test never matches on real hardware. The firmware query proves the channel instead.
pub fn control_collection(collections: &[Collection]) -> Result<&Collection> {
    let mut it = collections.iter().filter(|c| c.vid == VID && c.interface == 0 && c.usage_page == 0x0001 && c.usage == 0x0002);
    match (it.next(), it.next()) {
        (Some(c), None) => Ok(c),
        (None, _) => Err(Error::Hid("the mouse's control interface (interface 0, mouse collection) is not present".into())),
        (Some(_), Some(_)) => Err(Error::Hid("more than one Razer control interface found".into())),
    }
}

pub fn open_control(collections: &[Collection]) -> Result<FeatureChannel> {
    FeatureChannel::open(&control_collection(collections)?.path)
}

/// Opens the mouse and runs the read-only identity check (firmware version query).
pub fn open_verified(collections: &[Collection]) -> Result<(Naga<FeatureChannel>, String)> {
    let bus = ps_hid::bus(&control_collection(collections)?.physical_id);
    let _bus = bus.lock();
    let mut n = Naga::new(open_control(collections)?, Timing::default());
    let fw = n.firmware()?;
    Ok((n, fw))
}

/// How often frames go to the mouse on `connection`.
pub fn frame_interval(connection: ps_core::Connection) -> std::time::Duration {
    std::time::Duration::from_millis(if connection == ps_core::Connection::Wired { protocol::WIRED_FRAME_INTERVAL_MS } else { protocol::FRAME_INTERVAL_MS })
}

pub struct NagaPro;

impl Adapter for NagaPro {
    fn id(&self) -> &'static str {
        ADAPTER
    }

    fn claims(&self, vid: u16, pid: u16) -> bool {
        vid == VID && matches!(pid, PID_WIRED | PID_WIRELESS)
    }

    fn claims_collection(&self, c: &Collection) -> bool {
        let name = c.product.to_ascii_lowercase();
        self.claims(c.vid, c.pid) || ((c.vid, c.pid) == BLUETOOTH && name.contains("naga pro") && !name.contains("v2") && !name.contains("v3"))
    }

    fn describe(&self, physical_id: &str, cols: &[Collection], ctx: &ProbeContext) -> DeviceInfo {
        let first = &cols[0];
        let connection = match (first.vid, first.pid) {
            BLUETOOTH => Connection::Bluetooth,
            (_, PID_WIRED) => Connection::Wired,
            _ => Connection::Receiver,
        };
        let mut conflicts = Vec::new();
        if ctx.running("razerappengine.exe") {
            conflicts.push("Razer Synapse".to_string());
        }
        let mut firmware = None;
        let mut unit = None;
        let identity = if connection == Connection::Bluetooth {
            Identity::IdsOnly("Recognised over Bluetooth. Settings and lighting need the cable or the HyperSpeed receiver, so nothing is sent to it here.".into())
        } else if !conflicts.is_empty() {
            Identity::Deferred("Razer Synapse is running and drives this mouse's lighting. Quit Synapse to let Peripheral Studio check the mouse.".into())
        } else if !ctx.permitted(ADAPTER) {
            Identity::IdsOnly(
                "Recognised by its USB ids. Lighting is implemented from Synapse's captured protocol and awaits your permission for the first hardware test (Settings → Hardware tests).".into(),
            )
        } else {
            match open_verified(cols) {
                Ok((mut n, fw)) => {
                    let bus = ps_hid::bus(physical_id);
                    let _bus = bus.lock();
                    unit = n.serial();
                    firmware = Some(fw.clone());
                    Identity::Confirmed(format!("Razer Naga Pro answered the firmware query ({fw})"))
                }
                Err(Error::NotResponding(m)) => Identity::Deferred(m),
                Err(Error::Reply(m)) => Identity::Mismatch(format!("{m}: treated as unsupported, read-only")),
                Err(e) => Identity::Deferred(format!("Identity check could not run: {e}")),
            }
        };
        DeviceInfo {
            id: physical_id.to_string(),
            adapter: Some(self.id().into()),
            name: match connection {
                Connection::Receiver => "Razer Naga Pro (HyperSpeed)".into(),
                Connection::Bluetooth => "Razer Naga Pro (Bluetooth)".into(),
                _ => "Razer Naga Pro".into(),
            },
            vendor: "Razer".into(),
            kind: DeviceKind::Mouse,
            connection,
            vid: first.vid,
            pid: first.pid,
            firmware,
            identity,
            battery: None,
            interfaces: cols.len(),
            conflicts,
            notices: Vec::new(),
            capabilities: capabilities(connection),
            layout: Some(layout()),
            lighting: Some(LightingModel::ZoneRgb),
            definition: Some("razer-naga-pro".into()),
            alternatives: Vec::new(),
            support: Default::default(),
            serial: None,
            twin: None,
            unit,
            physical: None,
            standby: Vec::new(),
        }
    }
}

pub fn capabilities(connection: Connection) -> Capabilities {
    use Support::*;
    let captured = Some("Protocol captured from Razer Synapse on this mouse. Not part of the lighting stage.");
    let later = Some("Not yet captured.");
    let live = match connection {
        Connection::Wired => Some("Implemented from Synapse's captured protocol; awaiting a test on your mouse. Editing and preview work now."),
        _ => Some("Implemented from Synapse's captured protocol (captured over the cable). The receiver path follows OpenRazer and awaits a test on your mouse."),
    };
    Capabilities {
        pages: vec![
            page("customize", "CUSTOMIZE"),
            page("lighting", "LIGHTING"),
            page("studio", "CHROMA STUDIO"),
            page("performance", "PERFORMANCE"),
            page("power", "POWER"),
            page("calibration", "CALIBRATION"),
        ],
        features: vec![
            feature("keys.remap", "customize", "Button assignment", NotImplemented, captured),
            feature("keys.hypershift", "customize", "Hypershift layer", NotImplemented, later),
            feature("keys.side_plate", "customize", "Side plate layouts (2, 6, 12 buttons)", NotVerified,
                Some("The mouse reports its plate. Other owners confirmed this on the same model; it is not tested on yours yet. You can also choose the plate yourself.")),
            feature("keys.macro", "customize", "Macros", NotImplemented, later),
            feature("lighting.live", "lighting", "Lighting effects (software-rendered, volatile)", NotVerified, live),
            feature("lighting.brightness", "lighting", "Brightness", Software,
                Some("Applied to the streamed colours. The mouse's stored brightness (set by Synapse) is read but never written.")),
            feature("lighting.native", "lighting", "Firmware effects", NotImplemented,
                Some("Synapse renders every effect on this mouse in software; Peripheral Studio does the same and stores nothing in the mouse.")),
            feature("lighting.bluetooth", "lighting", "Lighting over Bluetooth", PhysicallyUnsupported,
                Some("Synapse does not offer lighting over Bluetooth on this mouse; it needs the cable or the HyperSpeed receiver.")),
            feature("performance.dpi_stages", "performance", "Sensitivity stages", NotImplemented, captured),
            feature("performance.polling", "performance", "Polling rate", NotImplemented, captured),
            feature("power.sleep", "power", "Sleep timer", NotImplemented, captured),
            feature("power.low_battery", "power", "Low power mode threshold", NotImplemented, captured),
            feature("power.battery", "power", "Battery level", NotVerified, Some("Battery query follows OpenRazer; awaiting a test on your mouse.")),
            feature("calibration.surface", "calibration", "Surface calibration and lift-off", NotImplemented, later),
        ],
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The collections Windows lists for a wired Naga Pro (enumerated on the owner's mouse,
    /// 2026-12-12): the control channel is the interface-0 mouse collection, whatever order.
    #[test]
    fn control_channel_is_the_interface_0_mouse_collection() {
        let c = |interface: i32, usage_page: u16, usage: u16, tag: &str| Collection {
            path: format!("p-{tag}"), vid: VID, pid: PID_WIRED, release: 0x100, interface, usage_page, usage,
            product: String::new(), manufacturer: String::new(), serial: String::new(), physical_id: "x".into(),
        };
        let cols = vec![
            c(0, 0x000C, 0x0001, "consumer0"),
            c(1, 0x000C, 0x0001, "consumer1"),
            c(1, 0x0001, 0x0080, "system"),
            c(2, 0x0001, 0x0006, "keys"),
            c(1, 0x0001, 0x0000, "id4"),
            c(3, 0x0059, 0x0001, "lamparray"),
            c(1, 0x0001, 0x0006, "nkro"),
            c(0, 0x0001, 0x0002, "mouse"),
        ];
        assert_eq!(control_collection(&cols).unwrap().path, "p-mouse");
        assert!(control_collection(&cols[..7]).is_err(), "no mouse collection, no channel");
    }

    #[test]
    fn layout_has_three_zones_on_distinct_slots() {
        let l = layout();
        let mut slots: Vec<u16> = l.leds().map(|(_, s)| s).collect();
        slots.sort();
        assert_eq!(slots, vec![0, 1, 2]);
        assert!(l.keys.iter().all(|k| k.x >= 0.0 && k.x + k.w <= l.width && k.y + k.h <= l.height));
    }

    #[test]
    fn only_the_twelve_button_plate_is_lit() {
        assert!(SidePlate::Twelve.lit());
        assert!(!SidePlate::Two.lit() && !SidePlate::Six.lit());
    }

    #[test]
    fn nothing_is_sent_without_permission() {
        // No collections can be opened in a test; without permission describe() must not try.
        let col = Collection {
            path: "\\\\?\\hid#none".into(), vid: VID, pid: PID_WIRED, release: 0x100, interface: 0, usage_page: 1, usage: 2,
            product: String::new(), manufacturer: String::new(), serial: String::new(), physical_id: "usb1".into(),
        };
        let d = NagaPro.describe("usb1", &[col], &ProbeContext::default());
        assert!(matches!(d.identity, Identity::IdsOnly(_)));
        assert!(!d.identity.allows_writes());
        assert_eq!(d.lighting, Some(LightingModel::ZoneRgb));
    }
}
