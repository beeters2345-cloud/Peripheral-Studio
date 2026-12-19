//! AULA keyboards with the SONiX controller that have a documented live frame: the F75 Max.
//!
//! Recognition: USB ids 0C45:800A are shared by several SONiX keyboards (F75 Max, F108 Pro, S75
//! Pro, F98 Pro), so the USB product string must name the model, as the official app and the
//! reference driver check. The configuration collection is usage page 0xFF13, usage 1, with a
//! 64-byte feature report.
//!
//! Control: live per-LED frames only ([`device::Sonix`]). Nothing writes the keyboard's stored
//! lighting, keymap, macros or screen.

pub mod device;
pub mod protocol;

use std::sync::Mutex;

use ps_core::{Adapter, Collection, Connection, DeviceInfo, Error, Identity, LightingModel, ProbeContext, Result};
use ps_devices::{Definition, Protocol};
use ps_hid::FeatureChannel;

pub use device::{FrameResult, Sonix, Timing};

pub const OFFICIAL_APP: &str = "aula f75 max.exe";
pub const CONFIG_PAGE: u16 = 0xFF13;

pub static BUS: Mutex<()> = Mutex::new(());

/// Definitions this adapter drives for one collection: SONiX models whose ids and product match.
fn candidates(c: &Collection) -> Vec<&'static Definition> {
    ps_devices::lookup_product(c.vid, c.pid, &c.product).into_iter().filter(|d| matches!(d.protocol, Protocol::AulaSonix)).collect()
}

pub fn is_model(adapter: &str) -> bool {
    ps_devices::get(adapter).is_some_and(|d| matches!(d.protocol, Protocol::AulaSonix) && d.soft_lighting())
}

/// The LED indexes of a definition, in drawing order (each key's LED once).
pub fn leds(def: &Definition) -> Vec<u8> {
    let mut out = Vec::new();
    if let Some(l) = ps_devices::layout(def) {
        for k in &l.keys {
            if let Some(led) = k.led.and_then(|l| u8::try_from(l).ok())
                && !out.contains(&led)
            {
                out.push(led);
            }
        }
    }
    out
}

/// The configuration collection: usage page 0xFF13, usage 1, and a feature report of 64 bytes in
/// its descriptor.
pub fn config_collection(cols: &[Collection]) -> Result<&Collection> {
    let mut it = cols.iter().filter(|c| c.usage_page == CONFIG_PAGE && c.usage == 1);
    match (it.next(), it.next()) {
        (Some(c), None) => Ok(c),
        (None, _) => Err(Error::Hid("the 0xFF13 configuration collection is not present".into())),
        (Some(_), Some(_)) => Err(Error::Hid("more than one 0xFF13 configuration collection".into())),
    }
}

fn has_64_byte_feature(desc: &[u8]) -> bool {
    // Report Count 64 (95 40) and a Feature main item (B1 xx).
    desc.windows(2).any(|w| w == [0x95, 0x40]) && desc.contains(&0xB1)
}

/// Opens the configuration channel and checks its descriptor. No report is sent.
pub fn open(def: &Definition, cols: &[Collection]) -> Result<Sonix<FeatureChannel>> {
    if !is_model(&def.id) {
        return Err(Error::Unsupported(format!("{} is not a SONiX keyboard with live lighting", def.model)));
    }
    let c = config_collection(cols)?;
    if !def.matches_product(c.vid, c.pid, &c.product) {
        return Err(Error::Reply(format!("the USB product string {:?} is not the {}", c.product, def.model)));
    }
    let ch = FeatureChannel::open(&c.path)?;
    if !has_64_byte_feature(&ch.report_descriptor()?) {
        return Err(Error::Reply("the configuration collection has no 64-byte feature report".into()));
    }
    Sonix::new(ch, Timing::default(), leds(def))
}

pub struct AulaSonix;

pub const ADAPTER: &str = "aula-sonix";

impl Adapter for AulaSonix {
    fn id(&self) -> &'static str {
        ADAPTER
    }

    fn claims(&self, _vid: u16, _pid: u16) -> bool {
        // Never on ids alone: the ids are shared by several keyboards.
        false
    }

    fn claims_collection(&self, c: &Collection) -> bool {
        !candidates(c).is_empty()
    }

    fn describe(&self, physical_id: &str, cols: &[Collection], ctx: &ProbeContext) -> DeviceInfo {
        let first = cols.iter().find(|c| !candidates(c).is_empty()).unwrap_or(&cols[0]);
        let def = candidates(first).into_iter().next().expect("claimed collections have a definition");
        let mut i = ps_devices::detection_info(def, physical_id, first, cols.len(), Connection::Wired, Vec::new());
        if !def.soft_lighting() {
            return i;
        }
        let mut conflicts = Vec::new();
        if ctx.running(OFFICIAL_APP) {
            conflicts.push(format!("AULA {} app", def.model));
        }
        let identity = match config_collection(cols).and_then(|c| {
            if !ctx.allow_probe {
                return Ok(None);
            }
            let ch = FeatureChannel::open(&c.path)?;
            Ok(Some(has_64_byte_feature(&ch.report_descriptor()?)))
        }) {
            Ok(Some(true)) => Identity::Confirmed(format!(
                "AULA {} (USB product string {:?}, 0xFF13 configuration collection with a 64-byte feature report). Live per-key lighting only: nothing is written to its stored settings.",
                def.model, first.product
            )),
            Ok(Some(false)) => Identity::Mismatch("the configuration collection has no 64-byte feature report: treated as unsupported".into()),
            Ok(None) => Identity::Deferred("Identity check pending".into()),
            Err(e) => Identity::Deferred(format!("Identity check could not run: {e}")),
        };
        i.identity = identity;
        i.firmware = Some(format!("{:X}.{:02X}", first.release >> 8, first.release & 0xFF));
        i.capabilities = ps_devices::soft_capabilities(def);
        i.lighting = Some(LightingModel::PerKeyRgb);
        i.conflicts = conflicts;
        i
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn col(product: &str, page: u16) -> Collection {
        Collection {
            path: "p".into(), vid: 0x0C45, pid: 0x800A, release: 0x105, interface: 3, usage_page: page, usage: 1,
            product: product.into(), manufacturer: String::new(), serial: String::new(), physical_id: "usb9".into(),
        }
    }

    #[test]
    fn only_the_f75_max_product_is_claimed() {
        assert!(AulaSonix.claims_collection(&col("AULA F75Max", CONFIG_PAGE)));
        assert!(!AulaSonix.claims_collection(&col("AULA-F108Pro", CONFIG_PAGE)), "other SONiX keyboards stay detection only");
        assert!(!AulaSonix.claims(0x0C45, 0x800A), "never on ids alone");
    }

    #[test]
    fn the_f75_max_gets_every_key_led_once() {
        let def = ps_devices::get("aula-f75-max").unwrap();
        assert!(is_model(&def.id));
        let l = leds(def);
        assert_eq!(l.len(), 80);
        assert!(l.contains(&1) && l.contains(&103) && l.contains(&96), "Esc, Backspace and Fn");
        let mut u = l.clone();
        u.sort_unstable();
        u.dedup();
        assert_eq!(u.len(), l.len());
    }

    #[test]
    fn descriptor_check_wants_a_64_byte_feature_report() {
        assert!(has_64_byte_feature(&[0x06, 0x13, 0xFF, 0x09, 0x01, 0xA1, 0x01, 0x95, 0x40, 0xB1, 0x02, 0xC0]));
        assert!(!has_64_byte_feature(&[0x06, 0x13, 0xFF, 0x95, 0x20, 0xB1, 0x02]));
    }
}
