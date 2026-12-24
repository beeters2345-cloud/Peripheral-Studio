//! Devices that describe their own lights and have no definition: the standard lighting interface
//! (HID LampArray) and the lighting controllers built into laptops.
//!
//! Latest Release only. Until the owner allows it the interface is only recognised; then the
//! device is asked to describe its lights, and that description becomes its drawing.

use ps_core::{Capabilities, Collection, DeviceInfo, DeviceKind, Identity, LightingModel, ProbeContext, Support, feature, page};
use ps_drivers::{lamparray, laptop};

use crate::{ReadLamps, ReadLaptop};

pub fn describe(info: &mut DeviceInfo, cols: &[Collection], ctx: &ProbeContext, read: ReadLamps, read_laptop: ReadLaptop) {
    if !ps_drivers::experimental() {
        return;
    }
    // The standard interface is preferred: it is public and the device draws itself exactly.
    let standard = lamparray::collection(cols).is_some();
    let built_in = laptop::find(cols).map(|(k, _)| k).filter(|_| !standard);
    if !standard && built_in.is_none() {
        return;
    }
    let id = match built_in {
        Some(k) => laptop::adapter_id(k, info.vid, info.pid),
        None => lamparray::adapter_id(info.vid, info.pid),
    };
    if let Some(k) = built_in {
        info.vendor = k.vendor().into();
    }
    if built_in.is_some() || !crate::generic::is_external(&info.id) {
        info.name = "Built-in lighting".into();
    }
    let note = if built_in.is_some() { "A lighting controller built into the laptop. Experimental: built from public documentation and not yet tested on this laptop." } else { "This device follows the standard lighting interface (Windows Dynamic Lighting) and describes its own lights. Experimental: not yet tested on this device." };
    info.capabilities.features = vec![feature("lamp-array", "lighting", if standard { "Lighting (standard interface)" } else { "Lighting (laptop controller)" }, Support::NotVerified, Some(note))];
    info.adapter = Some(id.clone());
    info.support = ps_core::SupportLevel::Untested;
    if !ctx.permitted(&id) {
        info.identity = Identity::IdsOnly("Has a lighting interface that Peripheral Studio can try (Settings → Hardware tests). Nothing is sent until you allow it.".into());
        return;
    }
    let busy: Vec<String> = ps_drivers::adapter::CONFLICTS.iter().filter(|(v, exe, _)| (v.is_empty() || *v == info.vendor) && ctx.running(exe)).map(|(_, _, n)| n.to_string()).collect();
    if !busy.is_empty() || !ctx.allow_probe {
        info.identity = Identity::Deferred("The lights are read after the other lighting program is closed.".into());
        info.conflicts = busy;
        return;
    }
    let described = match built_in {
        Some(_) => read_laptop(cols).map(|d| (d.device_kind(), d.layout)),
        None => read(cols).map(|d| (d.device_kind(), d.layout())),
    };
    let (kind, layout) = match described {
        Ok(d) => d,
        Err(e) => {
            // Not `Deferred`: that would ask again every few seconds.
            info.identity = Identity::Mismatch(format!("The lights could not be read ({e}). Reconnect the device, or use Settings → Diagnostics → Retry."));
            return;
        }
    };
    if kind != DeviceKind::Other {
        info.kind = kind;
    }
    // A keyboard drawing needs key units; anything else is drawn as zones.
    if info.kind == DeviceKind::Keyboard && kind != DeviceKind::Keyboard {
        info.kind = DeviceKind::Other;
    }
    info.lighting = Some(if info.kind == DeviceKind::Keyboard && layout.keys.len() > 20 { LightingModel::PerKeyRgb } else { LightingModel::ZoneRgb });
    info.identity = Identity::Confirmed(format!("{} lights{}. Experimental: volatile colours only, not yet tested on this device.", layout.keys.len(), if standard { ", described by the device itself" } else { "" }));
    info.notices = vec![
        ps_devices::EXPERIMENTAL_NOTICE.into(),
        built_in.map_or("Windows can control this device too. If its lights do not follow, turn off Settings → Personalisation → Dynamic Lighting for it.", |k| k.notice()).into(),
    ];
    info.layout = Some(layout);
    info.capabilities = Capabilities {
        pages: vec![page("lighting", "LIGHTING"), page("studio", "CHROMA STUDIO"), page("calibration", "CALIBRATION")],
        features: vec![feature("lighting.live", "lighting", "Lighting effects (software-rendered, volatile)", Support::NotVerified, Some(note)), info.capabilities.features[0].clone()],
    };
}
