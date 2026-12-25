//! What a button does, and its encoding as a Razer binding.
//!
//! A binding is a class byte, a length and up to five data bytes. The mouse stores any value it is
//! given, so only combinations built here from documented classes are ever written. A binding this
//! module cannot name (a macro recorded in Synapse, say) stays an [`Action::Raw`]: it can be kept
//! and restored exactly, but not created.

use serde::{Deserialize, Serialize};

/// Which set of assignments: the normal one, or the one active while a layer button is held
/// (Razer calls it Hypershift).
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Layer {
    Standard,
    Secondary,
}

impl Layer {
    pub const ALL: [Layer; 2] = [Layer::Standard, Layer::Secondary];
    pub fn byte(self) -> u8 {
        self as u8
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum MouseButton {
    Left,
    Right,
    Middle,
    Back,
    Forward,
    ScrollUp,
    ScrollDown,
    TiltLeft,
    TiltRight,
    DoubleClick,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum MediaKey {
    VolumeUp,
    VolumeDown,
    Mute,
    PlayPause,
    Next,
    Previous,
    Stop,
}

impl MediaKey {
    const ALL: [(MediaKey, u16); 7] = [
        (MediaKey::VolumeUp, 0xE9),
        (MediaKey::VolumeDown, 0xEA),
        (MediaKey::Mute, 0xE2),
        (MediaKey::PlayPause, 0xCD),
        (MediaKey::Next, 0xB5),
        (MediaKey::Previous, 0xB6),
        (MediaKey::Stop, 0xB7),
    ];
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "op", rename_all = "snake_case")]
pub enum DpiOp {
    Up,
    Down,
    CycleUp,
    CycleDown,
    /// Go to stage 1–5.
    Stage { stage: u8 },
    /// This sensitivity while the button is held.
    Clutch { dpi: u16 },
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "op", rename_all = "snake_case")]
pub enum ProfileOp {
    Next,
    Previous,
    CycleUp,
    CycleDown,
    /// Go to on-board profile 1–5.
    Select { profile: u8 },
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum SystemKey {
    Sleep,
    Wake,
}

/// Modifier bits of [`Action::Key`] (USB HID keyboard modifier byte).
pub mod mods {
    pub const LCTRL: u8 = 0x01;
    pub const LSHIFT: u8 = 0x02;
    pub const LALT: u8 = 0x04;
    pub const LWIN: u8 = 0x08;
    pub const RCTRL: u8 = 0x10;
    pub const RSHIFT: u8 = 0x20;
    pub const RALT: u8 = 0x40;
    pub const RWIN: u8 = 0x80;
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum Action {
    /// The factory assignment of this button.
    Default,
    Disabled,
    Mouse { button: MouseButton },
    /// A key (USB HID usage) with optional modifiers. Usage 0 = modifiers alone.
    Key {
        #[serde(default)]
        mods: u8,
        usage: u8,
    },
    Media { key: MediaKey },
    Dpi {
        #[serde(flatten)]
        op: DpiOp,
    },
    Profile {
        #[serde(flatten)]
        op: ProfileOp,
    },
    /// Hold to use the secondary layer.
    SecondaryLayer,
    /// Switches the scroll wheel between tactile and free spin.
    ScrollMode,
    System { key: SystemKey },
    /// Opens a program, file or folder. Done by Peripheral Studio: the mouse sends a key nobody
    /// uses ([`TRIGGER_KEYS`]) and the app acts when it comes from this mouse.
    Launch {
        path: String,
        #[serde(default)]
        args: String,
    },
    /// A binding this app does not know, kept byte for byte.
    Raw { class: u8, data: [u8; 5] },
}

/// A binding as the mouse stores it.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct Binding {
    pub class: u8,
    pub data: [u8; 5],
}

impl Binding {
    pub const fn new(class: u8, data: [u8; 5]) -> Self {
        Self { class, data }
    }

    /// Number of data bytes this class uses. The length some mice report for factory bindings is
    /// wrong, so it always comes from the class.
    pub fn len(self) -> Option<u8> {
        Some(match self.class {
            0x00 => 0,
            0x01 | 0x0B | 0x0C | 0x09 => 1,
            0x02 | 0x0A => 2,
            0x03 => 3,
            0x04 | 0x05 => 2,
            0x06 => match self.data[0] {
                0x03 => 2,
                0x05 => 5,
                _ => 1,
            },
            0x07 => if self.data[0] == 0x03 { 2 } else { 1 },
            0x0D => 4,
            0x0E => 3,
            0x0F => 2,
            0x12 => 1,
            _ => return None,
        })
    }

    pub fn is_empty(self) -> bool {
        self.class == 0
    }

    /// Two bindings do the same thing (bytes past the length are leftovers).
    pub fn same(self, other: Binding) -> bool {
        self.class == other.class
            && match self.len() {
                Some(n) => self.data[..n as usize] == other.data[..n as usize],
                None => self.data == other.data,
            }
    }
}

/// Keys no keyboard has (F13–F24), used to recognise a button in software.
pub const TRIGGER_KEYS: std::ops::RangeInclusive<u8> = 0x68..=0x73;

fn mouse_code(b: MouseButton) -> Option<u8> {
    Some(match b {
        MouseButton::Left => 0x01,
        MouseButton::Right => 0x02,
        MouseButton::Middle => 0x03,
        MouseButton::Back => 0x04,
        MouseButton::Forward => 0x05,
        MouseButton::ScrollUp => 0x09,
        MouseButton::ScrollDown => 0x0A,
        MouseButton::TiltLeft => 0x68,
        MouseButton::TiltRight => 0x69,
        MouseButton::DoubleClick => return None,
    })
}

fn b(class: u8, d: &[u8]) -> Binding {
    let mut data = [0; 5];
    data[..d.len()].copy_from_slice(d);
    Binding { class, data }
}

impl Action {
    /// Whether Peripheral Studio has to run for this action to work.
    pub fn software(&self) -> bool {
        matches!(self, Action::Launch { .. })
    }

    /// Checks the values an owner (or an imported file) can choose.
    pub fn validate(&self, max_dpi: u32) -> Result<(), String> {
        match self {
            Action::Key { mods: 0, usage: 0 } => Err("Choose a key.".into()),
            Action::Key { usage, .. } if (0xE0..=0xE7).contains(usage) || (1..4).contains(usage) || *usage > 0xE7 => {
                Err("That key cannot be assigned. Modifier keys go into the combination.".into())
            }
            Action::Key { usage, .. } if TRIGGER_KEYS.contains(usage) => {
                Err("F13 to F24 are reserved: Peripheral Studio uses them for buttons that open programs.".into())
            }
            Action::Dpi { op: DpiOp::Stage { stage } } if !(1..=5).contains(stage) => Err("Sensitivity stages are numbered 1 to 5.".into()),
            Action::Dpi { op: DpiOp::Clutch { dpi } } if u32::from(*dpi) < 100 || u32::from(*dpi) > max_dpi => {
                Err(format!("The sensitivity must be between 100 and {max_dpi}."))
            }
            Action::Profile { op: ProfileOp::Select { profile } } if !(1..=5).contains(profile) => Err("On-board profiles are numbered 1 to 5.".into()),
            Action::Launch { path, .. } if path.trim().is_empty() => Err("Choose a program.".into()),
            _ => Ok(()),
        }
    }

    /// The binding to store in the mouse. `None` for the actions that need context: the factory
    /// assignment (from the registry) and software actions (from the trigger allocation).
    pub fn encode(&self) -> Option<Binding> {
        Some(match self {
            Action::Default | Action::Launch { .. } => return None,
            Action::Disabled => b(0x00, &[]),
            Action::Mouse { button: MouseButton::DoubleClick } => b(0x0B, &[0x01]),
            Action::Mouse { button } => b(0x01, &[mouse_code(*button)?]),
            Action::Key { mods, usage } => b(0x02, &[*mods, *usage]),
            Action::Media { key } => {
                let u = MediaKey::ALL.iter().find(|(k, _)| k == key)?.1.to_be_bytes();
                b(0x0A, &u)
            }
            Action::Dpi { op } => match op {
                DpiOp::Up => b(0x06, &[0x01]),
                DpiOp::Down => b(0x06, &[0x02]),
                DpiOp::Stage { stage } => b(0x06, &[0x03, *stage]),
                DpiOp::Clutch { dpi } => {
                    let [h, l] = dpi.to_be_bytes();
                    b(0x06, &[0x05, h, l, h, l])
                }
                DpiOp::CycleUp => b(0x06, &[0x06]),
                DpiOp::CycleDown => b(0x06, &[0x07]),
            },
            Action::Profile { op } => match op {
                ProfileOp::Next => b(0x07, &[0x01]),
                ProfileOp::Previous => b(0x07, &[0x02]),
                ProfileOp::Select { profile } => b(0x07, &[0x03, *profile]),
                ProfileOp::CycleUp => b(0x07, &[0x04]),
                ProfileOp::CycleDown => b(0x07, &[0x05]),
            },
            Action::SecondaryLayer => b(0x0C, &[0x01]),
            Action::ScrollMode => b(0x12, &[0x04]),
            Action::System { key: SystemKey::Sleep } => b(0x09, &[0x02]),
            Action::System { key: SystemKey::Wake } => b(0x09, &[0x04]),
            Action::Raw { class, data } => Binding { class: *class, data: *data },
        })
    }

    /// What a stored binding does.
    pub fn decode(x: Binding) -> Action {
        let raw = Action::Raw { class: x.class, data: x.data };
        let d = x.data;
        match x.class {
            0x00 => Action::Disabled,
            0x01 => {
                use MouseButton::*;
                [Left, Right, Middle, Back, Forward, ScrollUp, ScrollDown, TiltLeft, TiltRight]
                    .into_iter()
                    .find(|m| mouse_code(*m) == Some(d[0]))
                    .map_or(raw, |button| Action::Mouse { button })
            }
            // Factory tilt on some mice: the wheel's own step or tilt, repeated while held.
            0x0B if d[0] == 1 => Action::Mouse { button: MouseButton::DoubleClick },
            0x02 => Action::Key { mods: d[0], usage: d[1] },
            0x0A => {
                let u = u16::from_be_bytes([d[0], d[1]]);
                MediaKey::ALL.iter().find(|(_, c)| *c == u).map_or(raw, |(k, _)| Action::Media { key: *k })
            }
            0x06 => Action::Dpi {
                op: match d[0] {
                    0x01 => DpiOp::Up,
                    0x02 => DpiOp::Down,
                    0x03 => DpiOp::Stage { stage: d[1] },
                    0x05 if d[1..3] == d[3..5] => DpiOp::Clutch { dpi: u16::from_be_bytes([d[1], d[2]]) },
                    0x06 => DpiOp::CycleUp,
                    0x07 => DpiOp::CycleDown,
                    _ => return raw,
                },
            },
            0x07 => Action::Profile {
                op: match d[0] {
                    0x01 => ProfileOp::Next,
                    0x02 => ProfileOp::Previous,
                    0x03 => ProfileOp::Select { profile: d[1] },
                    0x04 => ProfileOp::CycleUp,
                    0x05 => ProfileOp::CycleDown,
                    _ => return raw,
                },
            },
            0x09 if d[0] == 2 => Action::System { key: SystemKey::Sleep },
            0x09 if d[0] == 4 => Action::System { key: SystemKey::Wake },
            0x0C => Action::SecondaryLayer,
            0x12 if d[0] == 4 => Action::ScrollMode,
            _ => raw,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_action_survives_the_mouse() {
        let all = [
            Action::Disabled,
            Action::Mouse { button: MouseButton::Left },
            Action::Mouse { button: MouseButton::TiltRight },
            Action::Mouse { button: MouseButton::DoubleClick },
            Action::Key { mods: mods::LCTRL | mods::LSHIFT, usage: 0x04 },
            Action::Media { key: MediaKey::Mute },
            Action::Dpi { op: DpiOp::Clutch { dpi: 400 } },
            Action::Dpi { op: DpiOp::Stage { stage: 3 } },
            Action::Profile { op: ProfileOp::Select { profile: 2 } },
            Action::SecondaryLayer,
            Action::ScrollMode,
            Action::System { key: SystemKey::Sleep },
            Action::Raw { class: 0x03, data: [0x12, 0x34, 1, 0, 0] },
        ];
        for a in all {
            assert_eq!(Action::decode(a.encode().unwrap()), a);
            let json = serde_json::to_string(&a).unwrap();
            assert_eq!(serde_json::from_str::<Action>(&json).unwrap(), a, "{json}");
        }
    }

    #[test]
    fn unknown_bindings_are_kept_and_never_guessed() {
        let macro_binding = Binding::new(0x04, [0xAB, 0xCD, 0, 0, 0]);
        assert_eq!(Action::decode(macro_binding).encode(), Some(macro_binding));
        assert!(matches!(Action::decode(Binding::new(0x77, [1; 5])), Action::Raw { class: 0x77, .. }));
    }

    #[test]
    fn values_out_of_range_are_refused() {
        assert!(Action::Key { mods: 0, usage: 0 }.validate(20000).is_err());
        assert!(Action::Key { mods: 0, usage: 0x68 }.validate(20000).is_err(), "F13 is a trigger key");
        assert!(Action::Key { mods: mods::LALT, usage: 0 }.validate(20000).is_ok(), "a modifier alone");
        assert!(Action::Dpi { op: DpiOp::Clutch { dpi: 30000 } }.validate(20000).is_err());
        assert!(Action::Launch { path: " ".into(), args: String::new() }.validate(20000).is_err());
    }
}
