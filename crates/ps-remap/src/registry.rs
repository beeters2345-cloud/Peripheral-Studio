//! What each mouse can be told, and how that is known.
//!
//! `models.json` holds one entry per device-database id (`ps-devices`): the ids of its controls,
//! factory bindings where they are documented, and the evidence per connection. Generations of one
//! product line are separate entries; nothing is inherited between them.

use std::collections::{BTreeMap, HashMap};
use std::sync::OnceLock;

use ps_core::Connection;
use serde::{Deserialize, Serialize};

use crate::action::Binding;

/// How far a capability is proven. Ordered from strongest to weakest.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Evidence {
    /// Tested by this project on the real device.
    HardwareVerified,
    /// From a capture of the vendor's software, or confirmed on real hardware by other projects.
    ProtocolVerified,
    /// The commands are documented and work against the simulated mouse only.
    SimulationTested,
    /// Inferred from a related model. Off until the owner allows it.
    Experimental,
    Unsupported,
}

/// An interchangeable side plate, as the mouse reports it.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Panel {
    Two,
    Six,
    Twelve,
}

impl Panel {
    /// The value of the plate query (`00/B9`) and of the plate event. `None`: no plate fitted, or
    /// a value nobody has documented.
    pub fn from_code(c: u8) -> Option<Panel> {
        match c {
            0x01 => Some(Panel::Two),
            0x03 => Some(Panel::Twelve),
            0x04 => Some(Panel::Six),
            _ => None,
        }
    }

    /// The buttons that exist only on this plate.
    pub fn buttons(self) -> std::ops::RangeInclusive<u8> {
        match self {
            Panel::Two => 0x04..=0x05,
            Panel::Six => 0x50..=0x55,
            Panel::Twelve => 0x40..=0x4B,
        }
    }

    pub fn of(button: u8) -> Option<Panel> {
        [Panel::Two, Panel::Six, Panel::Twelve].into_iter().find(|p| p.buttons().contains(&button))
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Setting {
    DpiStages,
    Polling,
    Sleep,
    LowBattery,
}

/// One physical control.
#[derive(Debug, Clone, Serialize)]
pub struct Control {
    pub id: u8,
    /// Stable name used by the drawings.
    pub key: String,
    pub label: String,
    /// `top`, `wheel`, `side` or `bottom`.
    pub place: String,
    /// Present on this side plate only.
    pub panel: Option<Panel>,
    #[serde(skip)]
    pub factory: Option<Binding>,
}

#[derive(Debug, Clone, Serialize)]
pub struct Model {
    pub id: String,
    pub controls: Vec<Control>,
    #[serde(skip)]
    pub evidence: HashMap<Connection, Evidence>,
    /// Interchangeable plates that the mouse can report.
    pub panels: bool,
    /// Polling is set per on-board profile (`00/0E`) instead of globally (`00/05`).
    pub polling_per_slot: bool,
    /// Only the working copy takes effect at once.
    pub live_only: bool,
    pub settings: Vec<Setting>,
    pub note: String,
    pub sources: Vec<String>,
}

impl Model {
    pub fn control(&self, id: u8) -> Option<&Control> {
        self.controls.iter().find(|c| c.id == id)
    }

    pub fn factory(&self, id: u8) -> Option<Binding> {
        self.control(id)?.factory
    }

    /// Evidence for button assignments on this connection.
    pub fn buttons_on(&self, c: Connection) -> Evidence {
        if self.controls.is_empty() { Evidence::Unsupported } else { self.evidence.get(&c).copied().unwrap_or(Evidence::Unsupported) }
    }

    /// Whether a command for buttons may be sent on this connection at all.
    pub fn buttons_allowed(&self, c: Connection, experimental: bool) -> bool {
        allowed(self.buttons_on(c), experimental)
    }

    /// The best connection for button assignments.
    pub fn best(&self) -> Evidence {
        self.evidence.values().copied().min().filter(|_| !self.controls.is_empty()).unwrap_or(Evidence::Unsupported)
    }

    /// Evidence for a setting. Nothing here works over Bluetooth: those mice use another protocol.
    pub fn setting_on(&self, s: Setting, c: Connection) -> Evidence {
        if c == Connection::Bluetooth || !self.settings.contains(&s) {
            Evidence::Unsupported
        } else {
            Evidence::ProtocolVerified
        }
    }
}

pub fn allowed(e: Evidence, experimental: bool) -> bool {
    e < Evidence::Experimental || (e == Evidence::Experimental && experimental)
}

#[derive(Deserialize)]
struct RawControl {
    id: String,
    key: String,
    label: String,
    place: String,
    #[serde(default)]
    factory: Option<String>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct RawModel {
    id: String,
    buttons: String,
    evidence: BTreeMap<String, Evidence>,
    #[serde(default)]
    factory: BTreeMap<String, String>,
    #[serde(default)]
    labels: BTreeMap<String, String>,
    #[serde(default)]
    panels: bool,
    #[serde(default)]
    polling: String,
    #[serde(default)]
    live_only: bool,
    #[serde(default)]
    settings: Vec<Setting>,
    #[serde(default)]
    note: String,
    sources: Vec<String>,
}

#[derive(Deserialize)]
struct Raw {
    controls: Vec<RawControl>,
    models: Vec<RawModel>,
}

fn hex(s: &str) -> Vec<u8> {
    s.split_whitespace().map(|b| u8::from_str_radix(b, 16).expect("hex byte in models.json")).collect()
}

fn binding(s: &str) -> Binding {
    let v = hex(s);
    let mut data = [0; 5];
    data[..v.len() - 1].copy_from_slice(&v[1..]);
    Binding { class: v[0], data }
}

pub fn models() -> &'static [Model] {
    static M: OnceLock<Vec<Model>> = OnceLock::new();
    M.get_or_init(|| {
        let raw: Raw = serde_json::from_str(include_str!("models.json")).expect("models.json");
        let known: HashMap<u8, RawControl> = raw.controls.into_iter().map(|c| (hex(&c.id)[0], c)).collect();
        raw.models
            .into_iter()
            .map(|m| {
                let controls = hex(&m.buttons)
                    .into_iter()
                    .map(|id| {
                        let c = &known[&id];
                        let k = format!("{id:02X}");
                        Control {
                            id,
                            key: c.key.clone(),
                            label: m.labels.get(&k).unwrap_or(&c.label).clone(),
                            place: c.place.clone(),
                            panel: if m.panels || m.buttons.contains("56") { Panel::of(id) } else { None },
                            factory: m.factory.get(&k).or(c.factory.as_ref()).map(|f| binding(f)),
                        }
                    })
                    .collect();
                let mut settings = m.settings;
                if m.polling == "slot" {
                    settings.push(Setting::Polling);
                }
                Model {
                    id: m.id,
                    controls,
                    evidence: m
                        .evidence
                        .into_iter()
                        .map(|(k, e)| {
                            let c = match k.as_str() {
                                "wired" => Connection::Wired,
                                "receiver" => Connection::Receiver,
                                "bluetooth" => Connection::Bluetooth,
                                x => panic!("connection {x} in models.json"),
                            };
                            (c, e)
                        })
                        .collect(),
                    panels: m.panels,
                    polling_per_slot: m.polling == "slot",
                    live_only: m.live_only,
                    settings,
                    note: m.note,
                    sources: m.sources,
                }
            })
            .collect()
    })
}

/// The entry for a device-database id.
pub fn model(id: &str) -> Option<&'static Model> {
    models().iter().find(|m| m.id == id)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::action::{Action, MouseButton};

    #[test]
    fn every_entry_is_a_known_mouse_with_a_left_click() {
        for m in models() {
            let d = ps_devices::get(&m.id).unwrap_or_else(|| panic!("{} is not in the device database", m.id));
            for c in m.evidence.keys() {
                assert!(m.id == "razer-naga-pro" || m.id == "razer-naga-v2-pro" || *c == Connection::Bluetooth || d.usb.iter().any(|u| u.connection == *c), "{} has no {c:?} connection", m.id);
            }
            if m.controls.is_empty() {
                assert_eq!(m.best(), Evidence::Unsupported);
                continue;
            }
            assert!(!m.sources.is_empty(), "{}: evidence without a source", m.id);
            let left = m.factory(0x01).map(Action::decode);
            assert_eq!(left, Some(Action::Mouse { button: MouseButton::Left }), "{}", m.id);
            let mut ids: Vec<u8> = m.controls.iter().map(|c| c.id).collect();
            ids.sort();
            ids.dedup();
            assert_eq!(ids.len(), m.controls.len(), "{} lists a control twice", m.id);
        }
    }

    #[test]
    fn nothing_claims_a_hardware_test_that_did_not_happen() {
        assert!(models().iter().all(|m| m.best() != Evidence::HardwareVerified));
    }

    #[test]
    fn nothing_is_offered_over_bluetooth_and_experiments_need_consent() {
        for m in models() {
            assert_eq!(m.buttons_on(Connection::Bluetooth), Evidence::Unsupported, "{}", m.id);
        }
        let cobra = model("razer-cobra-pro").unwrap();
        assert!(!cobra.buttons_allowed(Connection::Wired, false));
        assert!(cobra.buttons_allowed(Connection::Wired, true));
        assert!(!model("razer-deathadder-elite").unwrap().buttons_allowed(Connection::Wired, true));
    }

    #[test]
    fn naga_pro_plates_have_their_own_buttons() {
        let m = model("razer-naga-pro").unwrap();
        let on = |p| m.controls.iter().filter(|c| c.panel == Some(p)).count();
        assert_eq!((on(Panel::Two), on(Panel::Six), on(Panel::Twelve)), (2, 6, 12));
        assert_eq!(m.controls.len(), 30);
        assert_eq!(Panel::from_code(0), None);
        assert_eq!(Panel::from_code(2), None, "an undocumented value is not guessed");
    }
}
