//! Talking to one mouse: verified reads, and writes that are backed up, read back and undone when
//! anything goes wrong.

use std::collections::BTreeMap;
use std::sync::{Arc, Mutex};
use std::time::Duration;

use ps_core::{Error, Result};
use razer_chroma::device::Io;
use razer_chroma::protocol::{self as frame, Command, REPORT_LEN, Status};
use serde::{Deserialize, Serialize};

use crate::action::{Binding, Layer};
use crate::protocol::{self as p, Stages};
use crate::registry::{Model, Panel, Setting};

/// One button on one layer.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct Entry {
    pub button: u8,
    pub layer: Layer,
    pub binding: Binding,
}

/// What an apply did.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize)]
pub struct Report {
    /// Bindings that had to change.
    pub written: usize,
    /// Bindings that were already right.
    pub unchanged: usize,
    /// Assigned buttons this mouse does not list.
    pub missing: Vec<u8>,
}

/// An apply that failed, and whether the mouse is back as it was.
#[derive(Debug)]
pub struct Failed {
    pub error: Error,
    pub restored: bool,
}

pub struct Remapper<IO: Io> {
    io: IO,
    model: &'static Model,
    tid: u8,
    wait: Duration,
    buttons: Option<Vec<u8>>,
    bus: Option<Arc<Mutex<()>>>,
    pub sent: u64,
}

impl<IO: Io> Remapper<IO> {
    pub fn new(io: IO, model: &'static Model, tid: u8, wait: Duration) -> Self {
        Self { io, model, tid, wait, buttons: None, bus: None, sent: 0 }
    }

    /// Takes turns with the lighting on the same mouse, one command and its reply at a time.
    pub fn sharing(mut self, bus: Arc<Mutex<()>>) -> Self {
        self.bus = Some(bus);
        self
    }

    pub fn into_io(self) -> IO {
        self.io
    }

    fn transact(&mut self, c: &Command) -> Result<Vec<u8>> {
        if !p::allowed(c) {
            return Err(Error::NotAllowed(c.id));
        }
        let bus = self.bus.clone();
        let _turn = bus.as_ref().map(|b| b.lock().unwrap_or_else(|e| e.into_inner()));
        let mut out = vec![0u8];
        out.extend_from_slice(&c.encode(self.tid));
        self.io.set_feature(&out)?;
        self.sent += 1;
        for attempt in 0..6u32 {
            if !self.wait.is_zero() {
                std::thread::sleep(self.wait * (attempt + 1));
            }
            let mut buf = [0u8; REPORT_LEN + 1];
            let n = self.io.get_feature(&mut buf)?;
            let r = frame::decode(&buf[1..n.max(1)]).ok_or_else(|| Error::Reply(format!("short reply ({n} bytes)")))?;
            // A reply to an earlier command, or a command the mouse has not taken yet.
            if (r.class, r.id) != (c.class, c.id) || matches!(r.status, Status::Busy | Status::New) {
                continue;
            }
            return match r.status {
                Status::Ok => Ok(r.args),
                Status::Timeout => Err(Error::NotResponding("the mouse did not answer (switched off, asleep or out of range)".into())),
                Status::NotSupported => Err(Error::Unsupported(format!("this mouse has no command {:02X}/{:02X}", c.class, c.id))),
                s => Err(Error::Reply(format!("the mouse answered {s:?} to {:02X}/{:02X}", c.class, c.id))),
            };
        }
        Err(Error::Reply("the mouse gave no reply to this command".into()))
    }

    /// The buttons this mouse says it has, limited to the ones the registry knows. Read once.
    pub fn buttons(&mut self) -> Result<Vec<u8>> {
        if let Some(b) = &self.buttons {
            return Ok(b.clone());
        }
        let a = self.transact(&p::list_buttons())?;
        let n = usize::from(a[0]).min(a.len() - 1);
        let ids: Vec<u8> = a[1..=n].iter().copied().filter(|id| self.model.control(*id).is_some()).collect();
        // Without a left button this is not a button list.
        if !ids.contains(&0x01) {
            return Err(Error::Unsupported("the mouse did not list its buttons, so none can be assigned".into()));
        }
        self.buttons = Some(ids.clone());
        Ok(ids)
    }

    pub fn active_profile(&mut self) -> Result<u8> {
        let n = self.transact(&p::active_profile())?[0];
        if (1..=5).contains(&n) { Ok(n) } else { Err(Error::Reply(format!("unexpected on-board profile {n}"))) }
    }

    /// The plate fitted, `None` when the mouse does not say.
    pub fn panel(&mut self) -> Result<Option<Panel>> {
        if !self.model.panels {
            return Ok(None);
        }
        Ok(Panel::from_code(self.transact(&p::side_plate())?[0]))
    }

    pub fn read(&mut self, slot: u8, button: u8, layer: Layer) -> Result<Binding> {
        if !self.buttons()?.contains(&button) {
            return Err(Error::Unsupported(format!("this mouse has no button {button:02X}")));
        }
        let a = self.transact(&p::read_binding(slot, button, layer))?;
        p::parse_binding(&a, slot, button).ok_or_else(|| Error::Reply(format!("the reply was not for button {button:02X}")))
    }

    /// Every binding of a slot. Refuses a table where nothing is assigned: that is how a mouse
    /// without this command can answer, and restoring it would disable every button.
    pub fn read_all(&mut self, slot: u8) -> Result<Vec<Entry>> {
        // Known to be required before the first binding query on some mice.
        self.active_profile()?;
        let mut out = Vec::new();
        for button in self.buttons()? {
            for layer in Layer::ALL {
                out.push(Entry { button, layer, binding: self.read(slot, button, layer)? });
            }
        }
        if out.iter().all(|e| e.binding.is_empty()) {
            return Err(Error::Unsupported("the mouse reports every button as unassigned; its assignments cannot be read".into()));
        }
        Ok(out)
    }

    fn write(&mut self, slot: u8, e: Entry) -> Result<()> {
        let c = p::write_binding(slot, e.button, e.layer, e.binding).ok_or_else(|| Error::Unsupported("unknown kind of assignment".into()))?;
        self.transact(&c)?;
        let back = self.read(slot, e.button, e.layer)?;
        if back.same(e.binding) { Ok(()) } else { Err(Error::Reply(format!("button {:02X} did not keep its new assignment", e.button))) }
    }

    /// Brings `wanted` onto the mouse in every slot of `slots`. Only differences are written, each
    /// is read back, and the first failure puts everything written so far back.
    ///
    /// The left button is written last when it loses its click and first when it regains it, so
    /// an interrupted apply never leaves the mouse without one.
    pub fn apply(&mut self, slots: &[u8], wanted: &[Entry]) -> std::result::Result<Report, Failed> {
        let clean = |error| Failed { error, restored: true };
        let have = self.buttons().map_err(clean)?;
        self.active_profile().map_err(clean)?;
        let mut report = Report { missing: wanted.iter().map(|e| e.button).filter(|b| !have.contains(b)).collect(), ..Default::default() };
        report.missing.sort();
        report.missing.dedup();
        // Reads first: a mouse that cannot be read is never written to.
        let mut todo = Vec::new();
        for slot in slots {
            for e in wanted.iter().filter(|e| have.contains(&e.button)) {
                let before = self.read(*slot, e.button, e.layer).map_err(clean)?;
                if before.same(e.binding) {
                    report.unchanged += 1;
                } else if e.binding.len().is_none() || before.len().is_none() {
                    return Err(clean(Error::Unsupported(format!("button {:02X} has an assignment this app cannot restore, so it is left alone", e.button))));
                } else {
                    todo.push((*slot, *e, before));
                }
            }
        }
        todo.sort_by_key(|(_, e, _)| match (is_left(e.binding), e.button == 0x01) {
            (true, _) => 0,
            (false, false) => 1,
            (false, true) => 2,
        });
        for i in 0..todo.len() {
            let (slot, e, _) = todo[i];
            if let Err(error) = self.write(slot, e) {
                let mut restored = true;
                for (slot, e, before) in todo[..=i].iter().rev() {
                    restored &= self.write(*slot, Entry { binding: *before, ..*e }).is_ok();
                }
                return Err(Failed { error, restored });
            }
            report.written += 1;
        }
        Ok(report)
    }

    // ---- settings -----------------------------------------------------------------------------

    fn need(&self, s: Setting) -> Result<()> {
        if self.model.settings.contains(&s) { Ok(()) } else { Err(Error::Unsupported("this mouse has no such setting".into())) }
    }

    /// Reads the settings this model has. A setting that cannot be read is left out.
    pub fn settings(&mut self) -> Result<OnBoard> {
        let slot = if self.model.polling_per_slot { self.active_profile()? } else { 1 };
        let mut o = OnBoard::default();
        let has = |s| self.model.settings.contains(&s);
        let (stages, polling, sleep, low) = (has(Setting::DpiStages), has(Setting::Polling), has(Setting::Sleep), has(Setting::LowBattery));
        if stages {
            o.stages = optional(self.transact(&p::read_stages(slot)))?.and_then(|a| p::parse_stages(&a));
        }
        if polling {
            o.polling = optional(self.transact(&p::read_polling(slot)))?.and_then(|a| frame::poll_hz(a[1]));
        }
        if sleep {
            o.sleep = optional(self.transact(&p::read_sleep()))?.map(|a| u16::from_be_bytes([a[0], a[1]])).filter(|s| *s > 0);
        }
        if low {
            o.low_battery = optional(self.transact(&p::read_low_battery()))?.map(|a| p::battery_percent(a[0])).filter(|v| *v > 0);
        }
        Ok(o)
    }

    /// Writes the settings of `want` that differ from the mouse's own, and reads each back.
    pub fn apply_settings(&mut self, want: &OnBoard, max_dpi: u32) -> Result<Vec<Setting>> {
        let now = self.settings()?;
        let slot = if self.model.polling_per_slot { self.active_profile()? } else { 1 };
        let mut done = Vec::new();
        if let Some(s) = want.stages.as_ref().filter(|s| now.stages.as_ref() != Some(*s)) {
            self.need(Setting::DpiStages)?;
            s.check(max_dpi).map_err(Error::Unsupported)?;
            self.transact(&p::write_stages(slot, s))?;
            done.push(Setting::DpiStages);
        }
        if let Some(hz) = want.polling.filter(|h| now.polling != Some(*h)) {
            self.need(Setting::Polling)?;
            self.transact(&p::write_polling(slot, hz).ok_or_else(|| Error::Unsupported(format!("{hz} Hz")))?)?;
            done.push(Setting::Polling);
        }
        if let Some(s) = want.sleep.filter(|s| now.sleep != Some(*s)) {
            self.need(Setting::Sleep)?;
            self.transact(&p::write_sleep(s))?;
            done.push(Setting::Sleep);
        }
        if let Some(v) = want.low_battery.filter(|v| now.low_battery != Some(*v)) {
            self.need(Setting::LowBattery)?;
            self.transact(&p::write_low_battery(v))?;
            done.push(Setting::LowBattery);
        }
        if !done.is_empty() {
            let back = self.settings()?;
            let ok = |s: &Setting| match s {
                Setting::DpiStages => back.stages == want.stages,
                Setting::Polling => back.polling == want.polling,
                Setting::Sleep => back.sleep == want.sleep,
                Setting::LowBattery => back.low_battery == want.low_battery,
            };
            if let Some(s) = done.iter().find(|s| !ok(s)) {
                return Err(Error::Reply(format!("the mouse did not keep the new {} setting", name(*s))));
            }
        }
        Ok(done)
    }
}

fn is_left(b: Binding) -> bool {
    b.class == 0x01 && b.data[0] == 0x01
}

fn name(s: Setting) -> &'static str {
    match s {
        Setting::DpiStages => "sensitivity",
        Setting::Polling => "polling rate",
        Setting::Sleep => "sleep",
        Setting::LowBattery => "low battery",
    }
}

/// A command the mouse lacks is no failure; a mouse that is gone is.
fn optional<T>(r: Result<T>) -> Result<Option<T>> {
    match r {
        Ok(v) => Ok(Some(v)),
        Err(Error::Unsupported(_) | Error::Reply(_)) => Ok(None),
        Err(e) => Err(e),
    }
}

/// Settings kept in the mouse. `None`: not chosen, or not known.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct OnBoard {
    #[serde(skip_serializing_if = "Option::is_none")]
    pub stages: Option<Stages>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub polling: Option<u32>,
    /// Seconds without movement.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub sleep: Option<u16>,
    /// Percent.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub low_battery: Option<u8>,
}

/// How a mouse was assigned before Peripheral Studio first changed it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Original {
    pub format: u32,
    pub model: String,
    /// The on-board profile these came from.
    pub slot: u8,
    pub taken: u64,
    pub entries: Vec<Entry>,
}

impl Original {
    pub fn map(&self) -> BTreeMap<(u8, Layer), Binding> {
        self.entries.iter().map(|e| ((e.button, e.layer), e.binding)).collect()
    }
}
