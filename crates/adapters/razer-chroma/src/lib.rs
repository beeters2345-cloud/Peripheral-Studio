//! Generic Razer mouse and mousepad adapter, driven by the device database (`ps-devices`).
//!
//! Every Razer product with a `razer` protocol entry is claimed here; the Naga Pro keeps its own
//! verified adapter. One implementation serves every model: the definition supplies the
//! transaction id, frame form and size, DPI range, polling rates and battery support, and the
//! drawing and LED map come from the same definition.
//!
//! Safety, in order:
//! 1. Nothing is sent until the owner permits this model (Settings → Hardware tests). Before
//!    that the device is recognised by its USB ids only.
//! 2. The first contact is a read-only firmware query; a device that does not answer as a Razer
//!    device is left alone.
//! 3. The allow-list (`protocol::Command::allowed`) refuses everything except reads, volatile
//!    custom frames and the DPI and polling writes, which are only sent on an explicit user action.
//! 4. Detection-only and unsupported definitions are never opened.

pub mod device;
pub mod protocol;
pub mod sim;

use ps_core::{
    Adapter, Capabilities, Collection, Connection, DeviceInfo, Error, Identity, LightingModel, ProbeContext, Result, Support, feature, page,
};
use ps_devices::{Definition, FeatureStatus, RazerFrame, RazerParams};
use ps_hid::FeatureChannel;

pub use device::{FrameResult, Io, Razer, Timing};

pub const VID: u16 = 0x1532;
/// The adapter's id in discovery. Each device reports its own definition id as its adapter, so
/// permissions, profiles and calibration stay per model.
pub const ADAPTER: &str = "razer-chroma";


/// The database entry for these ids that this adapter drives (Razer protocol), if any.
pub fn definition_for(vid: u16, pid: u16) -> Option<&'static Definition> {
    ps_devices::lookup(vid, pid).into_iter().find(|d| d.razer().is_some())
}

/// Whether an adapter id (as reported in `DeviceInfo::adapter`) is a model driven here.
pub fn is_model(adapter: &str) -> bool {
    ps_devices::get(adapter).is_some_and(|d| d.razer().is_some())
}

/// The control collection the definition names (interface, usage page, usage).
pub fn control_collection<'a>(params: &RazerParams, cols: &'a [Collection]) -> Result<&'a Collection> {
    let [iface, page, usage] = params.control;
    for [i, pg, u] in std::iter::once(params.control).chain(params.alt_control.iter().copied()) {
        let mut it = cols.iter().filter(|c| c.vid == VID && c.interface == i32::from(i) && c.usage_page == pg && c.usage == u);
        match (it.next(), it.next()) {
            (Some(c), None) => return Ok(c),
            (None, _) => continue,
            (Some(_), Some(_)) => return Err(Error::Hid("more than one Razer control interface found".into())),
        }
    }
    Err(Error::Hid(format!("the control interface (interface {iface}, usage {page:04X}:{usage:04X}) is not present")))
}

/// Opens the device and runs the read-only identity check.
pub fn open_verified(def: &Definition, connection: Connection, cols: &[Collection]) -> Result<(Razer<FeatureChannel>, String)> {
    let params = def.razer().ok_or_else(|| Error::Unsupported(format!("{} is not a Razer-protocol device", def.model)))?;
    if !def.offered() {
        return Err(Error::Unsupported(format!("{} is detection only", def.model)));
    }
    let c = control_collection(params, cols)?;
    let bus = ps_hid::bus(&c.physical_id);
    let _bus = bus.lock();
    let ch = FeatureChannel::open(&c.path)?;
    let mut r = Razer::new(ch, params.clone(), Timing::for_params(params, connection));
    let fw = r.firmware()?;
    Ok((r, fw))
}

/// The lighting model a definition offers (none without a custom frame or zones).
pub fn lighting_model(def: &Definition) -> Option<LightingModel> {
    let r = def.razer()?;
    (r.frame != RazerFrame::None && (!def.zones.is_empty() || !def.keyboards.is_empty()) && def.offered()).then_some(LightingModel::ZoneRgb)
}

fn support(def: &Definition, id: &str) -> (Support, Option<String>) {
    let note = def.features.get(id).and_then(|f| f.note.clone());
    let s = match def.feature(id) {
        Some(FeatureStatus::Verified) => Support::Hardware,
        Some(FeatureStatus::Unverified) => Support::NotVerified,
        Some(FeatureStatus::Unsupported) => Support::PhysicallyUnsupported,
        Some(FeatureStatus::NotImplemented) | None => Support::NotImplemented,
    };
    (s, note)
}

pub fn capabilities(def: &Definition) -> Capabilities {
    let mut pages = Vec::new();
    let has = |id: &str| matches!(def.feature(id), Some(FeatureStatus::Verified | FeatureStatus::Unverified));
    if lighting_model(def).is_some() {
        pages.push(page("lighting", "LIGHTING"));
        pages.push(page("studio", "CHROMA STUDIO"));
    }
    if has("dpi") || has("polling") {
        pages.push(page("performance", "PERFORMANCE"));
    }
    if has("battery") {
        pages.push(page("power", "POWER"));
    }
    if lighting_model(def).is_some() {
        pages.push(page("calibration", "CALIBRATION"));
    }
    let mut features = Vec::new();
    let mut add = |id: &str, page_id: &str, label: &str, key: &str| {
        let (s, note) = support(def, key);
        features.push(feature(id, page_id, label, s, note.as_deref()));
    };
    add("lighting.live", "lighting", "Lighting effects (software-rendered, volatile)", "lighting");
    add("performance.dpi", "performance", "Sensitivity (DPI)", "dpi");
    add("performance.dpi_stages", "performance", "Sensitivity stages", "dpi_stages");
    add("performance.polling", "performance", "Polling rate", "polling");
    add("power.battery", "power", "Battery level and charging", "battery");
    add("keys.remap", "customize", "Button assignment", "remap");
    add("keys.macro", "customize", "Macros", "macros");
    Capabilities { pages, features }
}

pub struct RazerChroma;

impl Adapter for RazerChroma {
    fn id(&self) -> &'static str {
        ADAPTER
    }

    fn claims(&self, vid: u16, pid: u16) -> bool {
        vid == VID && definition_for(vid, pid).is_some()
    }

    fn describe(&self, physical_id: &str, cols: &[Collection], ctx: &ProbeContext) -> DeviceInfo {
        let first = &cols[0];
        let def = definition_for(first.vid, first.pid).expect("claimed ids have a definition");
        let connection = def.matches(first.vid, first.pid).map(|u| u.connection).unwrap_or(Connection::Wired);
        let mut conflicts = Vec::new();
        if ctx.running("razerappengine.exe") {
            conflicts.push("Razer Synapse".to_string());
        }
        let alternatives: Vec<String> = ps_devices::lookup(first.vid, first.pid).iter().filter(|d| d.id != def.id).map(|d| d.id.clone()).collect();
        let mut firmware = None;
        let mut battery = None;
        let mut unit = None;
        let identity = if def.controllable() && !def.offered() {
            Identity::IdsOnly(format!(
                "Recognised as the {} {}. Its experimental lighting driver is part of the Latest Release version only. Nothing is sent to it.",
                def.vendor, def.model
            ))
        } else if !def.offered() {
            Identity::IdsOnly(format!(
                "Recognised by its USB ids. {} is detection only: there is not enough reliable protocol information to control it safely, so nothing is sent to it.",
                def.model
            ))
        } else if !conflicts.is_empty() {
            Identity::Deferred("Razer Synapse is running and drives this device. Quit Synapse to let Peripheral Studio check it.".into())
        } else if !ctx.permitted(&def.id) {
            Identity::IdsOnly(format!(
                "Recognised by its USB ids. Support for the {} is built from documented protocols and awaits your permission for the first hardware test (Settings → Hardware tests).",
                def.model
            ))
        } else {
            match open_verified(def, connection, cols) {
                Ok((mut r, fw)) => {
                    firmware = Some(fw.clone());
                    let bus = ps_hid::bus(cols.first().map_or("", |c| &c.physical_id));
                    let _bus = bus.lock();
                    unit = r.serial();
                    if def.razer().is_some_and(|p| p.battery) {
                        battery = r.battery().ok().map(|(b, _)| b);
                    }
                    Identity::Confirmed(format!("{} answered the firmware query ({fw})", def.model))
                }
                Err(Error::NotResponding(m)) => Identity::Deferred(m),
                Err(Error::Reply(m)) => Identity::Mismatch(format!("{m}: treated as unsupported, read-only")),
                Err(e) => Identity::Deferred(format!("Identity check could not run: {e}")),
            }
        };
        let name = match connection {
            Connection::Receiver => format!("{} {} (HyperSpeed)", def.vendor, def.model),
            Connection::Bluetooth => format!("{} {} (Bluetooth)", def.vendor, def.model),
            Connection::Wired => format!("{} {}", def.vendor, def.model),
        };
        DeviceInfo {
            id: physical_id.to_string(),
            adapter: Some(def.id.clone()),
            name,
            vendor: def.vendor.clone(),
            kind: def.kind.core(),
            connection,
            vid: first.vid,
            pid: first.pid,
            firmware,
            identity,
            battery,
            interfaces: cols.len(),
            conflicts,
            notices: if def.experimental && def.offered() { vec![ps_devices::EXPERIMENTAL_NOTICE.into()] } else { Vec::new() },
            capabilities: capabilities(def),
            layout: ps_devices::layout(def),
            lighting: lighting_model(def),
            definition: Some(def.id.clone()),
            alternatives,
            support: Default::default(),
            serial: None,
            twin: None,
            unit,
            physical: None,
            standby: Vec::new(),
        }
    }
}

#[cfg(test)]
mod tests;
