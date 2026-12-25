//! Peripherals no driver or database entry claims.
//!
//! Discovery must not depend on lighting support: a keyboard, mouse or other peripheral that
//! Peripheral Studio cannot control yet is still shown, with an honest status, instead of
//! silently missing from the dashboard. This adapter never opens a device: `describe` builds the
//! entry from what Windows (or Linux) reported during enumeration.
//!
//! What counts as a peripheral is decided per physical device (all of its collections), not per
//! collection, so the dozens of HID interfaces of a typical gaming keyboard become one entry and
//! system devices (the laptop's touchpad, sensors, virtual HID devices, audio buttons) stay out.

use ps_core::{Capabilities, Collection, Connection, DeviceInfo, DeviceKind, Identity, Page, Support, feature};

pub const ADAPTER: &str = "generic";

/// Vendors whose RGB peripherals people bring to Peripheral Studio. A device from one of them is
/// shown even when it has no keyboard or mouse interface (mousepads, docks, receivers).
pub const KNOWN_VENDORS: &[(u16, &str)] = &[
    (0x1532, "Razer"),
    (0x258A, "AULA"),
    (0x0C45, "SONiX"),
    (0x3554, "AULA"),
    (0x09DA, "A4Tech"),
    (0x31E3, "Wooting"),
    (0x046D, "Logitech"),
    (0x1B1C, "Corsair"),
    (0x1038, "SteelSeries"),
    (0x0951, "HyperX"),
    (0x03F0, "HyperX"),
    (0x0B05, "ASUS"),
    (0x1462, "MSI"),
    (0x3434, "Keychron"),
    (0x320F, "Glorious"),
    (0x2516, "Cooler Master"),
    (0x04D9, "Holtek"),
    (0x05AC, "Apple"),
    (0x045E, "Microsoft"),
    (0x1A2C, "China Resource Semico"),
    (0x248A, "Telink"),
    (0x372E, "HERO"),
    (0x3151, "YICHIP"),
    (0x36B0, "EPOMAKER"),
    (0x342D, "EPOMAKER"),
    (0x0416, "Winbond"),
];

pub fn vendor_name(vid: u16) -> Option<&'static str> {
    KNOWN_VENDORS.iter().find(|(v, _)| *v == vid).map(|(_, n)| *n)
}

/// The outcome of looking at one physical device that no driver claimed.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Verdict {
    /// Shown as a peripheral without a driver.
    Peripheral(DeviceKind),
    /// Left out, with the reason (shown in the discovery log).
    Ignored(String),
}

/// Whether the physical device is attached externally (USB or Bluetooth), not part of the computer.
pub fn is_external(physical_id: &str) -> bool {
    let id = physical_id.to_ascii_uppercase();
    if id.starts_with("LINUX:") {
        return id.contains("/USB") || id.contains("BLUETOOTH");
    }
    id.starts_with("USB\\") || id.starts_with("BTH") || id.starts_with("{")
}

fn has(cols: &[Collection], page: u16, usage: u16) -> bool {
    cols.iter().any(|c| c.usage_page == page && c.usage == usage)
}

/// Decides whether a physical device that no driver claims is a peripheral worth showing.
pub fn verdict(physical_id: &str, cols: &[Collection]) -> Verdict {
    let Some(first) = cols.first() else { return Verdict::Ignored("no HID collections".into()) };
    if first.vid == 0 {
        return Verdict::Ignored("no USB vendor id (a virtual or system device)".into());
    }
    // A standard lighting interface can be driven even when it is built into a laptop.
    if ps_drivers::experimental() && !is_external(physical_id) && has(cols, ps_drivers::lamparray::PAGE, 1) {
        return Verdict::Peripheral(DeviceKind::Other);
    }
    if ps_drivers::experimental() && ps_drivers::laptop::find(cols).is_some() {
        return Verdict::Peripheral(DeviceKind::Other);
    }
    if !is_external(physical_id) {
        return Verdict::Ignored("part of the computer (not USB or Bluetooth): touchpads, sensors and built-in keys are left out".into());
    }
    let keyboard = has(cols, 0x01, 0x06);
    let mouse = has(cols, 0x01, 0x02);
    let gamepad = has(cols, 0x01, 0x04) || has(cols, 0x01, 0x05);
    let text = format!("{} {}", first.product, first.manufacturer).to_ascii_lowercase();
    let says = |w: &str| text.contains(w);
    if gamepad && !keyboard && !mouse {
        return Verdict::Ignored("game controller without a keyboard or mouse interface".into());
    }
    if says("receiver") || says("dongle") || (says("2.4g") && !says("keyboard") && !says("mouse")) {
        return Verdict::Peripheral(DeviceKind::Receiver);
    }
    if says("mouse pad") || says("mousepad") || says("mouse mat") {
        return Verdict::Peripheral(DeviceKind::Mousepad);
    }
    if says("mouse") && mouse {
        return Verdict::Peripheral(DeviceKind::Mouse);
    }
    if says("keyboard") && keyboard {
        return Verdict::Peripheral(DeviceKind::Keyboard);
    }
    // Most gaming keyboards also expose a mouse collection and most gaming mice a keyboard one:
    // the boot interface (interface 0) says what the device mainly is.
    let boot = |u: u16| cols.iter().any(|c| c.interface <= 0 && c.usage_page == 0x01 && c.usage == u);
    if keyboard && (boot(0x06) || !mouse) {
        return Verdict::Peripheral(DeviceKind::Keyboard);
    }
    if mouse {
        return Verdict::Peripheral(DeviceKind::Mouse);
    }
    if keyboard {
        return Verdict::Peripheral(DeviceKind::Keyboard);
    }
    if vendor_name(first.vid).is_some() && !gamepad && cols.iter().any(|c| c.usage_page >= 0xFF00) {
        // Mousepads, docks and light controllers have only a vendor-defined interface.
        return Verdict::Peripheral(DeviceKind::Other);
    }
    if cols.iter().all(|c| matches!(c.usage_page, 0x0B | 0x0C)) {
        return Verdict::Ignored("audio or media buttons only (headset, microphone or speaker controls)".into());
    }
    Verdict::Ignored("no keyboard, mouse or lighting interface".into())
}

fn connection(physical_id: &str, kind: DeviceKind, product: &str) -> Connection {
    let id = physical_id.to_ascii_uppercase();
    let p = product.to_ascii_lowercase();
    if id.starts_with("BTH") || id.starts_with("{") || id.contains("BLUETOOTH") {
        Connection::Bluetooth
    } else if kind == DeviceKind::Receiver || p.contains("2.4g") || p.contains("wireless") || p.contains("receiver") || p.contains("dongle") {
        Connection::Receiver
    } else {
        Connection::Wired
    }
}

fn kind_word(kind: DeviceKind) -> &'static str {
    match kind {
        DeviceKind::Keyboard => "keyboard",
        DeviceKind::Mouse => "mouse",
        DeviceKind::Mousepad => "mousepad",
        DeviceKind::Receiver => "wireless receiver",
        DeviceKind::Other => "device",
    }
}

/// A readable name from what the device reports: "Wooting 80HE", "A4Tech 2.4G Wireless Device".
pub fn display_name(cols: &[Collection], kind: DeviceKind) -> (String, String) {
    let first = &cols[0];
    let product = cols.iter().map(|c| c.product.trim()).find(|p| !p.is_empty()).unwrap_or("");
    let manufacturer = cols.iter().map(|c| c.manufacturer.trim()).find(|m| !m.is_empty()).unwrap_or("");
    let vendor = vendor_name(first.vid).map(str::to_string).unwrap_or_else(|| {
        if manufacturer.is_empty() || manufacturer.eq_ignore_ascii_case("(standard system devices)") { "Unknown vendor".into() } else { manufacturer.to_string() }
    });
    let generic_product = product.is_empty() || matches!(product.to_ascii_lowercase().as_str(), "usb device" | "usb keyboard" | "usb mouse" | "gaming keyboard" | "gaming mouse");
    // The device gives no usable name: the catalogue may know the model behind its USB ids.
    let known = ps_devices::catalog::lookup(first.vid, first.pid).filter(|k| k.what == ps_devices::catalog::What::Named);
    if let Some(k) = known.filter(|k| generic_product && !k.model.is_empty()) {
        return (format!("{} {}", k.vendor, k.model), k.vendor.to_string());
    }
    if generic_product && known.is_some_and(|k| k.kind == "laptop") {
        return (format!("Built-in {}", kind_word(kind)), vendor);
    }
    let name = if generic_product {
        format!("{vendor} {}{}", kind_word(kind), if product.is_empty() { String::new() } else { format!(" ({product})") })
    } else if product.to_ascii_lowercase().contains(&vendor.to_ascii_lowercase()) {
        product.to_string()
    } else {
        format!("{vendor} {product}")
    };
    (name, vendor)
}

/// The dashboard entry for a peripheral without a driver. `reason` says why it cannot be
/// controlled (no driver yet, or a driver that failed).
pub fn describe(physical_id: &str, cols: &[Collection], kind: DeviceKind, reason: &str) -> DeviceInfo {
    let first = &cols[0];
    let (name, vendor) = display_name(cols, kind);
    let conn = connection(physical_id, kind, &first.product);
    DeviceInfo {
        id: physical_id.to_string(),
        adapter: None,
        name,
        vendor,
        kind,
        connection: conn,
        vid: first.vid,
        pid: first.pid,
        firmware: None,
        identity: Identity::IdsOnly(reason.to_string()),
        battery: None,
        interfaces: cols.len(),
        conflicts: Vec::new(),
        notices: Vec::new(),
        capabilities: Capabilities {
            pages: vec![Page { id: "about".into(), label: "OVERVIEW".into() }],
            features: vec![feature("lighting.live", "lighting", "Lighting", Support::NotImplemented, Some(reason))],
        },
        layout: None,
        lighting: None,
        definition: None,
        alternatives: Vec::new(),
        support: Default::default(),
        serial: None,
        twin: None,
        unit: None,
        physical: None,
        standby: Vec::new(),
    }
}

/// Reason shown for a peripheral that is simply not supported yet.
pub fn unsupported_reason(cols: &[Collection]) -> String {
    let f = &cols[0];
    let known = ps_devices::catalog::lookup(f.vid, f.pid);
    if known.is_some_and(|k| k.what == ps_devices::catalog::What::UpdateMode) {
        return format!("This device ({:04X}:{:04X}) is waiting for a firmware update from its maker's own software. Nothing is sent to it.", f.vid, f.pid);
    }
    if known.is_some_and(|k| k.kind == "laptop") {
        return format!(
            "This lighting controller ({:04X}:{:04X}) is built into many different laptops, so the model cannot be told from it and its lighting is not controlled yet. Nothing is sent to it.",
            f.vid, f.pid
        );
    }
    format!(
        "Detected, but Peripheral Studio has no driver for this model ({:04X}:{:04X}) yet, so its lighting cannot be controlled. Nothing is sent to it. Settings → Diagnostics shows what was found.",
        f.vid, f.pid
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    pub(crate) fn col(vid: u16, pid: u16, iface: i32, page: u16, usage: u16, product: &str) -> Collection {
        Collection {
            path: format!("{vid:04X}:{pid:04X}:{iface}:{page:04X}:{usage:04X}"),
            vid,
            pid,
            release: 0,
            interface: iface,
            usage_page: page,
            usage,
            product: product.into(),
            manufacturer: String::new(),
            serial: String::new(),
            physical_id: format!("USB\\VID_{vid:04X}&PID_{pid:04X}\\1"),
        }
    }

    #[test]
    fn keyboards_mice_and_vendor_devices_are_peripherals() {
        let kb = [col(0x31E3, 0x1400, 0, 1, 6, "Wooting 80HE"), col(0x31E3, 0x1400, 2, 1, 2, "Wooting 80HE")];
        assert_eq!(verdict(&kb[0].physical_id, &kb), Verdict::Peripheral(DeviceKind::Keyboard));
        let mouse = [col(0x248A, 0x1111, 0, 1, 2, "Gaming Mouse"), col(0x248A, 0x1111, 1, 1, 6, "Gaming Mouse")];
        assert_eq!(verdict(&mouse[0].physical_id, &mouse), Verdict::Peripheral(DeviceKind::Mouse));
        let rx = [col(0x09DA, 0x0025, 0, 1, 6, "A4tech 2.4G Wireless Device"), col(0x09DA, 0x0025, 1, 1, 2, "A4tech 2.4G Wireless Device")];
        assert_eq!(verdict(&rx[0].physical_id, &rx), Verdict::Peripheral(DeviceKind::Receiver));
        let pad = [col(0x1532, 0x0C02, 0, 0xFF00, 1, "Razer Goliathus")];
        assert_eq!(verdict(&pad[0].physical_id, &pad), Verdict::Peripheral(DeviceKind::Other));
    }

    #[test]
    fn system_audio_and_game_controllers_stay_out() {
        let mut touchpad = col(0x2808, 0x0218, -1, 1, 2, "HIDI2C Device");
        touchpad.physical_id = "ACPI\\ASUF1208\\1".into();
        assert!(matches!(verdict(&touchpad.physical_id.clone(), &[touchpad]), Verdict::Ignored(_)));
        let mic = [col(0x0C76, 0x1716, 3, 0x0C, 1, "USB Condenser Microphone")];
        assert!(matches!(verdict(&mic[0].physical_id, &mic), Verdict::Ignored(r) if r.contains("audio")));
        let pad = [col(0x1A34, 0xF517, 0, 1, 5, "Receiver Update")];
        assert!(matches!(verdict(&pad[0].physical_id, &pad), Verdict::Ignored(_)));
        let mut virt = col(0x045F, 0x1111, -1, 0xFA00, 0xF5, "HID VHF Driver");
        virt.physical_id = "VHF\\HID_DEVICE_SYSTEM_VHF\\4".into();
        assert!(matches!(verdict(&virt.physical_id.clone(), &[virt]), Verdict::Ignored(_)));
    }

    #[test]
    fn names_come_from_what_the_device_reports() {
        let kb = [col(0x31E3, 0x1400, 0, 1, 6, "Wooting 80HE")];
        assert_eq!(display_name(&kb, DeviceKind::Keyboard).0, "Wooting 80HE");
        let b = [col(0x09DA, 0x7966, 0, 1, 2, "USB Device")];
        assert_eq!(display_name(&b, DeviceKind::Mouse).0, "A4Tech mouse (USB Device)");
        let h = [col(0x372E, 0x103E, 0, 1, 6, "HERO 68 HE")];
        assert_eq!(display_name(&h, DeviceKind::Keyboard).0, "HERO 68 HE");
        let d = describe(&kb[0].physical_id, &kb, DeviceKind::Keyboard, &unsupported_reason(&kb));
        assert!(d.adapter.is_none() && d.lighting.is_none() && !d.identity.allows_writes());
        assert_eq!(d.capabilities.pages[0].id, "about");
    }
}
