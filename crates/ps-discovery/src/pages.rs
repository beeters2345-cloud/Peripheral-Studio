//! Adds what the button registry knows to a device's pages: buttons, on-board settings and the
//! connections of the physical device. One place for every driver.

use ps_core::{Connection, DeviceInfo, Support, feature, page};
use ps_remap::registry::{Evidence, Setting, model};

fn support(e: Evidence) -> Support {
    match e {
        Evidence::HardwareVerified => Support::Hardware,
        Evidence::ProtocolVerified | Evidence::SimulationTested | Evidence::Experimental => Support::NotVerified,
        Evidence::Unsupported => Support::NotImplemented,
    }
}

pub fn complete(d: &mut DeviceInfo) {
    let caps = &mut d.capabilities;
    if let Some(m) = d.definition.as_deref().and_then(model) {
        let best = m.best();
        if best != Evidence::Unsupported {
            caps.pages.retain(|p| p.id != "customize");
            caps.pages.insert(0, page("customize", "CUSTOMIZE"));
        }
        let here = m.buttons_on(d.connection);
        let (s, note) = match (best, here) {
            (Evidence::Unsupported, _) => (Support::NotImplemented, "No confirmed description of this model's button commands is known.".to_string()),
            (_, Evidence::Unsupported) => (
                if d.connection == Connection::Bluetooth { Support::RequiresWired } else { Support::NotImplemented },
                "Buttons cannot be assigned over this connection. Your assignments are kept and applied over the cable or receiver.".to_string(),
            ),
            (_, Evidence::Experimental) => (support(here), "Worked out from a related model and not confirmed on this one. Off until you allow it on the Customize page.".to_string()),
            _ => (support(here), "From a documented protocol; not yet tested on a real mouse by this project.".to_string()),
        };
        caps.features.retain(|f| f.id != "keys.remap" && f.id != "keys.hypershift");
        caps.features.push(feature("keys.remap", "customize", "Button assignment", s, Some(&note)));
        if best != Evidence::Unsupported {
            caps.features.push(feature("keys.hypershift", "customize", "Second layer (hold a button)", s, None));
        }
        for (setting, id, p, label, title) in [
            (Setting::DpiStages, "performance.dpi_stages", "performance", "Sensitivity stages", "PERFORMANCE"),
            (Setting::Polling, "performance.polling", "performance", "Polling rate", "PERFORMANCE"),
            (Setting::Sleep, "power.sleep", "power", "Sleep timer", "POWER"),
            (Setting::LowBattery, "power.low_battery", "power", "Low power mode threshold", "POWER"),
        ] {
            if m.settings.contains(&setting) {
                let here = m.setting_on(setting, d.connection);
                let s = if here == Evidence::Unsupported { Support::RequiresWired } else { support(here) };
                caps.features.retain(|f| f.id != id);
                caps.features.push(feature(id, p, label, s, Some("From a documented protocol; not yet tested on a real mouse by this project.")));
                if !caps.pages.iter().any(|x| x.id == p) {
                    caps.pages.push(page(p, title));
                }
            }
        }
    }
    if d.physical.is_some() && !caps.pages.iter().any(|p| p.id == "connections") {
        caps.pages.push(page("connections", "CONNECTIONS"));
    }
}
