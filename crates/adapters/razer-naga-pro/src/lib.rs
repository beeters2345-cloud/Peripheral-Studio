//! Razer Naga Pro adapter (Stage 6 target; Stage 2 recognises it and declares its pages).
//!
//! Protocol reference: Synapse 4.0.896's own USB traffic, captured on 2026-12-11
//! (`research/razer-naga-pro.md`). No command is sent in Stage 2: identity is by USB ids only.

use ps_core::{
    feature, page, Adapter, Capabilities, Collection, Connection, DeviceInfo, DeviceKind, Identity,
    ProbeContext, Support,
};

pub const VID: u16 = 0x1532;
pub const PID_WIRED: u16 = 0x008F;
pub const PID_WIRELESS: u16 = 0x0090;

pub struct NagaPro;

impl Adapter for NagaPro {
    fn id(&self) -> &'static str {
        "razer-naga-pro"
    }

    fn claims(&self, vid: u16, pid: u16) -> bool {
        vid == VID && matches!(pid, PID_WIRED | PID_WIRELESS)
    }

    fn describe(&self, physical_id: &str, cols: &[Collection], ctx: &ProbeContext) -> DeviceInfo {
        let first = &cols[0];
        let connection = if first.pid == PID_WIRED { Connection::Wired } else { Connection::Receiver };
        let mut conflicts = Vec::new();
        if ctx.running("razerappengine.exe") {
            conflicts.push("Razer Synapse".to_string());
        }
        DeviceInfo {
            id: physical_id.to_string(),
            adapter: Some(self.id().into()),
            name: "Razer Naga Pro".into(),
            vendor: "Razer".into(),
            kind: DeviceKind::Mouse,
            connection,
            vid: first.vid,
            pid: first.pid,
            firmware: None,
            identity: Identity::IdsOnly("Recognised by its USB ids. Mouse support arrives in Stage 6.".into()),
            battery: None,
            interfaces: cols.len(),
            conflicts,
            capabilities: capabilities(),
            layout: None,
        }
    }
}

pub fn capabilities() -> Capabilities {
    use Support::*;
    let captured = Some("Protocol captured from Razer Synapse on this mouse. Arrives in Stage 6.");
    let later = Some("Not yet captured. Arrives in Stage 6.");
    Capabilities {
        pages: vec![
            page("customize", "CUSTOMIZE"),
            page("performance", "PERFORMANCE"),
            page("lighting", "LIGHTING"),
            page("power", "POWER"),
            page("calibration", "CALIBRATION"),
        ],
        features: vec![
            feature("keys.remap", "customize", "Button assignment", NotImplemented, captured),
            feature("keys.hypershift", "customize", "Hypershift layer", NotImplemented, later),
            feature("keys.side_plate", "customize", "Side plate layouts (2, 6, 12 buttons)", NotImplemented, later),
            feature("keys.macro", "customize", "Macros", NotImplemented, later),
            feature("performance.dpi_stages", "performance", "Sensitivity stages", NotImplemented, captured),
            feature("performance.polling", "performance", "Polling rate", NotImplemented, captured),
            feature("lighting.brightness", "lighting", "Brightness", NotImplemented, captured),
            feature("lighting.live", "lighting", "Lighting effects (software-rendered)", NotImplemented,
                Some("Synapse renders every effect on this mouse as live frames; Peripheral Studio will do the same. Arrives in Stage 6.")),
            feature("power.sleep", "power", "Sleep timer", NotImplemented, captured),
            feature("power.low_battery", "power", "Low power mode threshold", NotImplemented, captured),
            feature("power.battery", "power", "Battery level", NotVerified, Some("Battery query not yet verified on this mouse.")),
            feature("calibration.surface", "calibration", "Surface calibration and lift-off", NotImplemented, later),
        ],
    }
}
