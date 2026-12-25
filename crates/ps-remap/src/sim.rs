//! A simulated programmable mouse: on-board profiles, a working copy, two layers, a side plate and
//! the settings, with the oddities the research found (a layer echo that lies, factory lengths that
//! are wrong) and faults to order. It answers the way the protocol notes say a mouse does.

use std::collections::BTreeMap;
use std::sync::{Arc, Mutex, MutexGuard};

use ps_core::{Error, Result};
use razer_chroma::device::Io;
use razer_chroma::protocol::{REPORT_LEN, crc};

use crate::action::Binding;
use crate::registry::{Model, Panel};

pub struct State {
    pub ids: Vec<u8>,
    /// (slot, button, layer) → class, data. Slot 0 is the working copy.
    pub table: BTreeMap<(u8, u8, u8), Binding>,
    pub active: u8,
    pub plate: u8,
    pub stages: Vec<u8>,
    pub polling: u8,
    pub sleep: [u8; 2],
    pub low_battery: u8,
    /// Every write that reached the mouse.
    pub writes: Vec<[u8; REPORT_LEN]>,
    pub received: usize,
    pub unplugged: bool,
    /// Receiver present, mouse switched off.
    pub asleep: bool,
    /// Fail the n-th write from now (0 = the next one).
    pub fail_write: Option<usize>,
    /// Accept writes without storing them.
    pub forgetful: bool,
    /// Answer bindings with zeros, as a mouse without the command can.
    pub blank: bool,
    pub busy: u32,
    last_layer: u8,
    reply: [u8; REPORT_LEN],
}

#[derive(Clone)]
pub struct SimMouse(pub Arc<Mutex<State>>);

impl SimMouse {
    pub fn new(model: &Model) -> Self {
        let mut table = BTreeMap::new();
        for c in &model.controls {
            for slot in 0..=5 {
                for layer in 0..=1 {
                    table.insert((slot, c.id, layer), c.factory.unwrap_or(Binding::new(0x06, [1, 0, 0, 0, 0])));
                }
            }
        }
        let mut stages = vec![1, 3, 5];
        for (i, d) in [400u16, 800, 1600, 3200, 6400].iter().enumerate() {
            let [h, l] = d.to_be_bytes();
            stages.extend_from_slice(&[i as u8, h, l, h, l, 0, 0]);
        }
        Self(Arc::new(Mutex::new(State {
            ids: model.controls.iter().map(|c| c.id).collect(),
            table,
            active: 1,
            plate: 3,
            stages,
            polling: 1,
            sleep: 300u16.to_be_bytes(),
            low_battery: 0x0D,
            writes: Vec::new(),
            received: 0,
            unplugged: false,
            asleep: false,
            fail_write: None,
            forgetful: false,
            blank: false,
            busy: 0,
            last_layer: 0,
            reply: [0; REPORT_LEN],
        })))
    }

    pub fn state(&self) -> MutexGuard<'_, State> {
        self.0.lock().unwrap()
    }

    pub fn binding(&self, slot: u8, button: u8, layer: u8) -> Binding {
        self.state().table[&(slot, button, layer)]
    }

    pub fn fit(&self, p: Option<Panel>) {
        self.state().plate = match p {
            None => 0,
            Some(Panel::Two) => 1,
            Some(Panel::Twelve) => 3,
            Some(Panel::Six) => 4,
        };
    }

    /// Off and on: the working copy comes back from the active profile.
    pub fn power_cycle(&self) {
        let mut s = self.state();
        let active = s.active;
        let stored: Vec<_> = s.table.iter().filter(|((slot, ..), _)| *slot == active).map(|((_, b, l), v)| ((0, *b, *l), *v)).collect();
        s.table.extend(stored);
        s.unplugged = false;
        s.asleep = false;
    }
}

impl Io for SimMouse {
    fn set_feature(&mut self, report: &[u8]) -> Result<()> {
        let mut s = self.state();
        if s.unplugged {
            return Err(Error::Hid("device disconnected".into()));
        }
        s.received += 1;
        let mut r = [0u8; REPORT_LEN];
        r.copy_from_slice(&report[1..=REPORT_LEN]);
        let mut out = r;
        out[0] = 2;
        let a: [u8; 80] = r[8..88].try_into().unwrap();
        let write = r[7] & 0x80 == 0;
        let fail = write && match s.fail_write.as_mut() {
            Some(0) => {
                s.fail_write = None;
                true
            }
            Some(n) => {
                *n -= 1;
                false
            }
            None => false,
        };
        if write {
            s.writes.push(r);
        }
        if crc(&r) != r[88] || fail {
            out[0] = 3;
        } else if s.asleep {
            out[0] = 4;
        } else {
            match (r[6], r[7]) {
                (0x02, 0x84) => {
                    out[8] = s.ids.len() as u8;
                    let ids = s.ids.clone();
                    out[9..9 + ids.len()].copy_from_slice(&ids);
                }
                (0x02, 0x8C) => match s.table.get(&(a[0], a[1], a[2])).copied().filter(|_| s.ids.contains(&a[1])) {
                    Some(b) => {
                        let b = if s.blank { Binding::new(0, [0; 5]) } else { b };
                        out[10] = s.last_layer;
                        out[11] = b.class;
                        out[12] = 1;
                        out[13..18].copy_from_slice(&b.data);
                    }
                    None => out[0] = 3,
                },
                (0x02, 0x0C) => {
                    s.last_layer = a[2];
                    if !s.forgetful {
                        s.table.insert((a[0], a[1], a[2]), Binding::new(a[3], a[5..10].try_into().unwrap()));
                    }
                }
                (0x05, 0x84) => out[8] = s.active,
                (0x00, 0xB9) => out[8] = s.plate,
                (0x04, 0x86) => {
                    let n = s.stages.len();
                    let st = s.stages.clone();
                    out[8..8 + n].copy_from_slice(&st);
                }
                (0x04, 0x06) => s.stages = a[..3 + 7 * usize::from(a[2])].to_vec(),
                (0x00, 0x8E) => out[9] = s.polling,
                (0x00, 0x0E) => s.polling = a[1],
                (0x07, 0x83) => {
                    let v = s.sleep;
                    out[8..10].copy_from_slice(&v);
                }
                (0x07, 0x03) => s.sleep = [a[0], a[1]],
                (0x07, 0x81) => out[8] = s.low_battery,
                (0x07, 0x01) => s.low_battery = a[0],
                _ => out[0] = 5,
            }
        }
        s.reply = out;
        Ok(())
    }

    fn get_feature(&mut self, buf: &mut [u8]) -> Result<usize> {
        let mut s = self.state();
        if s.unplugged {
            return Err(Error::Hid("device disconnected".into()));
        }
        buf[1..=REPORT_LEN].copy_from_slice(&s.reply);
        if s.busy > 0 {
            s.busy -= 1;
            buf[1] = 1;
        }
        Ok(REPORT_LEN + 1)
    }
}
