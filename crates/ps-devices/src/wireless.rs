//! What the ids a wireless receiver reports stand for (Logitech and ASUS receivers; Corsair
//! receivers report the USB id itself). Written by `tools/devices/export_wireless.py`; read only
//! when a receiver has answered.

const TABLE: &str = include_str!("../wireless.tsv");

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Paired {
    pub vendor: &'static str,
    /// Every product with this id when several share it ("A or B").
    pub model: &'static str,
    pub kind: &'static str,
    /// Definition of the model, when there is one and the id is one product.
    pub definition: Option<&'static str>,
}

pub fn lookup(vid: u16, wireless_id: u16) -> Option<Paired> {
    let key = format!("{vid:04X}\t{wireless_id:04X}\t");
    let mut f = TABLE.lines().find_map(|l| l.strip_prefix(&key))?.split('\t');
    Some(Paired { vendor: f.next()?, model: f.next()?, kind: f.next()?, definition: f.next().filter(|d| !d.is_empty()) })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_line_is_complete_and_unique_and_names_a_real_definition() {
        let mut seen = std::collections::BTreeSet::new();
        for l in TABLE.lines() {
            let f: Vec<&str> = l.split('\t').collect();
            assert_eq!(f.len(), 6, "{l}");
            assert!(seen.insert((f[0], f[1])), "{l}");
            assert!(!f[2].is_empty() && !f[3].is_empty(), "{l}");
            let p = lookup(u16::from_str_radix(f[0], 16).unwrap(), u16::from_str_radix(f[1], 16).unwrap()).unwrap();
            if let Some(d) = p.definition {
                assert!(crate::get(d).is_some(), "{l}");
            }
        }
        assert_eq!(lookup(0x046D, 0x407F).unwrap().definition, Some("logitech-g502-wireless-gaming-mouse"));
        assert_eq!(lookup(0x046D, 0xFFFF), None);
    }
}
