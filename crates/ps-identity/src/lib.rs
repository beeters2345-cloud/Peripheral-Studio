//! One lasting identity per physical device.
//!
//! A wireless mouse shows up as three unrelated devices: its cable, its receiver and Bluetooth.
//! This registry gives the mouse itself an id and remembers which connections belong to it.
//!
//! What counts as proof, strongest first:
//! 1. the unit's own serial number (read from the device after its owner allowed it) or a USB
//!    serial number that tells units apart: the same number is the same device;
//! 2. a connection seen before at the same place (Windows instance id): the same device, unless
//!    its unit number says otherwise.
//!
//! The same model or USB ids are never proof. They only make a device a *candidate*, and then the
//! owner is asked once. Until then the new connection has an identity of its own, so nothing is
//! mixed up. Different serial numbers do not prove two devices either way across connection kinds,
//! because a receiver may report its own.
//!
//! Serial numbers are stored only as salted hashes.

use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};

use ps_core::{Connection, DeviceKind};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};

pub const FORMAT: u32 = 1;
/// Undo records kept.
const HISTORY: usize = 20;

/// What discovery knows about a connection that is present now.
#[derive(Debug, Clone)]
pub struct Seen {
    /// Physical id of the connection (USB or Bluetooth instance id).
    pub id: String,
    /// Device-database id, or the adapter's.
    pub model: String,
    pub name: String,
    pub kind: DeviceKind,
    pub connection: Connection,
    pub vid: u16,
    pub pid: u16,
    pub usb_serial: Option<String>,
    /// The serial number of the unit itself, whatever the connection.
    pub unit: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Link {
    /// Stable name of this connection inside the registry.
    pub key: String,
    pub connection: Connection,
    pub vid: u16,
    pub pid: u16,
    /// Hash of the instance id it was last seen at.
    place: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    usb: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    unit: Option<String>,
    pub first_seen: u64,
    pub last_seen: u64,
    pub by: LinkedBy,
}

/// Why a connection belongs to its device.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum LinkedBy {
    /// The first connection this device was seen on.
    First,
    /// The same serial number.
    Serial,
    /// The owner said so.
    Owner,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Device {
    pub uuid: String,
    pub model: String,
    pub kind: DeviceKind,
    /// The model's name.
    pub product: String,
    /// The owner's name for it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub name: Option<String>,
    pub links: Vec<Link>,
}

impl Device {
    pub fn title(&self) -> &str {
        self.name.as_deref().unwrap_or(&self.product)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Change {
    Link,
    Unlink,
    Merge,
}

/// A change that can be taken back.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Undo {
    pub id: String,
    pub time: u64,
    pub change: Change,
    pub text: String,
    before: Vec<Device>,
    after: Vec<String>,
    rejected: BTreeSet<(String, String)>,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
struct State {
    format: u32,
    salt: String,
    #[serde(default)]
    devices: Vec<Device>,
    /// (connection key, device uuid): the owner said these are different.
    #[serde(default)]
    rejected: BTreeSet<(String, String)>,
    /// Connections waiting for the owner's answer.
    #[serde(default)]
    open: BTreeSet<String>,
    #[serde(default)]
    history: Vec<Undo>,
}

/// "Is this the same device?"
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Question {
    /// Physical id of the new connection.
    pub id: String,
    pub key: String,
    pub uuid: String,
    pub name: String,
    pub model: String,
    pub connection: Connection,
    pub vid: u16,
    pub pid: u16,
    pub candidates: Vec<Candidate>,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Candidate {
    pub uuid: String,
    pub name: String,
    pub model: String,
    pub connections: Vec<Connection>,
    pub last_seen: u64,
    /// Connected right now.
    pub present: bool,
}

/// Result of one look at the connected devices.
#[derive(Debug, Clone, Default)]
pub struct Observed {
    /// Physical id → device uuid.
    pub uuid: BTreeMap<String, String>,
    pub questions: Vec<Question>,
}

pub struct Registry {
    path: PathBuf,
    /// Per-device settings: `<files>/<uuid>/…`.
    files: PathBuf,
    backups: PathBuf,
    s: State,
    /// Connection key → physical id of the ones present now.
    present: BTreeMap<String, String>,
    pub now: fn() -> u64,
}

fn clock() -> u64 {
    std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_secs())
}

/// A serial number that can tell two units apart. Many devices report nothing, zeros, or one
/// number for the whole model.
pub fn usable_serial(s: &str) -> Option<String> {
    let s = s.trim_matches(|c: char| c.is_whitespace() || c == '\0').to_ascii_uppercase();
    let c: Vec<char> = s.chars().filter(|c| c.is_ascii_alphanumeric()).collect();
    let varied = c.iter().collect::<BTreeSet<_>>().len() > 2;
    (c.len() >= 6 && varied && s.chars().all(|c| c.is_ascii_graphic()) && !"0123456789ABCDEF".contains(&s) && !"1234567890".contains(&s)).then_some(s)
}

impl Registry {
    pub fn open(root: &Path) -> Self {
        let path = root.join("devices").join("identity.json");
        let mut s: State = match std::fs::read(&path) {
            Ok(b) => serde_json::from_slice(&b).unwrap_or_else(|_| {
                let _ = std::fs::copy(&path, path.with_extension("damaged.json"));
                State::default()
            }),
            Err(_) => State::default(),
        };
        if s.salt.is_empty() {
            s.salt = uuid();
        }
        s.format = FORMAT;
        Self { path, files: root.join("devices"), backups: root.join("backups").join("devices"), s, present: BTreeMap::new(), now: clock }
    }

    fn save(&self) -> Result<(), String> {
        ps_profiles::write_atomic(&self.path, &serde_json::to_vec_pretty(&self.s).map_err(|e| e.to_string())?).map_err(|e| e.to_string())
    }

    fn hash(&self, what: &str, v: &str) -> String {
        let d = Sha256::digest(format!("{}|{what}|{v}", self.s.salt));
        d[..12].iter().map(|b| format!("{b:02x}")).collect()
    }

    pub fn devices(&self) -> &[Device] {
        &self.s.devices
    }

    pub fn device(&self, uuid: &str) -> Option<&Device> {
        self.s.devices.iter().find(|d| d.uuid == uuid)
    }

    pub fn is_present(&self, key: &str) -> bool {
        self.present.contains_key(key)
    }

    pub fn history(&self) -> &[Undo] {
        &self.s.history
    }

    fn owner_of(&self, key: &str) -> Option<usize> {
        self.s.devices.iter().position(|d| d.links.iter().any(|l| l.key == key))
    }

    /// Matches the connected devices to known ones. `separate`: models the owner has said to own
    /// several of, before this registry existed.
    pub fn observe(&mut self, seen: &[Seen], separate: &[String]) -> Observed {
        let before = serde_json::to_string(&(&self.s.devices, &self.s.open, &self.s.rejected)).unwrap_or_default();
        self.present.clear();
        let time = (self.now)();
        let hashed: Vec<(String, Option<String>, Option<String>)> = seen
            .iter()
            .map(|x| {
                let same_kind = |f: fn(&Seen) -> Option<&String>, v: &Option<String>| v.is_some() && seen.iter().filter(|y| y.model == x.model && y.connection == x.connection && f(y) == v.as_ref()).count() > 1;
                let good = |v: &Option<String>| v.as_deref().and_then(usable_serial);
                // One number on two units at the same time identifies neither.
                let usb = if same_kind(|y| y.usb_serial.as_ref(), &x.usb_serial) { None } else { good(&x.usb_serial) };
                let unit = if same_kind(|y| y.unit.as_ref(), &x.unit) { None } else { good(&x.unit) };
                (self.hash("place", &x.id), usb.map(|s| self.hash("serial", &s)), unit.map(|s| self.hash("serial", &s)))
            })
            .collect();
        // Known connections first, so a new one is never given a device that is about to be matched.
        let mut key_of: Vec<Option<String>> = vec![None; seen.len()];
        for (i, x) in seen.iter().enumerate() {
            let (place, usb, unit) = &hashed[i];
            let taken: Vec<&String> = self.present.keys().collect();
            let mut found = None;
            for d in &self.s.devices {
                for l in d.links.iter().filter(|l| d.model == x.model && (l.vid, l.pid, l.connection) == (x.vid, x.pid, x.connection) && !taken.contains(&&l.key)) {
                    let rank = match (unit, &l.unit) {
                        (Some(a), Some(b)) if a == b => 3,
                        (Some(_), Some(_)) => 0, // another unit in the same port
                        _ if usb.is_some() && *usb == l.usb => 2,
                        _ if usb.is_some() && l.usb.is_some() => 0,
                        _ if *place == l.place => 1,
                        _ => 0,
                    };
                    if rank > found.as_ref().map_or(0, |(r, _)| *r) {
                        found = Some((rank, l.key.clone()));
                    }
                }
            }
            if let Some((_, k)) = found {
                self.present.insert(k.clone(), x.id.clone());
                key_of[i] = Some(k);
            }
        }
        for (i, x) in seen.iter().enumerate() {
            let (place, usb, unit) = hashed[i].clone();
            if let Some(k) = &key_of[i] {
                let d = self.owner_of(k).expect("a matched link has a device");
                let l = self.s.devices[d].links.iter_mut().find(|l| l.key == *k).expect("matched link");
                // The clock alone is not worth a write to the disk each time.
                if l.place != place || time.saturating_sub(l.last_seen) > 3600 {
                    l.last_seen = time;
                }
                l.place = place;
                l.usb = usb.or(l.usb.take());
                let learned = unit.is_some() && l.unit.is_none();
                l.unit = unit.clone().or(l.unit.take());
                if learned {
                    self.join_by_unit(d, k);
                }
                continue;
            }
            let key = format!("c{}", ps_profiles::new_id());
            let mut link = Link { key: key.clone(), connection: x.connection, vid: x.vid, pid: x.pid, place, usb, unit, first_seen: time, last_seen: time, by: LinkedBy::First };
            self.present.insert(key.clone(), x.id.clone());
            key_of[i] = Some(key.clone());
            if let Some(d) = self.by_serial(&link, &x.model) {
                link.by = LinkedBy::Serial;
                self.s.devices[d].links.push(link);
                continue;
            }
            let ask = !self.candidates(&x.model, &link).is_empty();
            let uuid = uuid();
            if ask && separate.contains(&x.model) {
                for c in self.candidates(&x.model, &link) {
                    self.s.rejected.insert((key.clone(), c.uuid));
                }
            } else if ask {
                self.s.open.insert(key);
            }
            self.s.devices.push(Device { uuid, model: x.model.clone(), kind: x.kind, product: x.name.clone(), name: None, links: vec![link] });
        }
        let mut out = Observed::default();
        for (i, x) in seen.iter().enumerate() {
            let k = key_of[i].as_ref().expect("every connection has a key");
            let d = &self.s.devices[self.owner_of(k).expect("every connection has a device")];
            out.uuid.insert(x.id.clone(), d.uuid.clone());
            if !self.s.open.contains(k) {
                continue;
            }
            let link = d.links.iter().find(|l| l.key == *k).expect("own link");
            let candidates = self.candidates(&d.model, link);
            if !candidates.is_empty() {
                out.questions.push(Question { id: x.id.clone(), key: k.clone(), uuid: d.uuid.clone(), name: x.name.clone(), model: d.model.clone(), connection: x.connection, vid: x.vid, pid: x.pid, candidates });
            }
        }
        if serde_json::to_string(&(&self.s.devices, &self.s.open, &self.s.rejected)).unwrap_or_default() != before {
            let _ = self.save();
        }
        out
    }

    /// The device that a serial number proves this connection belongs to.
    fn by_serial(&self, l: &Link, model: &str) -> Option<usize> {
        let mine: Vec<&String> = l.unit.iter().chain(l.usb.iter()).collect();
        self.s.devices.iter().position(|d| {
            d.model == model
                && !self.s.rejected.contains(&(l.key.clone(), d.uuid.clone()))
                && !d.links.iter().any(|o| o.key != l.key && o.connection == l.connection && self.present.contains_key(&o.key))
                && d.links.iter().any(|o| o.key != l.key && o.unit.iter().chain(o.usb.iter()).any(|s| mine.contains(&s)))
        })
    }

    /// A known connection has just told its unit number: it may prove an open question.
    fn join_by_unit(&mut self, d: usize, key: &str) {
        let dev = &self.s.devices[d];
        if dev.links.len() != 1 || !self.s.open.contains(key) {
            return;
        }
        let link = dev.links[0].clone();
        let (uuid, model) = (dev.uuid.clone(), dev.model.clone());
        if let Some(t) = self.by_serial(&link, &model).filter(|t| self.s.devices[*t].uuid != uuid) {
            let target = self.s.devices[t].uuid.clone();
            if self.move_link(key, &target, LinkedBy::Serial, Change::Link).is_err() {
                self.s.open.insert(key.to_string());
            }
        }
    }

    /// Devices this connection might belong to.
    fn candidates(&self, model: &str, l: &Link) -> Vec<Candidate> {
        let mut v: Vec<Candidate> = self
            .s
            .devices
            .iter()
            .filter(|d| d.model == model && !d.links.iter().any(|o| o.key == l.key))
            // Still unanswered itself: asking about both would go round in circles.
            .filter(|d| !d.links.iter().all(|o| self.s.open.contains(&o.key)))
            .filter(|d| !self.s.rejected.contains(&(l.key.clone(), d.uuid.clone())))
            // Two units on one kind of connection at the same time are two devices.
            .filter(|d| !d.links.iter().any(|o| o.connection == l.connection && self.present.contains_key(&o.key)))
            // Two units that each told their own number over the same kind of connection, too.
            .filter(|d| !d.links.iter().any(|o| o.connection == l.connection && o.unit.is_some() && l.unit.is_some() && o.unit != l.unit))
            .map(|d| self.candidate(d))
            .collect();
        v.sort_by_key(|c| (!c.present, std::cmp::Reverse(c.last_seen)));
        v
    }

    fn candidate(&self, d: &Device) -> Candidate {
        let mut connections: Vec<Connection> = Vec::new();
        for l in &d.links {
            if !connections.contains(&l.connection) {
                connections.push(l.connection);
            }
        }
        Candidate {
            uuid: d.uuid.clone(),
            name: d.title().to_string(),
            model: d.model.clone(),
            connections,
            last_seen: d.links.iter().map(|l| l.last_seen).max().unwrap_or(0),
            present: d.links.iter().any(|l| self.present.contains_key(&l.key)),
        }
    }

    /// Devices `uuid` could be merged with (same model), for the manual choice.
    pub fn others(&self, uuid: &str) -> Vec<Candidate> {
        let Some(me) = self.device(uuid) else { return Vec::new() };
        self.s.devices.iter().filter(|d| d.uuid != uuid && d.model == me.model).map(|d| self.candidate(d)).collect()
    }

    // ---- the owner's decisions ----------------------------------------------------------------

    fn remember(&mut self, change: Change, text: String, before: Vec<Device>, after: Vec<String>, rejected: BTreeSet<(String, String)>) -> Result<String, String> {
        let id = ps_profiles::new_id();
        // Both configurations, as they were.
        for u in before.iter().map(|d| &d.uuid) {
            let from = self.files.join(u);
            if from.is_dir() {
                ps_profiles::schema::copy_tree(&from, &self.backups.join(&id).join(u), false).map_err(|e| format!("The settings could not be backed up, so nothing was changed: {e}"))?;
            }
        }
        self.s.history.push(Undo { id: id.clone(), time: (self.now)(), change, text, before, after, rejected });
        while self.s.history.len() > HISTORY {
            let old = self.s.history.remove(0);
            let _ = std::fs::remove_dir_all(self.backups.join(old.id));
        }
        Ok(id)
    }

    fn move_link(&mut self, key: &str, target: &str, by: LinkedBy, change: Change) -> Result<(), String> {
        let from = self.owner_of(key).ok_or("That connection is not known.")?;
        let to = self.s.devices.iter().position(|d| d.uuid == target).ok_or("That device is not known.")?;
        if from == to {
            return Ok(());
        }
        if self.s.devices[from].model != self.s.devices[to].model {
            return Err("These are different models, so they cannot be one device.".into());
        }
        let l = self.s.devices[from].links.iter().find(|l| l.key == key).expect("own link").clone();
        if self.present.contains_key(key) && self.s.devices[to].links.iter().any(|o| o.connection == l.connection && self.present.contains_key(&o.key)) {
            return Err("Both are connected the same way at the same time, so they are two devices.".into());
        }
        let before = vec![self.s.devices[from].clone(), self.s.devices[to].clone()];
        let text = format!("{} linked to {}", label(l.connection), self.s.devices[to].title());
        let after = before.iter().map(|d| d.uuid.clone()).collect();
        self.remember(change, text, before, after, self.s.rejected.clone())?;
        self.s.devices[from].links.retain(|x| x.key != key);
        self.s.devices[to].links.push(Link { by, ..l });
        self.s.open.remove(key);
        let uuid = self.s.devices[from].uuid.clone();
        self.s.rejected.remove(&(key.to_string(), target.to_string()));
        if self.s.devices[from].links.is_empty() {
            self.adopt(&uuid, target);
            self.s.devices.retain(|d| d.uuid != uuid);
            self.s.rejected.retain(|(_, u)| *u != uuid);
        }
        Ok(())
    }

    /// Files only the disappearing device has move to the one that stays; where both have one, the
    /// one that stays wins and the other is in the backup.
    fn adopt(&self, from: &str, to: &str) {
        let (from, to) = (self.files.join(from), self.files.join(to));
        if let Ok(rd) = std::fs::read_dir(&from) {
            let _ = std::fs::create_dir_all(&to);
            for e in rd.flatten() {
                let dst = to.join(e.file_name());
                if !dst.exists() {
                    let _ = std::fs::copy(e.path(), dst);
                }
            }
        }
        let _ = std::fs::remove_dir_all(from);
    }

    /// Yes: the connection belongs to `target`.
    pub fn link(&mut self, key: &str, target: &str) -> Result<(), String> {
        self.move_link(key, target, LinkedBy::Owner, Change::Link)?;
        self.save()
    }

    /// No: remembered for every device that was offered.
    pub fn reject(&mut self, key: &str) -> Result<(), String> {
        let d = self.owner_of(key).ok_or("That connection is not known.")?;
        let (model, link) = (self.s.devices[d].model.clone(), self.s.devices[d].links.iter().find(|l| l.key == key).expect("own link").clone());
        for c in self.candidates(&model, &link) {
            self.s.rejected.insert((key.to_string(), c.uuid));
        }
        self.s.open.remove(key);
        self.save()
    }

    /// Takes a connection out of its device. It gets an identity of its own and a copy of the
    /// settings, and is not asked about again.
    pub fn unlink(&mut self, key: &str) -> Result<String, String> {
        let d = self.owner_of(key).ok_or("That connection is not known.")?;
        if self.s.devices[d].links.len() < 2 {
            return Err("This is the device's only connection.".into());
        }
        let before = self.s.devices[d].clone();
        let l = before.links.iter().find(|l| l.key == key).expect("own link").clone();
        let new = uuid();
        self.remember(Change::Unlink, format!("{} separated from {}", label(l.connection), before.title()), vec![before.clone()], vec![before.uuid.clone(), new.clone()], self.s.rejected.clone())?;
        let src = self.files.join(&before.uuid);
        if src.is_dir() {
            ps_profiles::schema::copy_tree(&src, &self.files.join(&new), false).map_err(|e| e.to_string())?;
        }
        self.s.devices[d].links.retain(|x| x.key != key);
        for o in &before.links {
            self.s.rejected.insert((o.key.clone(), new.clone()));
        }
        self.s.rejected.insert((key.to_string(), before.uuid.clone()));
        self.s.devices.push(Device { uuid: new.clone(), name: None, links: vec![Link { by: LinkedBy::First, ..l }], ..before });
        self.save()?;
        Ok(new)
    }

    /// Makes `other` part of `keep`. Where both have settings, `keep`'s are used.
    pub fn merge(&mut self, keep: &str, other: &str) -> Result<(), String> {
        let (k, o) = (self.device(keep).ok_or("That device is not known.")?.clone(), self.device(other).ok_or("That device is not known.")?.clone());
        if keep == other || k.model != o.model {
            return Err("Only two devices of the same model can be one device.".into());
        }
        if o.links.iter().any(|a| self.is_present(&a.key) && k.links.iter().any(|b| b.connection == a.connection && self.is_present(&b.key))) {
            return Err("Both are connected the same way at the same time, so they are two devices.".into());
        }
        self.remember(Change::Merge, format!("{} merged into {}", o.title(), k.title()), vec![k.clone(), o.clone()], vec![k.uuid.clone()], self.s.rejected.clone())?;
        let t = self.s.devices.iter_mut().find(|d| d.uuid == keep).expect("kept device");
        t.links.extend(o.links.iter().cloned().map(|l| Link { by: LinkedBy::Owner, ..l }));
        if t.name.is_none() {
            t.name = o.name.clone();
        }
        for l in o.links.iter().chain(&k.links) {
            self.s.open.remove(&l.key);
            self.s.rejected.remove(&(l.key.clone(), keep.to_string()));
        }
        self.adopt(other, keep);
        self.s.devices.retain(|d| d.uuid != other);
        self.s.rejected.retain(|(_, u)| u != other);
        self.save()
    }

    /// Takes a link, unlink or merge back, with the settings both devices had. Refused when the
    /// same devices were changed again since: those changes have to be undone first.
    pub fn undo(&mut self, id: &str) -> Result<(), String> {
        let i = self.s.history.iter().position(|u| u.id == id).ok_or("That change can no longer be undone.")?;
        let u = self.s.history[i].clone();
        let mine: BTreeSet<&String> = u.after.iter().chain(u.before.iter().map(|d| &d.uuid)).collect();
        if self.s.history[i + 1..].iter().any(|n| n.after.iter().chain(n.before.iter().map(|d| &d.uuid)).any(|x| mine.contains(x))) {
            return Err("Undo the later change to these devices first.".into());
        }
        // Connections first seen since then stay with the device they were added to.
        let known: BTreeSet<&String> = u.before.iter().flat_map(|d| d.links.iter().map(|l| &l.key)).collect();
        let mut back = u.before.clone();
        for d in self.s.devices.iter().filter(|d| u.after.contains(&d.uuid)) {
            for l in &d.links {
                if known.contains(&l.key) {
                    for b in back.iter_mut().flat_map(|b| b.links.iter_mut()).filter(|b| b.key == l.key) {
                        *b = Link { by: b.by, ..l.clone() };
                    }
                } else if let Some(b) = back.iter_mut().find(|b| b.uuid == d.uuid) {
                    b.links.push(l.clone());
                }
            }
        }
        // The settings of now are kept next to the ones that come back.
        for x in &mine {
            let dir = self.files.join(x);
            if dir.is_dir() {
                let _ = ps_profiles::schema::copy_tree(&dir, &self.backups.join(format!("{id}-undone")).join(x), false);
            }
            let saved = self.backups.join(id).join(x);
            let _ = std::fs::remove_dir_all(&dir);
            if saved.is_dir() {
                ps_profiles::schema::copy_tree(&saved, &dir, false).map_err(|e| e.to_string())?;
            }
        }
        self.s.devices.retain(|d| !u.after.contains(&d.uuid) && !u.before.iter().any(|b| b.uuid == d.uuid));
        // Undoing a link or merge is the answer "different devices".
        self.s.rejected = u.rejected.clone();
        if u.change != Change::Unlink {
            for a in &back {
                for b in back.iter().filter(|b| b.uuid != a.uuid) {
                    self.s.rejected.extend(a.links.iter().map(|l| (l.key.clone(), b.uuid.clone())));
                }
            }
        }
        self.s.devices.extend(back);
        self.s.history.remove(i);
        self.save()
    }

    pub fn rename(&mut self, uuid: &str, name: &str) -> Result<(), String> {
        let d = self.s.devices.iter_mut().find(|d| d.uuid == uuid).ok_or("That device is not known.")?;
        let name: String = name.trim().chars().filter(|c| !c.is_control()).take(60).collect();
        d.name = (!name.is_empty() && name != d.product).then_some(name);
        self.save()
    }

    /// Forgets a connection that is not in use. The device goes with its last connection; its
    /// settings stay in the backup.
    pub fn forget(&mut self, key: &str) -> Result<(), String> {
        if self.is_present(key) {
            return Err("This connection is in use. Disconnect it first.".into());
        }
        let d = self.owner_of(key).ok_or("That connection is not known.")?;
        self.s.devices[d].links.retain(|l| l.key != key);
        self.s.rejected.retain(|(k, _)| k != key);
        self.s.open.remove(key);
        if self.s.devices[d].links.is_empty() {
            let uuid = self.s.devices.remove(d).uuid;
            let dir = self.files.join(&uuid);
            if dir.is_dir() && ps_profiles::schema::copy_tree(&dir, &self.backups.join("forgotten").join(&uuid), false).is_ok() {
                let _ = std::fs::remove_dir_all(dir);
            }
        }
        self.save()
    }
}

pub fn label(c: Connection) -> &'static str {
    match c {
        Connection::Wired => "USB cable",
        Connection::Receiver => "2.4 GHz receiver",
        Connection::Bluetooth => "Bluetooth",
    }
}

/// A random version 4 UUID. The random bytes come from the standard library's seeded hasher
/// (seeded by the operating system) and the clock.
fn uuid() -> String {
    use std::hash::{BuildHasher, Hasher};
    let mut h = Sha256::new();
    for i in 0..4u8 {
        let mut r = std::collections::hash_map::RandomState::new().build_hasher();
        r.write_u8(i);
        h.update(r.finish().to_le_bytes());
    }
    h.update(ps_profiles::new_id());
    let mut b = [0u8; 16];
    b.copy_from_slice(&h.finalize()[..16]);
    b[6] = b[6] & 0x0F | 0x40;
    b[8] = b[8] & 0x3F | 0x80;
    let x: String = b.iter().map(|v| format!("{v:02x}")).collect();
    format!("{}-{}-{}-{}-{}", &x[..8], &x[8..12], &x[12..16], &x[16..20], &x[20..])
}

#[cfg(test)]
mod tests;
