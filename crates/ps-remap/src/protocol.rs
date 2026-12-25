//! Razer commands for buttons, side plates and on-board settings. Encoding only, no I/O.
//!
//! The report frame is `razer_chroma::protocol`'s. The commands here have their own allow-list
//! ([`allowed`]), checked again before the transport: exact sizes, slots and value ranges. Never
//! on it: device mode (`00/04`), factory and pairing reset (`00/0B`), macro flash formatting
//! (`06/0A`), profile creation and deletion (`05/02`, `05/03`) and the firmware class (`10`).

use razer_chroma::protocol::{Command, Group};

use crate::action::{Binding, Layer};

/// The working copy: takes effect at once and is lost when the mouse loses power.
pub const LIVE: u8 = 0;

const BINDING_SIZE: u8 = 0x0A;
const LIST_SIZE: u8 = 0x50;

fn cmd(class: u8, id: u8, size: u8, args: Vec<u8>) -> Command {
    Command { class, id, size, args, group: Group::Dpi }
}

/// The ids of the buttons the mouse has: `count, id…`.
pub fn list_buttons() -> Command {
    cmd(0x02, 0x84, LIST_SIZE, Vec::new())
}

pub fn read_binding(slot: u8, button: u8, layer: Layer) -> Command {
    cmd(0x02, 0x8C, BINDING_SIZE, vec![slot, button, layer.byte()])
}

/// `slot button layer class length data(5)`, as Synapse sends it.
pub fn write_binding(slot: u8, button: u8, layer: Layer, b: Binding) -> Option<Command> {
    let mut a = vec![slot, button, layer.byte(), b.class, b.len()?];
    a.extend_from_slice(&b.data);
    Some(cmd(0x02, 0x0C, BINDING_SIZE, a))
}

/// Reads a binding reply. The layer byte echoes the last layer *written*, so only slot and button
/// identify the reply; the length byte of factory bindings is unreliable and ignored.
pub fn parse_binding(args: &[u8], slot: u8, button: u8) -> Option<Binding> {
    (args.len() >= 10 && args[0] == slot && args[1] == button).then(|| {
        let mut data = [0; 5];
        data.copy_from_slice(&args[5..10]);
        Binding { class: args[3], data }
    })
}

/// The on-board profile in use (1–5).
pub fn active_profile() -> Command {
    cmd(0x05, 0x84, 1, vec![0])
}

/// The side plate fitted: 0 none, 1 two buttons, 3 twelve, 4 six.
pub fn side_plate() -> Command {
    cmd(0x00, 0xB9, 1, vec![0])
}

pub fn read_stages(slot: u8) -> Command {
    cmd(0x04, 0x86, 0x26, vec![slot])
}

/// Sensitivity stages. `active` counts from 0.
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct Stages {
    pub active: u8,
    pub dpi: Vec<(u16, u16)>,
}

impl Stages {
    pub fn check(&self, max_dpi: u32) -> Result<(), String> {
        if self.dpi.is_empty() || self.dpi.len() > 5 {
            return Err("There must be 1 to 5 sensitivity stages.".into());
        }
        if usize::from(self.active) >= self.dpi.len() {
            return Err("The active stage does not exist.".into());
        }
        if self.dpi.iter().any(|(x, y)| [*x, *y].iter().any(|v| *v < 100 || u32::from(*v) > max_dpi)) {
            return Err(format!("The sensitivity must be between 100 and {max_dpi}."));
        }
        Ok(())
    }
}

/// `slot active(1–5) count`, then `index X Y 00 00` per stage (captured from Synapse).
pub fn write_stages(slot: u8, s: &Stages) -> Command {
    let mut a = vec![slot, s.active + 1, s.dpi.len() as u8];
    for (i, (x, y)) in s.dpi.iter().enumerate() {
        a.push(i as u8);
        a.extend_from_slice(&x.to_be_bytes());
        a.extend_from_slice(&y.to_be_bytes());
        a.extend_from_slice(&[0, 0]);
    }
    cmd(0x04, 0x06, 0x26, a)
}

/// Models number their stages from 0 or from 1, so the active one is matched by its number.
pub fn parse_stages(args: &[u8]) -> Option<Stages> {
    let (active, n) = (*args.get(1)?, usize::from(*args.get(2)?));
    if n == 0 || n > 5 || args.len() < 3 + n * 7 {
        return None;
    }
    let rows: Vec<&[u8]> = args[3..3 + n * 7].chunks(7).collect();
    let dpi: Vec<(u16, u16)> = rows.iter().map(|r| (u16::from_be_bytes([r[1], r[2]]), u16::from_be_bytes([r[3], r[4]]))).collect();
    // Written as 1–5 with rows numbered from 0; some mice answer with rows numbered from 1.
    let active = active.saturating_sub(1).min(n as u8 - 1);
    dpi.iter().all(|d| d.0 >= 50).then_some(Stages { active, dpi })
}

pub fn read_polling(slot: u8) -> Command {
    cmd(0x00, 0x8E, 2, vec![slot, 0])
}

/// Report interval in milliseconds: 1, 2 or 8.
pub fn write_polling(slot: u8, hz: u32) -> Option<Command> {
    Some(cmd(0x00, 0x0E, 2, vec![slot, razer_chroma::protocol::poll_code(hz)?]))
}

pub fn read_sleep() -> Command {
    cmd(0x07, 0x83, 2, vec![0, 0])
}

pub const SLEEP_SECONDS: std::ops::RangeInclusive<u16> = 60..=900;

pub fn write_sleep(seconds: u16) -> Command {
    cmd(0x07, 0x03, 2, seconds.to_be_bytes().to_vec())
}

pub fn read_low_battery() -> Command {
    cmd(0x07, 0x81, 1, vec![0])
}

pub const LOW_BATTERY_PERCENT: std::ops::RangeInclusive<u8> = 5..=25;

pub fn battery_byte(percent: u8) -> u8 {
    (u16::from(percent) * 255 / 100) as u8
}

pub fn battery_percent(byte: u8) -> u8 {
    ((u16::from(byte) * 100 + 127) / 255) as u8
}

/// Synapse writes 5 % as 0D and 20 % as 33 (rounded up from 12.75; exact for 51).
pub fn write_low_battery(percent: u8) -> Command {
    let v = (u16::from(percent) * 255).div_ceil(100) as u8;
    cmd(0x07, 0x01, 1, vec![v])
}

/// The complete list of what this crate may send.
pub fn allowed(c: &Command) -> bool {
    let a = |i: usize| c.args.get(i).copied().unwrap_or(0);
    let slot = a(0) <= 5;
    match (c.class, c.id) {
        (0x02, 0x84) => c.size == LIST_SIZE,
        (0x02, 0x8C) => c.size == BINDING_SIZE && c.args.len() == 3 && slot && a(1) != 0 && a(2) <= 1,
        (0x02, 0x0C) => {
            let mut data = [0; 5];
            data.copy_from_slice(c.args.get(5..10).unwrap_or(&[0; 5]));
            c.size == BINDING_SIZE && c.args.len() == 10 && slot && a(1) != 0 && a(2) <= 1 && Binding { class: a(3), data }.len() == Some(a(4))
        }
        (0x05, 0x84) | (0x00, 0xB9) | (0x07, 0x81) => c.size == 1,
        (0x07, 0x83) | (0x00, 0x8E) => c.size == 2 && slot,
        (0x04, 0x86) => c.size == 0x26 && c.args.len() == 1 && slot,
        (0x04, 0x06) => c.size == 0x26 && slot && (1..=5).contains(&a(2)) && a(1) >= 1 && a(1) <= a(2) && c.args.len() == 3 + 7 * usize::from(a(2)),
        (0x00, 0x0E) => c.size == 2 && (1..=5).contains(&a(0)) && matches!(a(1), 1 | 2 | 8),
        (0x07, 0x03) => c.size == 2 && SLEEP_SECONDS.contains(&u16::from_be_bytes([a(0), a(1)])),
        (0x07, 0x01) => c.size == 1 && (0x0C..=0x40).contains(&a(0)),
        _ => false,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::action::{Action, DpiOp, MouseButton, ProfileOp};

    fn hex(s: &str) -> Vec<u8> {
        s.split_whitespace().map(|b| u8::from_str_radix(b, 16).unwrap()).collect()
    }

    /// Every button write Synapse sent to the owner's mouse is reproduced byte for byte.
    #[test]
    fn reproduces_the_captured_synapse_writes() {
        let all: Vec<serde_json::Value> =
            serde_json::from_str(include_str!("../../../research/hid/2026-12-11_synapse_chroma_naga_writes.json")).unwrap();
        let mut found = Vec::new();
        fn walk(v: &serde_json::Value, out: &mut Vec<(String, String, u64, Vec<u8>)>) {
            match v {
                serde_json::Value::Object(o) => {
                    if let (Some(c), Some(i), Some(a), Some(n)) = (o.get("cls").and_then(|x| x.as_str()), o.get("id").and_then(|x| x.as_str()), o.get("args").and_then(|x| x.as_str()), o.get("size").and_then(|x| x.as_u64())) {
                        out.push((c.into(), i.into(), n, a.split_whitespace().map(|b| u8::from_str_radix(b, 16).unwrap()).collect()));
                    }
                    o.values().for_each(|x| walk(x, out));
                }
                serde_json::Value::Array(a) => a.iter().for_each(|x| walk(x, out)),
                _ => {}
            }
        }
        all.iter().for_each(|v| walk(v, &mut found));
        let (mut buttons, mut others) = (0, 0);
        for (class, id, size, args) in found {
            let ours = match (class.as_str(), id.as_str()) {
                ("0x02", "0x0c") => {
                    buttons += 1;
                    let b = Binding::new(args[3], args[5..10].try_into().unwrap());
                    let action = Action::decode(b);
                    assert!(!matches!(action, Action::Raw { .. }), "{args:02X?} was not understood");
                    write_binding(args[0], args[1], if args[2] == 1 { Layer::Secondary } else { Layer::Standard }, action.encode().unwrap()).unwrap()
                }
                ("0x04", "0x06") => write_stages(args[0], &parse_stages(&args).unwrap()),
                ("0x00", "0x0e") => write_polling(args[0], razer_chroma::protocol::poll_hz(args[1]).unwrap()).unwrap(),
                ("0x07", "0x03") => write_sleep(u16::from_be_bytes([args[0], args[1]])),
                ("0x07", "0x01") => write_low_battery(battery_percent(args[0])),
                _ => continue,
            };
            others += 1;
            assert!(allowed(&ours), "{ours:?}");
            assert_eq!((ours.args.clone(), u64::from(ours.size)), (args, size));
        }
        assert_eq!((buttons, others), (28, 40), "the capture holds 28 button writes and 12 setting writes");
    }

    #[test]
    fn captured_bindings_mean_what_synapse_showed() {
        let d = |s: &str| Action::decode(Binding::new(hex(s)[3], hex(s)[5..10].try_into().unwrap()));
        assert_eq!(d("01 0c 00 06 01 06 00 00 00 00"), Action::Dpi { op: DpiOp::CycleUp });
        assert_eq!(d("01 0e 00 07 01 04 00 00 00 00"), Action::Profile { op: ProfileOp::CycleUp });
        assert_eq!(d("01 53 00 0c 01 01 00 00 00 00"), Action::SecondaryLayer);
        assert_eq!(d("01 35 00 02 02 00 14 00 00 00"), Action::Key { mods: 0, usage: 0x14 });
    }

    #[test]
    fn dangerous_or_malformed_commands_are_refused() {
        for (class, id) in [(0x00, 0x04), (0x00, 0x0B), (0x06, 0x0A), (0x10, 0x00), (0x05, 0x02), (0x05, 0x03), (0x05, 0x04), (0x0F, 0x02), (0x00, 0x05)] {
            for size in [1, 2, 0x0A, 0x50] {
                assert!(!allowed(&cmd(class, id, size, vec![1, 1, 1])), "{class:02X}/{id:02X}");
            }
        }
        // The malformed query that restarted a Naga Trinity: too few arguments, or no such layer.
        assert!(!allowed(&cmd(0x02, 0x8C, 0x0A, vec![0x01])));
        assert!(!allowed(&cmd(0x02, 0x8C, 0x0A, vec![1, 1, 2])));
        assert!(!allowed(&cmd(0x02, 0x8C, 0x50, vec![1, 1, 0])));
        let good = write_binding(1, 1, Layer::Standard, Action::Mouse { button: MouseButton::Left }.encode().unwrap()).unwrap();
        assert!(allowed(&good));
        assert!(!allowed(&Command { args: vec![6, 1, 0, 1, 1, 1, 0, 0, 0, 0], ..good.clone() }), "no such profile");
        assert!(!allowed(&Command { args: vec![1, 1, 0, 1, 4, 1, 0, 0, 0, 0], ..good }), "wrong length");
        assert!(write_binding(1, 1, Layer::Standard, Binding::new(0x44, [0; 5])).is_none(), "unknown class");
        assert!(!allowed(&write_sleep(5)) && !allowed(&write_sleep(5000)));
        assert!(!allowed(&write_polling(0, 1000).unwrap()), "slot 0 is ignored by the mouse");
    }

    #[test]
    fn a_binding_reply_is_matched_on_slot_and_button_only() {
        let r = hex("01 40 01 02 01 00 1E 00 00 00");
        assert_eq!(parse_binding(&r, 1, 0x40), Some(Binding::new(2, [0, 0x1E, 0, 0, 0])));
        assert_eq!(parse_binding(&r, 1, 0x41), None);
        assert_eq!(parse_binding(&r, 0, 0x40), None);
    }
}
