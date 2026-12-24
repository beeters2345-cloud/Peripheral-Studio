//! Names for USB devices Peripheral Studio recognises but has no definition for.
//!
//! A sorted table of ids inside the executable: nothing is loaded at start-up, and one lookup is
//! a binary search. It only ever gives a name; it never makes a device controllable.
//! Written by `tools/devices/export_catalog.py`.

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum What {
    /// One product uses these ids.
    Named,
    /// Several products share these ids: the name would be a guess.
    Shared,
    /// The device is waiting for a firmware update. It is left alone.
    UpdateMode,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Known {
    pub what: What,
    /// `keyboard`, `mouse`, `mousepad`, `receiver`, `laptop` (part of a laptop) or `other`.
    pub kind: &'static str,
    pub vendor: &'static str,
    pub model: &'static str,
}

pub fn lookup(vid: u16, pid: u16) -> Option<Known> {
    let key = u32::from(vid) << 16 | u32::from(pid);
    let i = crate::CATALOG.binary_search_by_key(&key, |e| e.0).ok()?;
    let (_, line) = crate::CATALOG[i];
    let mut f = line.split('\t');
    let what = match f.next()? {
        "shared" => What::Shared,
        "update" => What::UpdateMode,
        _ => What::Named,
    };
    Some(Known { what, kind: f.next()?, vendor: f.next()?, model: f.next()? })
}

/// How many USB ids have an entry.
pub fn len() -> usize {
    crate::CATALOG.len()
}
