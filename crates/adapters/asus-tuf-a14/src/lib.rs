//! ASUS TUF Gaming A14 (FA401) integrated keyboard backlight.
//!
//! The keyboard is part of the laptop, so it is found from the computer's model strings rather
//! than by USB ids, and controlled through ASUS's own ATK ACPI driver (the interface the Fn
//! brightness keys, Armoury Crate, G-Helper and Linux `asus-wmi` use). See
//! `research/asus-tuf-a14.md`.
//!
//! * [`detect`]: exact variant check. Only FA401W* (white single-zone backlight per ASUS's
//!   specification) is supported; any other computer gets no device.
//! * [`acpi`]: the allow-listed ACPI calls (keyboard backlight device id only).
//! * [`keyboard`]: four levels, rate limiting, deduplication, Fn-key read-back, hysteresis.
//! * [`layout`]: the FA401 keyboard drawing.
//!
//! Nothing is sent to the ATK driver until the owner permits the first hardware test.

pub mod acpi;
pub mod keyboard;
pub mod layout;
pub mod sim;
pub mod system;

use ps_core::{
    feature, page, Capabilities, Connection, DeviceInfo, DeviceKind, Identity, LightingModel, ProbeContext, Support,
};

pub use keyboard::{Backlight, Quantizer, SetResult, LEVELS, LEVEL_NAMES};
pub use system::SystemModel;

pub const ADAPTER: &str = "asus-tuf-a14";
/// Stable device id (the keyboard is built in).
pub const DEVICE_ID: &str = "platform:asus-tuf-a14-keyboard";

/// Armoury Crate and G-Helper also set the backlight. They use the same volatile ACPI level as
/// the Fn keys, so they do not block Peripheral Studio (tested on the FA401WV with G-Helper
/// running, 2026-12-12): a level they set is seen on read-back and kept, like an Fn-key change.
pub const ASUS_PROCESSES: &[&str] = &["armourycrate.exe", "armourycrate.service.exe", "ghelper.exe"];

/// A supported variant.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Variant {
    /// e.g. `FA401WV`.
    pub sku: String,
}

/// Exact variant check from the model strings. Supported: FA401W* (TUF Gaming A14 2024, RTX 40
/// series), which ASUS specifies with a single-zone white backlight. Other FA401 variants (for
/// example FA401K / FA401U) are not verified and are not shown.
pub fn detect(m: &SystemModel) -> Option<Variant> {
    if !m.manufacturer.to_ascii_uppercase().contains("ASUS") {
        return None;
    }
    let sku = [&m.board, &m.product]
        .iter()
        .flat_map(|s| s.split(|c: char| !c.is_ascii_alphanumeric()))
        .find(|w| w.len() >= 6 && w.to_ascii_uppercase().starts_with("FA401W"))?
        .to_ascii_uppercase();
    Some(Variant { sku })
}

/// Describes the keyboard for a supported computer. `probe` runs the read-only presence check
/// (DSTS on the backlight device) and is only called when the owner has permitted it.
pub fn describe(model: &SystemModel, ctx: &ProbeContext, probe: impl FnOnce() -> ps_core::Result<u8>) -> Option<DeviceInfo> {
    let v = detect(model)?;
    let mut notices = Vec::new();
    for (exe, name) in [("armourycrate.exe", "Armoury Crate"), ("ghelper.exe", "G-Helper")] {
        if ctx.running(exe) {
            notices.push(format!("{name} is running. It can also change the backlight level (for example on battery or after sleep); Peripheral Studio keeps a level it sets, like an Fn-key change."));
        }
    }
    let conflicts = Vec::new();
    let identity = if !ctx.permitted(ADAPTER) {
        Identity::IdsOnly(format!(
            "{} detected from the computer's firmware tables. Backlight control is implemented through ASUS's ATK driver and awaits your permission for the first hardware test (Settings → Hardware tests).",
            v.sku
        ))
    } else {
        match probe() {
            Ok(level) => Identity::Confirmed(format!("{}: the ATK driver reports the keyboard backlight present (level {}).", v.sku, LEVEL_NAMES[level as usize])),
            Err(ps_core::Error::Reply(m)) => Identity::Mismatch(format!("{m}: treated as unsupported")),
            Err(e) => Identity::Deferred(format!("Backlight check could not run: {e}")),
        }
    };
    Some(DeviceInfo {
        id: DEVICE_ID.into(),
        adapter: Some(ADAPTER.into()),
        name: "ASUS TUF Gaming A14 keyboard".into(),
        vendor: "ASUS".into(),
        kind: DeviceKind::Keyboard,
        connection: Connection::Wired,
        vid: 0x0B05,
        pid: 0,
        firmware: (!model.bios.is_empty()).then(|| format!("BIOS {}", model.bios)),
        identity,
        battery: None,
        interfaces: 0,
        conflicts,
        notices,
        capabilities: capabilities(),
        layout: Some(layout::layout()),
        lighting: Some(LightingModel::Monochrome { levels: LEVELS }),
        definition: Some("asus-tuf-a14-keyboard".into()),
        alternatives: Vec::new(),
        support: ps_core::SupportLevel::Verified,
        serial: None,
        twin: None,
        unit: None,
        physical: None,
        standby: Vec::new(),
    })
}

pub fn capabilities() -> Capabilities {
    use Support::*;
    let untested = Some("Implemented through ASUS's ATK driver (the interface the Fn keys and G-Helper use); awaiting a test on your laptop. Editing and preview work now.");
    Capabilities {
        pages: vec![page("lighting", "LIGHTING"), page("studio", "CHROMA STUDIO"), page("power", "POWER")],
        features: vec![
            feature("lighting.brightness", "lighting", "Backlight level (Off, Low, Medium, High)", NotVerified, untested),
            feature("lighting.steps", "lighting", "Brightness between the four levels", PhysicallyUnsupported,
                Some("The hardware has four levels only. Peripheral Studio does not fake extra levels by switching quickly.")),
            feature("lighting.color", "lighting", "Colours and per-key lighting", PhysicallyUnsupported,
                Some("This keyboard has a single white backlight zone.")),
            feature("lighting.effects", "lighting", "Brightness effects (breathing, keyframes, reactive, screen white detection)", Software,
                Some("Rendered by Peripheral Studio as backlight levels, at most four changes a second.")),
            feature("power.timeout", "power", "Backlight timeout and battery brightness", Software,
                Some("Handled by Peripheral Studio while it runs.")),
        ],
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn model(product: &str, board: &str) -> SystemModel {
        SystemModel { manufacturer: "ASUSTeK COMPUTER INC.".into(), product: product.into(), family: "ASUS TUF Gaming A14".into(), board: board.into(), bios: "FA401WV.322".into() }
    }

    #[test]
    fn detects_only_the_verified_variant() {
        assert_eq!(detect(&model("ASUS TUF Gaming A14 FA401WV_FA401WV", "FA401WV")).unwrap().sku, "FA401WV");
        assert_eq!(detect(&model("ASUS TUF Gaming A14 FA401WU", "FA401WU")).unwrap().sku, "FA401WU");
        assert!(detect(&model("ASUS TUF Gaming A14 FA401KM", "FA401KM")).is_none(), "other variants not verified");
        assert!(detect(&model("ASUS TUF Gaming F15 FX507ZV", "FX507ZV")).is_none());
        assert!(detect(&SystemModel { manufacturer: "HP".into(), product: "FA401WV".into(), ..Default::default() }).is_none());
        assert!(detect(&SystemModel::default()).is_none());
    }

    #[test]
    fn unsupported_computers_get_no_device() {
        let ctx = ProbeContext::default();
        assert!(describe(&model("Pavilion", "8A3F"), &ctx, || panic!("no probe")).is_none());
    }

    #[test]
    fn nothing_is_sent_without_permission() {
        let d = describe(&model("ASUS TUF Gaming A14 FA401WV_FA401WV", "FA401WV"), &ProbeContext::default(), || panic!("probe must not run")).unwrap();
        assert!(matches!(d.identity, Identity::IdsOnly(_)));
        assert_eq!(d.lighting, Some(LightingModel::Monochrome { levels: 4 }));
    }

    #[test]
    fn permitted_probe_confirms_or_rejects() {
        let ctx = ProbeContext { permitted: vec![ADAPTER.into()], ..Default::default() };
        let m = model("ASUS TUF Gaming A14 FA401WV_FA401WV", "FA401WV");
        assert!(matches!(describe(&m, &ctx, || Ok(2)).unwrap().identity, Identity::Confirmed(_)));
        assert!(matches!(describe(&m, &ctx, || Err(ps_core::Error::Reply("absent".into()))).unwrap().identity, Identity::Mismatch(_)));
        // G-Helper / Armoury Crate share the same volatile level: a notice, not a block.
        let busy = ProbeContext { permitted: vec![ADAPTER.into()], processes: vec!["ghelper.exe".into()], ..Default::default() };
        let d = describe(&m, &busy, || Ok(3)).unwrap();
        assert!(matches!(d.identity, Identity::Confirmed(_)));
        assert!(d.conflicts.is_empty());
        assert_eq!(d.notices.len(), 1);
    }
}
