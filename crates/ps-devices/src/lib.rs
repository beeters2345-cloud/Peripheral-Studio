//! Peripheral Studio's device database.
//!
//! Every supported (or researched) product is one JSON file in `devices/`, embedded at build
//! time and read only when its device is looked up. Discovery looks devices up by USB ids; the UI draws them
//! from the layout built here; the compatibility table in `docs/` is generated from the same data,
//! so the documentation cannot drift from what the app does.

pub mod regional;
pub mod catalog;
pub mod wireless;
pub mod docs;
pub mod schema;

use std::collections::BTreeSet;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{OnceLock, RwLock};

use ps_core::{Art, Capabilities, Collection, Connection, DeviceInfo, Identity, KeyPos, Layout, Support, feature, page};
pub use schema::*;

include!(concat!(env!("OUT_DIR"), "/files.rs"));

/// One built-in definition: what is needed to find it, and its text. The text stays in the
/// executable and is parsed only when that model is looked up, so the size of the database does
/// not matter at start-up.
struct Entry {
    id: &'static str,
    model_ids: &'static [&'static str],
    text: &'static str,
}

fn cells() -> &'static [OnceLock<Option<Box<Definition>>>] {
    static CELLS: OnceLock<Box<[OnceLock<Option<Box<Definition>>>]>> = OnceLock::new();
    CELLS.get_or_init(|| ENTRIES.iter().map(|_| OnceLock::new()).collect())
}

fn entry(i: usize) -> Option<&'static Definition> {
    cells()[i]
        .get_or_init(|| match serde_json::from_str::<Definition>(ENTRIES[i].text) {
            Ok(d) => Some(Box::new(d)),
            // Invalid built-in files fail the test suite; at run time they are skipped.
            Err(e) => {
                eprintln!("device definition {} is invalid: {e}", ENTRIES[i].id);
                None
            }
        })
        .as_deref()
}

/// Every built-in definition, sorted by id. This reads them all: use [`get`] or [`lookup`]
/// for a connected device.
pub fn all() -> Vec<&'static Definition> {
    (0..ENTRIES.len()).filter_map(entry).collect()
}

/// How many built-in definitions have been read so far (diagnostics and tests).
pub fn loaded() -> usize {
    cells().iter().filter(|c| c.get().is_some()).count()
}

static EXPERIMENTAL: AtomicBool = AtomicBool::new(false);

/// Experimental drivers are offered only by the Latest Release version. A Stable version still
/// recognises their devices but offers no control. Off until the app says which it is.
pub fn set_experimental(on: bool) {
    EXPERIMENTAL.store(on, Ordering::Relaxed);
}

pub fn experimental() -> bool {
    EXPERIMENTAL.load(Ordering::Relaxed)
}

/// Shown on the device page of every experimental model.
pub const EXPERIMENTAL_NOTICE: &str =
    "Experimental: this lighting driver has not been tested on this device. It is off until you turn on Sync, and it only sends temporary colours.";

// ---- community overlay --------------------------------------------------------------------------

/// Definitions from installed community packages: new devices, and built-in devices with a
/// community layout applied. They are looked up before the built-in ones.
static OVERLAY: RwLock<Vec<&'static Definition>> = RwLock::new(Vec::new());

/// Replaces the community overlay (called when packages are installed, enabled or removed).
/// Every definition must already be validated ([`parse_external`] for new devices,
/// [`apply_layout`] for layouts). Replaced definitions stay allocated (a few kilobytes per
/// change, which happens only when the user changes packages).
pub fn set_overlay(defs: Vec<Definition>) {
    let leaked: Vec<&'static Definition> = defs.into_iter().map(|d| &*Box::leak(Box::new(d))).collect();
    if let Ok(mut o) = OVERLAY.write() {
        *o = leaked;
    }
}

fn overlay() -> Vec<&'static Definition> {
    OVERLAY.read().map(|o| o.clone()).unwrap_or_default()
}

/// Whether a definition comes from a community package.
pub fn is_community(id: &str) -> bool {
    overlay().iter().any(|d| d.id == id) && builtin_index(id).is_none()
}

/// Built-in definitions and community ones, community first where an id is in both.
pub fn all_with_overlay() -> Vec<&'static Definition> {
    let o = overlay();
    let mut v: Vec<&'static Definition> = o.clone();
    v.extend(all().into_iter().filter(|d| !o.iter().any(|x| x.id == d.id)));
    v.sort_by(|a, b| a.id.cmp(&b.id));
    v
}

/// How far support for a described device has been proven: from its definition, else from the
/// name catalogue. An adapter may already have said so for a device without a definition.
pub fn support_level(d: &DeviceInfo) -> ps_core::SupportLevel {
    match d.definition.as_deref().or(d.adapter.as_deref()).and_then(get) {
        Some(def) => def.support_level(),
        None if d.support != ps_core::SupportLevel::Unknown => d.support,
        None if catalog::lookup(d.vid, d.pid).is_some_and(|k| k.what == catalog::What::Named) => ps_core::SupportLevel::Known,
        None => ps_core::SupportLevel::Unknown,
    }
}

fn builtin_get(id: &str) -> Option<&'static Definition> {
    builtin_index(id).and_then(entry)
}

fn builtin_index(id: &str) -> Option<usize> {
    ENTRIES.binary_search_by(|e| e.id.cmp(id)).ok()
}

fn builtin_lookup(vid: u16, pid: u16) -> Vec<&'static Definition> {
    let key = u32::from(vid) << 16 | u32::from(pid);
    let from = BY_ID.partition_point(|&(k, _)| k < key);
    BY_ID[from..].iter().take_while(|&&(k, _)| k == key).filter_map(|&(_, i)| entry(usize::from(i))).collect()
}

pub fn get(id: &str) -> Option<&'static Definition> {
    overlay().into_iter().find(|d| d.id == id).or_else(|| builtin_get(id))
}

/// Definitions whose USB ids match. Usually one; several means the ids are shared and the user
/// picks the model (or a read-only probe tells them apart).
pub fn lookup(vid: u16, pid: u16) -> Vec<&'static Definition> {
    let o = overlay();
    let mut v: Vec<&'static Definition> = builtin_lookup(vid, pid).into_iter().map(|d| o.iter().copied().find(|x| x.id == d.id).unwrap_or(d)).collect();
    v.extend(o.iter().copied().filter(|d| builtin_get(&d.id).is_none() && d.matches(vid, pid).is_some()));
    v
}

/// A community layout for an existing device (`device-layout` package content).
#[derive(Debug, Clone, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct LayoutPackage {
    /// Format version (1).
    pub format: u32,
    /// Id of the definition it draws (built-in or from a community package).
    pub device: String,
    /// Keyboard variants (ISO, JIS, …). They are offered first, so the first becomes the default.
    #[serde(default)]
    pub keyboards: Vec<KeyboardLayout>,
    /// Mouse or mousepad zones, outline and size (replace the device's own).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub zones: Option<Vec<Zone>>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub art: Option<ps_core::Art>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub size: Option<[f32; 2]>,
}

/// The definition with a community layout applied, validated like any definition. The device's
/// protocol, ids and support status are never changed by a layout.
pub fn apply_layout(base: &Definition, l: &LayoutPackage) -> Result<Definition, String> {
    if l.format != 1 {
        return Err(format!("layout format {} is not supported (this build reads format 1)", l.format));
    }
    if l.device != base.id {
        return Err(format!("layout is for {}, not {}", l.device, base.id));
    }
    let mut d = base.clone();
    match base.kind {
        Kind::Keyboard => {
            if l.keyboards.is_empty() {
                return Err("a keyboard layout needs at least one entry in keyboards".into());
            }
            if l.zones.is_some() || l.art.is_some() {
                return Err("keyboard layouts use keyboards, not zones or art".into());
            }
            let mut seen = BTreeSet::new();
            for k in &l.keyboards {
                if !seen.insert(k.variant.clone()) {
                    return Err(format!("variant {:?} appears twice", k.variant));
                }
                keyboard_keys(k).map_err(|e| format!("variant {:?}: {e}", k.variant))?;
            }
            d.keyboards.retain(|k| !seen.contains(&k.variant));
            let mut ks = l.keyboards.clone();
            ks.extend(d.keyboards);
            d.keyboards = ks;
        }
        _ => {
            if !l.keyboards.is_empty() {
                return Err("only keyboards take keyboard layouts".into());
            }
            if l.zones.is_none() && l.art.is_none() && l.size.is_none() {
                return Err("the layout changes nothing (zones, art or size)".into());
            }
            if let Some(z) = &l.zones {
                d.zones = z.clone();
            }
            if l.art.is_some() {
                d.art = l.art.clone();
            }
            if l.size.is_some() {
                d.size = l.size;
            }
        }
    }
    let problems = validate(&d);
    if !problems.is_empty() {
        return Err(problems.join("; "));
    }
    // A layout must not leave LEDs the device has without a place, or invent new ones.
    if let (Some(before), Some(after)) = (layout(base), layout(&d))
        && base.kind != Kind::Keyboard
        && after.led_slots > before.led_slots.max(1)
    {
        return Err(format!("the layout uses {} LED slots; the device has {}", after.led_slots, before.led_slots));
    }
    Ok(d)
}

/// Definitions matching the ids and the USB product string. Several means the user is asked.
pub fn lookup_product(vid: u16, pid: u16, product: &str) -> Vec<&'static Definition> {
    lookup(vid, pid).into_iter().filter(|d| d.matches_product(vid, pid, product)).collect()
}

/// The definition with this AULA model id (see `Definition::model_ids`).
pub fn by_model_id(id: u16) -> Option<&'static Definition> {
    overlay().into_iter().find(|d| d.has_model_id(id)).or_else(|| {
        let hex = format!("{id:04X}");
        ENTRIES.iter().position(|e| e.model_ids.iter().any(|m| m.eq_ignore_ascii_case(&hex))).and_then(entry)
    })
}

/// Parses and validates one definition (built-in or from an extension).
pub fn parse(text: &str) -> Result<Definition, String> {
    let d: Definition = serde_json::from_str(text).map_err(|e| e.to_string())?;
    let problems = validate(&d);
    if problems.is_empty() { Ok(d) } else { Err(problems.join("; ")) }
}

/// Checks a definition from outside the app (a future community extension) with stricter rules
/// than the built-in ones. It may describe a device and its drawing, and it may use the shared
/// Razer protocol family with documented parameters, but it can never:
/// * claim `verified` (only the maintainers set that, after testing on the device);
/// * attach itself to a dedicated adapter (`protocol.adapter`), which is executable code;
/// * reuse an id or USB ids that a built-in definition already owns, unless both are marked shared.
///
/// A definition that passes still gets no hardware access: the owner must allow each model in
/// Settings, exactly as for built-in unverified models.
pub fn parse_external(text: &str) -> Result<Definition, String> {
    let d = parse(text)?;
    let mut p = Vec::new();
    if d.owner_tested {
        p.push("community definitions cannot claim accepted owner tests".to_string());
    }
    if d.status == Status::Verified || d.features.values().any(|f| f.status == FeatureStatus::Verified) {
        p.push("community definitions cannot claim verified support".to_string());
    }
    if matches!(d.protocol, Protocol::Adapter { .. }) {
        p.push("community definitions cannot use a dedicated adapter".to_string());
    }
    if builtin_get(&d.id).is_some() {
        p.push(format!("id {:?} is a built-in definition", d.id));
    }
    for u in &d.usb {
        let (Ok(v), Ok(pid)) = (u16::from_str_radix(&u.vid, 16), u16::from_str_radix(&u.pid, 16)) else { continue };
        for b in builtin_lookup(v, pid) {
            if !(u.generic && b.usb.iter().any(|x| x.generic && x.vid.eq_ignore_ascii_case(&u.vid) && x.pid.eq_ignore_ascii_case(&u.pid))) {
                p.push(format!("USB ids {}:{} belong to the built-in {}", u.vid, u.pid, b.id));
            }
        }
    }
    if p.is_empty() { Ok(d) } else { Err(p.join("; ")) }
}

/// Every rule a definition must follow. Returns the problems found (empty = valid).
pub fn validate(d: &Definition) -> Vec<String> {
    let mut p = Vec::new();
    let id_ok = !d.id.is_empty() && d.id.chars().all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '-');
    if !id_ok {
        p.push(format!("id {:?} must be lower-case letters, digits and dashes", d.id));
    }
    if d.usb.is_empty() {
        p.push("at least one USB id is required".into());
    }
    for u in &d.usb {
        if u.vid.len() != 4 || u.pid.len() != 4 || u.ids().is_none() {
            p.push(format!("USB id {}:{} must be two four-digit hex numbers", u.vid, u.pid));
        }
    }
    let mut seen = BTreeSet::new();
    for u in &d.usb {
        if !seen.insert((u.vid.to_ascii_uppercase(), u.pid.to_ascii_uppercase())) {
            p.push(format!("USB id {}:{} is listed twice", u.vid, u.pid));
        }
    }
    if let Protocol::Razer(r) = &d.protocol {
        for t in std::iter::once(&r.transaction_id).chain(&r.alt_transaction_id).chain(r.tid_overrides.values()) {
            if parse_hex(t).is_none() {
                p.push(format!("transaction id {t:?} is not a hex byte"));
            }
        }
        for k in r.tid_overrides.keys() {
            if !["firmware", "battery", "dpi", "polling", "lighting"].contains(&k.as_str()) {
                p.push(format!("unknown command group {k:?} in tid_overrides"));
            }
        }
        if r.frame == RazerFrame::PerLed {
            if r.rows != 1 || usize::from(r.cols) != r.led_ids.len() {
                p.push("a per-LED device has one row with one column per listed LED id".into());
            }
            if r.led_ids.iter().any(|t| parse_hex(t).is_none()) {
                p.push("LED ids must be hex bytes".into());
            }
        } else if !r.led_ids.is_empty() {
            p.push("LED ids are only used by per-LED devices".into());
        }
        if r.frame == RazerFrame::StandardOneRow && r.rows != 1 {
            p.push("a one-row frame has exactly one row".into());
        }
        if !r.polling.iter().all(|hz| [125, 250, 500, 1000, 2000, 4000, 8000].contains(hz)) {
            p.push(format!("polling rates {:?} include one no Razer command encodes", r.polling));
        }
        if r.frame != RazerFrame::None && r.cols == 0 {
            p.push("a Razer custom frame needs cols > 0".into());
        }
        let slots = u16::from(r.rows) * u16::from(r.cols);
        for z in &d.zones {
            if r.frame != RazerFrame::None && z.led >= slots {
                p.push(format!("zone {} uses LED {} outside the {}×{} frame", z.id, z.led, r.rows, r.cols));
            }
        }
        for k in &d.keyboards {
            for key in keyboard_keys(k).unwrap_or_default() {
                if r.frame != RazerFrame::None && key.led.is_some_and(|l| l >= slots) {
                    p.push(format!("key {} uses LED {:?} outside the {}×{} frame", key.id, key.led, r.rows, r.cols));
                }
            }
        }
    }
    // Software-frame protocols: every LED a zone or key names must exist in the device's frame.
    let frame_slots: Option<(u16, &str)> = match &d.protocol {
        Protocol::AulaLive => Some((126, "the 126-slot live frame")),
        // The F75 Max frame is 8 pages of 4-byte records: at most 128 LEDs, ids 0..=255.
        Protocol::AulaSonix => Some((128, "the 128-record live frame")),
        Protocol::Bloody(b) => {
            if b.leds == 0 || 8 + 3 * usize::from(b.leds) > 64 {
                p.push(format!("a Bloody report holds 1..=18 LEDs, not {}", b.leds));
            }
            if parse_hex16(&b.usage_page).is_none() || parse_hex16(&b.usage).is_none() {
                p.push("Bloody usage page and usage must be hex".into());
            }
            Some((u16::from(b.leds), "the direct-colour report"))
        }
        // Numbers are the device's own (key codes, zone ids); no driver has more than this.
        Protocol::Direct(r) => {
            if r.frame_ms.is_some_and(|ms| !(15..=1000).contains(&ms)) {
                p.push("frame_ms must be 15 to 1000".into());
            }
            if r.controls().any(|c| c[1] == 0xFF68) {
                p.push("usage page FF68 is the AULA screen channel and is never written to".into());
            }
            Some((384, "the driver's LED numbers"))
        }
        _ => None,
    };
    if let Some((slots, what)) = frame_slots {
        let sonix = matches!(d.protocol, Protocol::AulaSonix);
        let fits = |l: u16| if sonix { l < 256 } else { l < slots };
        for z in &d.zones {
            if !fits(z.led) {
                p.push(format!("zone {} uses LED {} outside {what}", z.id, z.led));
            }
        }
        let mut count = d.zones.len();
        for k in &d.keyboards {
            let keys = keyboard_keys(k).unwrap_or_default();
            count = count.max(keys.iter().filter(|k| k.led.is_some()).count());
            for key in keys {
                if key.led.is_some_and(|l| !fits(l)) {
                    p.push(format!("key {} uses LED {:?} outside {what}", key.id, key.led));
                }
            }
        }
        if sonix && count > usize::from(slots) {
            p.push(format!("{count} LEDs do not fit {what}"));
        }
        if d.controllable() && d.zones.is_empty() && d.keyboards.iter().all(|k| keyboard_keys(k).unwrap_or_default().iter().all(|k| k.led.is_none())) {
            p.push("a controllable software-frame device needs zones or keys with LEDs".into());
        }
    }
    if matches!(d.kind, Kind::Mouse | Kind::Mousepad | Kind::Accessory) {
        match (&d.art, d.size) {
            (Some(a), Some([w, h])) => {
                if a.outline.trim().is_empty() {
                    p.push("the drawing needs an outline".into());
                }
                for z in &d.zones {
                    if z.x < -0.5 || z.y < -0.5 || z.x + z.w > w + 0.5 || z.y + z.h > h + 0.5 {
                        p.push(format!("zone {} lies outside the {w}×{h} mm drawing", z.id));
                    }
                }
            }
            // A dedicated adapter draws its own device.
            _ if matches!(d.protocol, Protocol::Adapter { .. }) => {}
            _ => p.push("mice and mousepads need `size` [w, h] in mm and `art`".into()),
        }
    }
    if d.kind == Kind::Keyboard && d.keyboards.is_empty() && d.controllable() && !matches!(d.protocol, Protocol::Adapter { .. }) {
        p.push("controllable keyboards need at least one layout".into());
    }
    for m in &d.model_ids {
        if m.len() != 4 || u16::from_str_radix(m, 16).is_err() {
            p.push(format!("model id {m:?} must be four hex digits"));
        }
    }
    let mut zone_ids = BTreeSet::new();
    let mut leds = BTreeSet::new();
    for z in &d.zones {
        if !zone_ids.insert(&z.id) {
            p.push(format!("zone id {} is used twice", z.id));
        }
        if !leds.insert(z.led) {
            p.push(format!("LED {} is assigned to two zones", z.led));
        }
    }
    for k in &d.keyboards {
        if let Err(e) = keyboard_keys(k) {
            p.push(format!("layout {}: {e}", k.variant));
        }
    }
    let controllable = d.controllable();
    if !controllable && d.features.values().any(|f| matches!(f.status, FeatureStatus::Verified | FeatureStatus::Unverified)) {
        p.push("a detection-only or unsupported device cannot list working features".into());
    }
    if d.status == Status::Verified && !d.features.values().any(|f| f.status == FeatureStatus::Verified) {
        p.push("a verified device needs at least one verified feature".into());
    }
    if d.sources.is_empty() {
        p.push("list the sources of the facts".into());
    }
    p
}

pub fn parse_hex(s: &str) -> Option<u8> {
    u8::from_str_radix(s.trim_start_matches("0x").trim_start_matches("0X"), 16).ok()
}

/// The drawing and LED map for a mouse or mousepad, in millimetres.
pub fn zone_layout(d: &Definition) -> Option<Layout> {
    let [w, h] = d.size?;
    let art = d.art.clone()?;
    let slots = match d.razer() {
        Some(r) if r.frame != RazerFrame::None => u16::from(r.rows) * u16::from(r.cols),
        _ => d.zones.iter().map(|z| z.led + 1).max().unwrap_or(0),
    };
    let keys = d
        .zones
        .iter()
        .map(|z| KeyPos { id: z.id.clone(), label: z.label.clone(), x: z.x, y: z.y, w: z.w, h: z.h, led: Some(z.led), shape: z.shape.clone() })
        .collect();
    Some(Layout { width: w, height: h, led_slots: slots, keys, art: Some(art), variants: Vec::new(), variant: String::new() })
}

/// The keyboard drawing for one physical variant, in key units. LED slots follow the key order
/// (row by row) unless the protocol maps them otherwise.
pub fn keyboard_layout(d: &Definition, variant: Option<&str>) -> Option<Layout> {
    let first = d.keyboards.first()?;
    let derived;
    let k = match variant {
        Some(v) => match d.keyboards.iter().find(|k| k.variant == v) {
            Some(k) => k,
            None => {
                derived = regional::derive(first, v)?;
                &derived
            }
        },
        None => first,
    };
    let keys = keyboard_keys(k).ok()?;
    let width = keys.iter().map(|k| k.x + k.w).chain(k.extras.iter().map(|e| e.x + e.w)).fold(0.0, f32::max);
    let height = keys.iter().map(|k| k.y + k.h).chain(k.extras.iter().map(|e| e.y + e.h)).fold(0.0, f32::max);
    let slots = keys.iter().filter_map(|k| k.led).map(|l| l + 1).max().unwrap_or(0);
    let m = k.margin;
    let outline = rounded_rect(-m, -m, width + 2.0 * m, height + 2.0 * m, k.radius);
    let written = d.keyboards.iter().any(|x| x.variant == k.variant);
    let art = Art { kind: "keyboard".into(), outline, parts: k.extras.clone(), accuracy: if written { accuracy(d) } else { "estimated".into() } };
    let variants = regional::options(d);
    let variant = if variants.is_empty() { String::new() } else { k.variant.clone() };
    Some(Layout { width, height, led_slots: slots, keys, art: Some(art), variants, variant })
}

fn accuracy(d: &Definition) -> String {
    d.art.as_ref().map(|a| a.accuracy.clone()).unwrap_or_else(|| "reference".into())
}

/// Expands the rows of a keyboard layout into keys.
pub fn keyboard_keys(k: &KeyboardLayout) -> Result<Vec<KeyPos>, String> {
    if !k.keys.is_empty() {
        let mut ids = BTreeSet::new();
        for key in &k.keys {
            if !ids.insert(key.id.as_str()) {
                return Err(format!("duplicate key id {}", key.id));
            }
            if !(key.w > 0.0 && key.h > 0.0) {
                return Err(format!("key {} has no size", key.id));
            }
        }
        no_overlaps(&k.keys)?;
        return Ok(k.keys.clone());
    }
    let mut out = Vec::new();
    let mut ids = BTreeSet::new();
    let mut led = 0u16;
    for row in &k.rows {
        let mut x = row.x;
        for t in &row.keys {
            // "Label", "Label:w" or "Label:w:h" (h in rows, for keys like a numpad Enter).
            let mut parts = t.splitn(3, ':');
            let label = parts.next().unwrap_or("");
            let w = match parts.next() {
                Some(w) => w.parse::<f32>().map_err(|_| format!("bad width in {t:?}"))?,
                None => 1.0,
            };
            let h = match parts.next() {
                Some(h) => h.parse::<f32>().map_err(|_| format!("bad height in {t:?}"))?,
                None => row.h,
            };
            if !(0.0..=10.0).contains(&w) {
                return Err(format!("width {w} in {t:?} is out of range"));
            }
            if label.is_empty() {
                x += w; // gap
                continue;
            }
            let mut id = label.to_string();
            let mut n = 2;
            while !ids.insert(id.clone()) {
                id = format!("{label}#{n}");
                n += 1;
            }
            out.push(KeyPos { id, label: label.to_string(), x, y: row.y, w, h, led: Some(led), shape: "key".into() });
            led += 1;
            x += w;
        }
    }
    no_overlaps(&out)?;
    Ok(out)
}

/// No two keys may overlap.
fn no_overlaps(keys: &[KeyPos]) -> Result<(), String> {
    for (i, a) in keys.iter().enumerate() {
        for b in &keys[i + 1..] {
            let ox = a.x.max(b.x) < (a.x + a.w).min(b.x + b.w) - 0.01;
            let oy = a.y.max(b.y) < (a.y + a.h).min(b.y + b.h) - 0.01;
            if ox && oy {
                return Err(format!("keys {} and {} overlap", a.id, b.id));
            }
        }
    }
    Ok(())
}

fn rounded_rect(x: f32, y: f32, w: f32, h: f32, r: f32) -> String {
    let r = r.min(w / 2.0).min(h / 2.0).max(0.0);
    format!(
        "M{} {}h{}a{r} {r} 0 0 1 {r} {r}v{}a{r} {r} 0 0 1 -{r} {r}h-{}a{r} {r} 0 0 1 -{r} -{r}v-{}a{r} {r} 0 0 1 {r} -{r}z",
        x + r,
        y,
        w - 2.0 * r,
        h - 2.0 * r,
        w - 2.0 * r,
        h - 2.0 * r
    )
}

/// The layout a definition draws (keyboard: the arrangement the owner chose, else its first).
pub fn layout(d: &Definition) -> Option<Layout> {
    match d.kind {
        Kind::Keyboard => keyboard_layout(d, regional::chosen_for(d).as_deref()),
        _ => zone_layout(d),
    }
}

/// Counts by status, for the compatibility summary.
pub fn counts() -> Vec<(Status, usize)> {
    let mut c: Vec<(Status, usize)> = Vec::new();
    for s in [Status::Verified, Status::ImplementedUnverified, Status::Partial, Status::DetectionOnly, Status::Unsupported] {
        c.push((s, all().into_iter().filter(|d| d.status == s).count()));
    }
    c
}

/// A detection-only device: drawing and explanation, no lighting, nothing sent.
/// Pages and features of a device driven by software frames (AULA live, AULA SONiX, Bloody):
/// lighting, the Chroma Studio and calibration, and every other feature as the database states it.
pub fn soft_capabilities(def: &Definition) -> Capabilities {
    let support = |id: &str| match def.feature(id) {
        Some(FeatureStatus::Verified) => Support::Hardware,
        Some(FeatureStatus::Unverified) => Support::NotVerified,
        Some(FeatureStatus::Unsupported) => Support::PhysicallyUnsupported,
        Some(FeatureStatus::NotImplemented) | None => Support::NotImplemented,
    };
    let note = |id: &str| def.features.get(id).and_then(|f| f.note.clone());
    let mut pages = Vec::new();
    if def.soft_lighting() {
        pages.push(page("lighting", "LIGHTING"));
        pages.push(page("studio", "CHROMA STUDIO"));
        pages.push(page("calibration", "CALIBRATION"));
    }
    let mut features = vec![feature("lighting.live", "lighting", "Lighting effects (software-rendered, volatile)", support("lighting"), note("lighting").as_deref())];
    for (id, page_id, label, key) in [
        ("lighting.hardware", "lighting", "Effects stored on the device", "hardware_effects"),
        ("keys.remap", "customize", "Key assignment", "remap"),
        ("keys.macro", "customize", "Macros", "macros"),
        ("performance.dpi", "performance", "Sensitivity (DPI)", "dpi"),
    ] {
        if def.features.contains_key(key) {
            features.push(feature(id, page_id, label, support(key), note(key).as_deref()));
        }
    }
    Capabilities { pages, features }
}

pub fn detection_info(def: &Definition, physical_id: &str, c: &Collection, interfaces: usize, connection: Connection, alternatives: Vec<String>) -> DeviceInfo {
    let why = def.limitations.first().cloned().unwrap_or_else(|| "Not enough reliable protocol information to control it safely.".into());
    DeviceInfo {
        id: physical_id.to_string(),
        adapter: Some(def.id.clone()),
        name: format!("{} {}", def.vendor, def.model),
        vendor: def.vendor.clone(),
        kind: def.kind.core(),
        connection,
        vid: c.vid,
        pid: c.pid,
        firmware: None,
        identity: Identity::IdsOnly(format!("Recognised as the {} {} (detection only). {why} Nothing is sent to it.", def.vendor, def.model)),
        battery: None,
        interfaces,
        conflicts: Vec::new(),
        notices: Vec::new(),
        capabilities: Capabilities {
            pages: vec![page("about", "OVERVIEW")],
            features: vec![feature(
                "lighting.live",
                "lighting",
                "Lighting",
                Support::NotImplemented,
                def.features.get("lighting").and_then(|f| f.note.as_deref()),
            )],
        },
        layout: layout(def),
        lighting: None,
        definition: Some(def.id.clone()),
        alternatives,
        support: Default::default(),
        serial: None,
        twin: None,
        unit: None,
        physical: None,
        standby: Vec::new(),
    }
}


#[cfg(test)]
mod tests;

fn parse_hex16(s: &str) -> Option<u16> {
    u16::from_str_radix(s, 16).ok()
}
