//! Device model shared by discovery, adapters and the UI.
//!
//! The UI is generated from [`Capabilities`]: every page and control a device type has in the
//! Synapse-style layout exists for every device, and each feature carries a [`Support`] class that
//! says whether it works and, if not, why (brief §7).

use serde::{Deserialize, Serialize};

/// How a physical device is connected.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Connection {
    Wired,
    Receiver,
    Bluetooth,
}

/// Broad device category; selects the page set and illustration style.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum DeviceKind {
    Keyboard,
    Mouse,
    Mousepad,
    Receiver,
    Other,
}

/// Support class of one feature on one connection (brief §7). Never confuse `NotImplemented`
/// with `PhysicallyUnsupported`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Support {
    /// Works, implemented by the device firmware.
    Hardware,
    /// Works, emulated by Peripheral Studio in software.
    Software,
    /// Works only over the cable.
    RequiresWired,
    /// Works only while the Peripheral Studio background service runs.
    RequiresService,
    /// The hardware cannot do this.
    PhysicallyUnsupported,
    /// The hardware can, Peripheral Studio does not yet.
    NotImplemented,
    /// Implemented from a verified protocol capture, but not yet tested end to end on this device.
    /// Editing and preview work; sending to the device stays off until hardware output is enabled.
    NotVerified,
}

impl Support {
    /// True when the control may be enabled in the UI.
    pub fn usable(self) -> bool {
        matches!(self, Support::Hardware | Support::Software)
    }
}

/// A configurable feature as shown in the UI.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Feature {
    /// Stable id, e.g. `lighting.effect`, `keys.remap`, `power.sleep`.
    pub id: String,
    /// Page (Synapse tab) the feature lives on, e.g. `customize`, `lighting`.
    pub page: String,
    pub label: String,
    pub support: Support,
    /// Plain-language explanation shown next to a disabled control.
    pub note: Option<String>,
}

/// One Synapse-style tab of a device page.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Page {
    pub id: String,
    pub label: String,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct Capabilities {
    pub pages: Vec<Page>,
    pub features: Vec<Feature>,
}

/// State of the identity check that runs before a device is trusted with any command.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case", tag = "state", content = "detail")]
pub enum Identity {
    /// Read-only probe answered as expected for this adapter.
    Confirmed(String),
    /// Matched by USB ids only (no probe exists or was allowed yet). No writes.
    IdsOnly(String),
    /// Probe could not run (for example the vendor app holds the channel). No writes.
    Deferred(String),
    /// Probe answered differently: treat as unsupported, read-only.
    Mismatch(String),
}

impl Identity {
    pub fn allows_writes(&self) -> bool {
        matches!(self, Identity::Confirmed(_))
    }
}

/// 8-bit RGB colour. Serialized as `"#rrggbb"`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub struct Rgb {
    pub r: u8,
    pub g: u8,
    pub b: u8,
}

impl Rgb {
    pub const BLACK: Rgb = Rgb::new(0, 0, 0);
    pub const WHITE: Rgb = Rgb::new(255, 255, 255);

    pub const fn new(r: u8, g: u8, b: u8) -> Self {
        Self { r, g, b }
    }

    pub fn hex(self) -> String {
        format!("#{:02x}{:02x}{:02x}", self.r, self.g, self.b)
    }

    pub fn parse(s: &str) -> Option<Self> {
        let s = s.strip_prefix('#').unwrap_or(s);
        if s.len() != 6 || !s.is_ascii() {
            return None;
        }
        let v = u32::from_str_radix(s, 16).ok()?;
        Some(Self::new((v >> 16) as u8, (v >> 8) as u8, v as u8))
    }
}

impl Serialize for Rgb {
    fn serialize<S: serde::Serializer>(&self, s: S) -> std::result::Result<S::Ok, S::Error> {
        s.serialize_str(&self.hex())
    }
}

impl<'de> Deserialize<'de> for Rgb {
    fn deserialize<D: serde::Deserializer<'de>>(d: D) -> std::result::Result<Self, D::Error> {
        let s = String::deserialize(d)?;
        Rgb::parse(&s).ok_or_else(|| serde::de::Error::custom(format!("invalid colour {s:?}")))
    }
}

/// One key or control of a device drawing, in key units (1u = one alphanumeric key).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct KeyPos {
    pub id: String,
    pub label: String,
    pub x: f32,
    pub y: f32,
    pub w: f32,
    pub h: f32,
    /// LED slot in the device's colour tables; `None` for unlit controls.
    pub led: Option<u16>,
    /// `key` or `knob`.
    pub shape: String,
}

/// Physical layout of a device: the single source for drawings, selection and spatial effects.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Layout {
    pub width: f32,
    pub height: f32,
    /// Number of LED slots in the device's colour tables (may exceed the number of keys).
    pub led_slots: u16,
    pub keys: Vec<KeyPos>,
    /// Model drawing (outline and unlit details) for definition-driven devices; `None` for the
    /// devices with a hand-drawn canvas (F75, Naga Pro, ASUS keyboard).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub art: Option<Art>,
    /// Physical arrangement drawn (`ANSI`, `ISO`, `JIS`…) and the ones the owner can choose from.
    /// Empty when there is no choice.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub variants: Vec<String>,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub variant: String,
}

/// An original, simplified drawing of a device in the same units as its [`Layout`]
/// (millimetres for mice and mousepads, key units for keyboards).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Art {
    /// `keyboard`, `mouse` or `mousepad`.
    pub kind: String,
    /// Body outline as an SVG path in layout units.
    pub outline: String,
    /// Unlit details: buttons, scroll wheel, knob, screen, cable, indicators.
    #[serde(default)]
    pub parts: Vec<ArtPart>,
    /// How the drawing was made: `reference` (checked against dimensions and photos) or
    /// `approximate` (family outline scaled to the documented size).
    pub accuracy: String,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ArtPart {
    /// `button`, `wheel`, `knob`, `screen`, `indicator`, `cable`, `line`.
    pub kind: String,
    #[serde(default)]
    pub label: String,
    pub x: f32,
    pub y: f32,
    pub w: f32,
    pub h: f32,
    /// Corner radius (rectangles) in layout units.
    #[serde(default)]
    pub r: f32,
    /// Free-form SVG path for `line` parts.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub path: Option<String>,
}

impl Layout {
    /// Keys that carry an LED, with their slot.
    pub fn leds(&self) -> impl Iterator<Item = (&KeyPos, u16)> {
        self.keys.iter().filter_map(|k| k.led.map(|l| (k, l)))
    }
}

/// How far support for a device has been proven. Shown in the app; it never grants hardware access.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum SupportLevel {
    /// Tested on the device by the project.
    Verified,
    /// Confirmed by owners whose test reports were accepted.
    Community,
    /// A driver exists, but nobody has tested it on this device.
    Untested,
    /// The model is recognised; there is no driver.
    Known,
    /// Neither a definition nor the name catalogue has it.
    #[default]
    Unknown,
}

/// One physical device, however many HID interfaces it exposes.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DeviceInfo {
    /// Stable id for this physical device while it stays plugged in (parent USB instance id).
    pub id: String,
    /// Adapter that claimed it, e.g. `aula-f75`; `None` for unsupported devices.
    pub adapter: Option<String>,
    pub name: String,
    pub vendor: String,
    pub kind: DeviceKind,
    pub connection: Connection,
    pub vid: u16,
    pub pid: u16,
    pub firmware: Option<String>,
    pub identity: Identity,
    /// Battery percentage when known and verified.
    pub battery: Option<u8>,
    /// Number of HID collections grouped into this device.
    pub interfaces: usize,
    /// Software currently known to drive this device (e.g. "AULA F75 app", "Razer Synapse").
    pub conflicts: Vec<String>,
    /// Software that also changes this device but does not block it (shown as information),
    /// e.g. G-Helper on the ASUS keyboard: it sets the same backlight level as the Fn keys.
    #[serde(default)]
    pub notices: Vec<String>,
    pub capabilities: Capabilities,
    /// Physical layout when the adapter defines one.
    pub layout: Option<Layout>,
    /// What the lighting hardware can show; `None` for devices without lighting support.
    #[serde(default)]
    pub lighting: Option<LightingModel>,
    /// Device-database entry this device was matched to (`ps-devices`), if any.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub definition: Option<String>,
    /// Other database entries the USB ids also match: the UI offers a model choice.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub alternatives: Vec<String>,
    /// Set by discovery from the definition.
    #[serde(default)]
    pub support: SupportLevel,
    /// Serial number the device reports over USB, where it is one that tells devices apart.
    /// Used only to tell identical devices from each other; never shown or exported.
    #[serde(skip)]
    pub serial: Option<String>,
    /// A second connection of the same model is present and nothing tells whether it is this
    /// device or another one like it. Its id, so the owner can have both listed.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub twin: Option<Twin>,
    /// The unit's own serial number, read from the device. Used only to recognise one device on
    /// several connections; never shown, logged or exported.
    #[serde(skip)]
    pub unit: Option<String>,
    /// The physical device this connection belongs to (`ps-identity`), once known.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub physical: Option<String>,
    /// Its other connections that are present now and not listed on their own.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub standby: Vec<Connection>,
}

/// Part of the reason of a [`Identity::Deferred`] receiver whose device is off or asleep.
pub const OFFLINE: &str = "did not answer: it is switched off, asleep or out of range";

impl DeviceInfo {
    /// The receiver is there, the device behind it is not.
    pub fn offline(&self) -> bool {
        matches!(&self.identity, Identity::Deferred(t) if t.contains(OFFLINE))
    }
}

/// See [`DeviceInfo::twin`].
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Twin {
    pub connection: Connection,
    /// Whether the owner said they are two devices (both are listed then).
    pub separate: bool,
}

/// What a device's lighting hardware can physically show. The UI and the output path adapt to it:
/// a monochrome keyboard never gets colour controls, a zone device never pretends to be per-key.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum LightingModel {
    /// One RGB colour per key (every LED slot of the layout).
    PerKeyRgb,
    /// A few RGB zones (each layout entry is one zone).
    ZoneRgb,
    /// One white backlight with `levels` brightness steps including off (4 = Off/Low/Medium/High).
    Monochrome { levels: u8 },
}

/// One HID top-level collection as enumerated by the transport.
#[derive(Debug, Clone, Default)]
pub struct Collection {
    pub path: String,
    pub vid: u16,
    pub pid: u16,
    pub release: u16,
    pub interface: i32,
    pub usage_page: u16,
    pub usage: u16,
    pub product: String,
    pub manufacturer: String,
    pub serial: String,
    /// Instance id of the physical device (USB composite parent or Bluetooth device).
    pub physical_id: String,
}

/// What discovery knows about the machine when an adapter describes a device.
#[derive(Debug, Clone, Default)]
pub struct ProbeContext {
    /// Lower-case executable names of running processes (to detect vendor software).
    pub processes: Vec<String>,
    /// Whether read-only identity probes may run now.
    pub allow_probe: bool,
    /// Adapters whose first contact with the hardware the owner has explicitly permitted (Stage 4
    /// devices: Naga Pro lighting, ASUS keyboard). Without it they are recognised but never
    /// sent anything, not even a read-only probe.
    pub permitted: Vec<String>,
    /// Models of which the owner has several units, on different connections (definition ids).
    pub separate: Vec<String>,
    /// Models the owner chose for devices whose USB ids several products share:
    /// (`VVVV:PPPP`, definition id).
    pub chosen: Vec<(String, String)>,
}

impl ProbeContext {
    pub fn permitted(&self, adapter: &str) -> bool {
        self.permitted.iter().any(|a| a == adapter)
    }

    /// The model the owner chose for these ids, if any.
    pub fn chosen(&self, vid: u16, pid: u16) -> Option<&str> {
        let key = format!("{vid:04X}:{pid:04X}");
        self.chosen.iter().find(|(k, _)| *k == key).map(|(_, d)| d.as_str())
    }

    pub fn running(&self, exe: &str) -> bool {
        self.processes.iter().any(|p| p == exe)
    }
}

/// A hardware adapter (brief §6). Adapters claim collections by USB ids, then describe the
/// physical device: identity (after an allow-listed read-only probe), firmware and capabilities.
pub trait Adapter: Send + Sync {
    fn id(&self) -> &'static str;
    /// Whether this adapter handles collections with these USB ids.
    fn claims(&self, vid: u16, pid: u16) -> bool;
    /// Whether this adapter handles this collection. Defaults to the USB ids; adapters for ids
    /// shared between products also check the product string here.
    fn claims_collection(&self, c: &Collection) -> bool {
        self.claims(c.vid, c.pid)
    }
    /// Describes one physical device from all of its collections.
    fn describe(&self, physical_id: &str, collections: &[Collection], ctx: &ProbeContext) -> DeviceInfo;
}

#[derive(Debug, thiserror::Error)]
pub enum Error {
    #[error("hid: {0}")]
    Hid(String),
    #[error("command 0x{0:02X} is not on this adapter's allow-list")]
    NotAllowed(u8),
    #[error("device identity not confirmed: writes refused")]
    Unconfirmed,
    #[error("unexpected reply: {0}")]
    Reply(String),
    #[error("not supported: {0}")]
    Unsupported(String),
    /// The connection is there but the device behind it is not: a receiver whose mouse is off.
    #[error("not responding: {0}")]
    NotResponding(String),
}

pub type Result<T> = std::result::Result<T, Error>;

/// Small helper for adapters building feature lists.
pub fn feature(id: &str, page: &str, label: &str, support: Support, note: Option<&str>) -> Feature {
    Feature {
        id: id.into(),
        page: page.into(),
        label: label.into(),
        support,
        note: note.map(Into::into),
    }
}

pub fn page(id: &str, label: &str) -> Page {
    Page { id: id.into(), label: label.into() }
}
