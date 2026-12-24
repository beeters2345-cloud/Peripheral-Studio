//! Shows the devices behind a wireless receiver instead of the receiver itself.
//!
//! Latest Release only, and only after the owner allowed it: the receiver is asked one read-only
//! question. The answer is kept until the receiver or the permission changes; nothing is polled.

use ps_core::{Collection, Connection, DeviceInfo, DeviceKind, Identity, ProbeContext, Support, SupportLevel, feature};
use ps_drivers::receivers::family;

use crate::AskReceiver;

/// Describes what a receiver is, and returns the devices behind it once it has been asked.
pub fn describe(info: &mut DeviceInfo, cols: &[Collection], ctx: &ProbeContext, ask: AskReceiver) -> Option<Vec<DeviceInfo>> {
    let f = family(info.vid, info.pid)?;
    info.kind = DeviceKind::Receiver;
    info.connection = Connection::Receiver;
    info.vendor = f.vendor().into();
    if !info.name.to_ascii_lowercase().contains("receiver") {
        info.name = format!("{} wireless receiver", f.vendor());
    }
    let why = "This receiver can serve several products, so its USB id does not tell which mouse or keyboard you use.";
    if !ps_drivers::experimental() {
        info.identity = Identity::IdsOnly(format!("{why} Connect the device with its cable to use it. Nothing is sent to the receiver."));
        return None;
    }
    info.capabilities.features.push(feature(f.permission(), "about", "Paired devices", Support::NotVerified, Some("Asks the receiver which devices are paired with it. Read-only and experimental.")));
    if !ctx.permitted(f.permission()) {
        info.identity = Identity::IdsOnly(format!("{why} Peripheral Studio can ask the receiver (Settings → Hardware tests). Nothing is sent until you allow it."));
        return None;
    }
    let busy: Vec<&str> = ps_drivers::adapter::CONFLICTS.iter().filter(|(v, exe, _)| (v.is_empty() || *v == f.vendor()) && ctx.running(exe)).map(|(_, _, n)| *n).collect();
    if !busy.is_empty() || !ctx.allow_probe {
        info.identity = Identity::Deferred(format!("The receiver is asked after {} is closed.", if busy.is_empty() { "the check".into() } else { busy.join(" and ") }));
        info.conflicts = busy.iter().map(|b| b.to_string()).collect();
        return None;
    }
    let list = match ask(f, cols) {
        Ok(l) => l,
        Err(e) => {
            // Not `Deferred`: that would ask again every few seconds. Reconnecting or Retry asks again.
            info.identity = Identity::IdsOnly(format!("The receiver could not be asked ({e}). Reconnect it, or use Settings → Diagnostics → Retry."));
            return None;
        }
    };
    if list.is_empty() {
        info.identity = Identity::IdsOnly("The receiver named no paired device. Wake the device, then use Settings → Diagnostics → Retry.".into());
        return None;
    }
    Some(list.iter().map(|p| child(info, p)).collect())
}

fn child(receiver: &DeviceInfo, p: &ps_drivers::receivers::Paired) -> DeviceInfo {
    let mut d = receiver.clone();
    d.id = format!("{}#{}", receiver.id, p.slot);
    d.adapter = None;
    // Corsair and ASUS receivers report ids that are also USB ids; Logitech's are their own.
    let usb = matches!(p.vid, 0x1B1C | 0x0B05);
    let (name, kind, definition) = match ps_devices::wireless::lookup(p.vid, p.id) {
        Some(w) => (format!("{} {}", w.vendor, w.model), w.kind, w.definition.map(str::to_string)),
        None => match (ps_devices::lookup(p.vid, p.id).as_slice(), ps_devices::catalog::lookup(p.vid, p.id)) {
            ([one], _) if usb => (format!("{} {}", one.vendor, one.model), kind_name(one.kind.core()), Some(one.id.clone())),
            (_, Some(k)) if usb && !k.model.is_empty() => (format!("{} {}", k.vendor, k.model), k.kind, None),
            _ => match &p.name {
                Some(n) => (format!("{} {n}", receiver.vendor), "other", None),
                None => (format!("{} wireless device ({:04X})", receiver.vendor, p.id), "other", None),
            },
        },
    };
    d.support = if definition.is_some() || !name.contains("wireless device") { SupportLevel::Known } else { SupportLevel::Unknown };
    d.name = name;
    d.kind = match kind {
        "keyboard" => DeviceKind::Keyboard,
        "mouse" => DeviceKind::Mouse,
        "mousepad" => DeviceKind::Mousepad,
        _ => DeviceKind::Other,
    };
    d.definition = definition;
    let why = "Paired with the receiver; it may be asleep. Lighting over this receiver is not available yet: use the cable for lighting.";
    d.identity = Identity::IdsOnly(why.into());
    d.layout = d.definition.as_deref().and_then(ps_devices::get).and_then(ps_devices::layout);
    d.capabilities.features = vec![feature("lighting.live", "lighting", "Lighting", Support::RequiresWired, Some(why))];
    d
}

fn kind_name(k: DeviceKind) -> &'static str {
    match k {
        DeviceKind::Keyboard => "keyboard",
        DeviceKind::Mouse => "mouse",
        DeviceKind::Mousepad => "mousepad",
        _ => "other",
    }
}
