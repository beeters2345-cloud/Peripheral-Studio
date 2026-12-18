//! Recognises products from the device database that no protocol adapter drives (detection
//! only: the F75 Max and other AULA SONiX keyboards). They are shown with their drawing and an
//! explanation, and nothing is ever sent to them: `describe` does not open the device.

use ps_core::{Adapter, Collection, Connection, DeviceInfo, ProbeContext};
use ps_devices::{Definition, Protocol, detection_info as describe_detection_only};

pub const ADAPTER: &str = "database-detect";

/// Definitions this adapter recognises for one collection: detection-only entries whose ids
/// and product string match.
fn candidates(c: &Collection) -> Vec<&'static Definition> {
    ps_devices::lookup_product(c.vid, c.pid, &c.product).into_iter().filter(|d| matches!(d.protocol, Protocol::None)).collect()
}

pub struct DatabaseDetect;

impl Adapter for DatabaseDetect {
    fn id(&self) -> &'static str {
        ADAPTER
    }

    fn claims(&self, vid: u16, pid: u16) -> bool {
        // Only ids that never need a product string; shared ids go through `claims_collection`.
        ps_devices::lookup(vid, pid).iter().any(|d| matches!(d.protocol, Protocol::None) && d.usb.iter().any(|u| u.ids() == Some((vid, pid)) && !u.generic))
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
        let alternatives = if found.len() > 1 { found.iter().filter(|d| d.id != def.id).map(|d| d.id.clone()).collect() } else { Vec::new() };
        let connection = def.matches(first.vid, first.pid).map(|u| u.connection).unwrap_or(Connection::Wired);
        describe_detection_only(def, physical_id, first, cols.len(), connection, alternatives)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn col(vid: u16, pid: u16, product: &str) -> Collection {
        Collection {
            path: "p".into(), vid, pid, release: 0x100, interface: 3, usage_page: 0xFF13, usage: 1,
            product: product.into(), manufacturer: String::new(), serial: String::new(), physical_id: "usb9".into(),
        }
    }

    #[test]
    fn sonix_keyboards_without_a_driver_are_recognised_by_product_string_only() {
        assert!(DatabaseDetect.claims_collection(&col(0x0C45, 0x800A, "AULA-F108Pro")));
        assert!(!DatabaseDetect.claims_collection(&col(0x0C45, 0x800A, "USB Keyboard")), "unknown SONiX keyboards are left alone");
        assert!(!DatabaseDetect.claims(0x0C45, 0x800A), "never on ids alone");
        let d = DatabaseDetect.describe("usb9", &[col(0x0C45, 0x800A, "AULA-F108Pro")], &ProbeContext::default());
        assert_eq!(d.definition.as_deref(), Some("aula-f108-pro"));
        assert_eq!(d.lighting, None);
        assert!(!d.identity.allows_writes());
    }

    #[test]
    fn the_f75_max_now_has_its_own_driver() {
        assert!(!DatabaseDetect.claims_collection(&col(0x0C45, 0x800A, "AULA F75Max")), "aula-sonix drives it");
        assert!(aula_sonix::AulaSonix.claims_collection(&col(0x0C45, 0x800A, "AULA F75Max")));
        let d = aula_sonix::AulaSonix.describe("usb9", &[col(0x0C45, 0x800A, "AULA F75Max")], &ProbeContext::default());
        assert_eq!(d.adapter.as_deref(), Some("aula-f75-max"));
        assert_eq!(d.lighting, Some(ps_core::LightingModel::PerKeyRgb));
        // No probe allowed in this context: the identity waits, so nothing can be written yet.
        assert!(!d.identity.allows_writes());
        let l = d.layout.expect("drawn");
        assert!(l.art.unwrap().parts.iter().any(|p| p.kind == "screen"));
        assert!(l.keys.iter().all(|k| k.led.is_some()), "every key has its LED");
    }

    #[test]
    fn apple_ids_are_never_claimed() {
        assert!(!DatabaseDetect.claims(0x05AC, 0x024F));
        assert!(!DatabaseDetect.claims_collection(&col(0x05AC, 0x024F, "Apple Keyboard")));
    }

    #[test]
    fn razer_and_adapter_devices_are_not_claimed_here() {
        assert!(!DatabaseDetect.claims(0x1532, 0x00AF));
        assert!(!DatabaseDetect.claims(0x1532, 0x008F));
        assert!(!DatabaseDetect.claims(0x258A, 0x010C));
    }
}
