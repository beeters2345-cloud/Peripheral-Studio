//! Recognises devices driven by the experimental direct-colour layer. Describing one never opens
//! it: names come from USB ids, product strings and the interfaces Windows lists.

use ps_core::{Adapter, Collection, Connection, DeviceInfo, DeviceKind, Identity, LightingModel, ProbeContext};
use ps_devices::Definition;

use crate::direct;

pub const ADAPTER: &str = "direct";

/// Software that drives the same devices: vendor name, process, shown name.
pub const CONFLICTS: &[(&str, &str, &str)] = &[
    ("", "openrgb.exe", "OpenRGB"),
    ("", "signalrgb.exe", "SignalRGB"),
    ("ASUS", "armourycrate.exe", "Armoury Crate"),
    ("ASUS", "ghelper.exe", "G-Helper"),
    ("Cooler Master", "masterplus.exe", "MasterPlus"),
    ("Corsair", "icue.exe", "iCUE"),
    ("HyperX", "ngenuity2.exe", "NGENUITY"),
    ("Dell", "awcc.exe", "Alienware Command Center"),
    ("Lenovo", "lenovovantage.exe", "Lenovo Vantage"),
    ("Lenovo", "lenovovantageservice.exe", "Lenovo Vantage"),
    ("Lenovo", "legionspace.exe", "Legion Space"),
    ("MSI", "steelseriesggclient.exe", "SteelSeries GG"),
    ("MSI", "steelseriesengine.exe", "SteelSeries Engine"),
    ("Logitech", "lghub_agent.exe", "Logitech G HUB"),
    ("Roccat", "roccat_swarm_monitor.exe", "ROCCAT Swarm"),
    ("SteelSeries", "steelseriesggclient.exe", "SteelSeries GG"),
    ("SteelSeries", "steelseriesengine.exe", "SteelSeries Engine"),
];

fn candidates(c: &Collection) -> Vec<&'static Definition> {
    ps_devices::lookup_product(c.vid, c.pid, &c.product).into_iter().filter(|d| d.direct().is_some()).collect()
}

pub struct DirectColour;

impl Adapter for DirectColour {
    fn id(&self) -> &'static str {
        ADAPTER
    }

    fn claims(&self, vid: u16, pid: u16) -> bool {
        ps_devices::lookup(vid, pid).iter().any(|d| d.direct().is_some() && d.usb.iter().any(|u| u.ids() == Some((vid, pid)) && !u.generic))
    }

    fn claims_collection(&self, c: &Collection) -> bool {
        !candidates(c).is_empty()
    }

    fn describe(&self, physical_id: &str, cols: &[Collection], ctx: &ProbeContext) -> DeviceInfo {
        let first = cols.iter().find(|c| !candidates(c).is_empty()).unwrap_or(&cols[0]);
        let mut found = candidates(first);
        if found.is_empty() {
            found = ps_devices::lookup(first.vid, first.pid);
        }
        let chosen = ctx.chosen(first.vid, first.pid).and_then(|id| found.iter().copied().find(|d| d.id == id));
        let def = chosen.or_else(|| found.first().copied()).expect("claimed devices have a definition");
        let alternatives = found.iter().filter(|d| d.id != def.id).map(|d| d.id.clone()).collect();
        let connection = def.matches(first.vid, first.pid).map(|u| u.connection).unwrap_or(Connection::Wired);
        let mut i = ps_devices::detection_info(def, physical_id, first, cols.len(), connection, alternatives);
        let p = def.direct().expect("a direct definition");
        let known = format!("Recognised as the {} {}.", def.vendor, def.model);
        if !def.soft_lighting() {
            return i;
        }
        if !crate::experimental() {
            i.identity = Identity::IdsOnly(format!("{known} Its experimental lighting driver is part of the Latest Release version only. Nothing is sent to it."));
            return i;
        }
        if !p.works_over(connection) {
            i.identity = Identity::IdsOnly(format!("{known} Lighting is available over the cable only. Nothing is sent to it on this connection."));
            return i;
        }
        i.conflicts = CONFLICTS.iter().filter(|(v, exe, _)| (v.is_empty() || *v == def.vendor) && ctx.running(exe)).map(|(_, _, n)| n.to_string()).collect();
        i.identity = direct::identity(def, cols, ctx.permitted.contains(&def.id));
        i.capabilities = ps_devices::soft_capabilities(def);
        i.notices.push(ps_devices::EXPERIMENTAL_NOTICE.into());
        i.lighting = Some(if i.kind == DeviceKind::Keyboard && i.layout.as_ref().is_some_and(|l| l.keys.len() > 20) { LightingModel::PerKeyRgb } else { LightingModel::ZoneRgb });
        i
    }
}
