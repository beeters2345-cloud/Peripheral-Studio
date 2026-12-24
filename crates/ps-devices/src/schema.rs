//! The device definition format (one JSON file per product in `devices/`).
//!
//! A definition is declarative: it names a built-in protocol family and its parameters, but never
//! contains code. The same format is accepted from community extensions (`device-definition`
//! content), which can therefore describe and draw a device but cannot add new commands.
//!
//! Units: mice and mousepads are drawn in millimetres, keyboards in key units (1u = 19.05 mm).

use serde::{Deserialize, Serialize};

/// Overall support of a product, as shown in the compatibility table.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Status {
    /// Implemented and physically tested on the device.
    Verified,
    /// Implemented from documented protocols; awaiting a physical test.
    ImplementedUnverified,
    /// Some features work, others are unavailable.
    Partial,
    /// Recognised and drawn, but nothing is sent to it.
    DetectionOnly,
    /// Not enough reliable information to support it safely.
    Unsupported,
}

impl Status {
    pub fn label(self) -> &'static str {
        match self {
            Status::Verified => "Verified",
            Status::ImplementedUnverified => "Implemented, unverified",
            Status::Partial => "Partial support",
            Status::DetectionOnly => "Detection only",
            Status::Unsupported => "Unsupported",
        }
    }
}

/// Support of one feature on one product.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum FeatureStatus {
    /// Works and was physically tested.
    Verified,
    /// Implemented from documented commands; awaiting a physical test.
    Unverified,
    /// The hardware can, Peripheral Studio does not (yet).
    NotImplemented,
    /// The hardware cannot.
    Unsupported,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Kind {
    Keyboard,
    Mouse,
    Mousepad,
    /// Docks, bungees, stands and other lit accessories.
    Accessory,
}

impl Kind {
    pub fn core(self) -> ps_core::DeviceKind {
        match self {
            Kind::Keyboard => ps_core::DeviceKind::Keyboard,
            Kind::Mouse => ps_core::DeviceKind::Mouse,
            Kind::Mousepad => ps_core::DeviceKind::Mousepad,
            Kind::Accessory => ps_core::DeviceKind::Other,
        }
    }
}

/// One USB identity of the product.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct UsbId {
    /// Hex, four digits, e.g. "1532".
    pub vid: String,
    pub pid: String,
    pub connection: ps_core::Connection,
    /// Hardware revision or variant this id belongs to, when products share a name.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub revision: Option<String>,
    /// The id is generic (shared with unrelated products): never matched on ids alone.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub generic: bool,
    /// Text the USB product string must contain (case, spaces and dashes ignored) when the ids
    /// are shared between models.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub product: Option<String>,
}

/// Lower-case letters and digits only, for product-string comparisons.
pub fn squash(s: &str) -> String {
    s.chars().filter(|c| c.is_ascii_alphanumeric()).map(|c| c.to_ascii_lowercase()).collect()
}

impl UsbId {
    pub fn ids(&self) -> Option<(u16, u16)> {
        Some((u16::from_str_radix(&self.vid, 16).ok()?, u16::from_str_radix(&self.pid, 16).ok()?))
    }
}

/// Which built-in implementation drives the device, and with what parameters.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "family", rename_all = "snake_case")]
pub enum Protocol {
    /// Handled by a dedicated adapter crate (F75, Naga Pro, ASUS keyboard).
    Adapter { adapter: String },
    /// Razer's 90-byte feature-report protocol (see `razer-chroma`).
    Razer(RazerParams),
    /// AULA keyboards on the F75's report-6 protocol that take only the live per-key frame
    /// (`0x08`, 126 slots). Nothing is written to the keyboard's stored settings; it returns to its
    /// own effect about a second after frames stop (see `aula-f75::live`).
    AulaLive,
    /// AULA keyboards with the SONiX controller: 64-byte feature reports on usage page 0xFF13
    /// (see `aula-sonix`). Live per-LED frames only.
    AulaSonix,
    /// A4Tech Bloody direct colour (feature report 7 on the vendor collection; see `bloody`).
    Bloody(BloodyParams),
    /// Any other family that streams volatile colours over HID (see `ps-drivers`). Experimental:
    /// written from documentation and other projects' published facts, not tested on hardware.
    Direct(DirectParams),
    /// No known safe protocol: recognised and drawn only.
    None,
}

/// The driver in `ps-drivers` that speaks a `direct` device's protocol.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum DirectDriver {
    AsusKeys,
    AsusMouse,
    AsusMouseDirect,
    AsusStand,
    AsusMat,
    AsusTerminal,
    CoolerMasterMm711,
    CorsairBragi,
    CorsairK55,
    CorsairLegacyKeyboard,
    CorsairLegacyMouse,
    CorsairLegacyStrip,
    CorsairVoid,
    EvgaKeyboard,
    HyperxFrame,
    HyperxHaste,
    HyperxMouseColour,
    HyperxReport07Keys,
    HyperxSurge,
    LogitechPerKey,
    LogitechPerKeyV2,
    LogitechZones,
    RoccatKoneAimo,
    RoccatKoneXp,
    RoccatStrip,
    SteelseriesAerox,
    SteelseriesApex3,
    SteelseriesApexM750,
    SteelseriesRival100,
    SteelseriesRival3,
    SteelseriesRival300,
    SteelseriesRival5,
    SteelseriesSensei,
}

/// How to reach and drive a `direct` device. LED numbers in its drawing are the numbers the
/// device itself uses (key code, zone id or position in the frame, depending on the driver).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct DirectParams {
    pub driver: DirectDriver,
    /// Collection that takes the reports: `[interface, usage page, usage]`. A usage page of 0
    /// means the sources name only the interface (it must then have a single collection).
    pub control: [u16; 3],
    /// Other places the same firmware family puts that collection.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub alt_control: Vec<[u16; 3]>,
    /// The product's own receiver passes the same reports on. Otherwise cable only.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub wireless: bool,
    /// Shortest time between frames in ms (default 40).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub frame_ms: Option<u16>,
    /// Driver options that differ between models (documented at each driver).
    #[serde(default, skip_serializing_if = "std::collections::BTreeMap::is_empty")]
    pub opts: std::collections::BTreeMap<String, i32>,
}

impl DirectParams {
    pub fn opt(&self, name: &str, default: i32) -> i32 {
        self.opts.get(name).copied().unwrap_or(default)
    }
    /// Whether this driver may be used on a connection.
    pub fn works_over(&self, c: ps_core::Connection) -> bool {
        c == ps_core::Connection::Wired || (c == ps_core::Connection::Receiver && self.wireless)
    }
    /// The collections to try, in order.
    pub fn controls(&self) -> impl Iterator<Item = [u16; 3]> + '_ {
        std::iter::once(self.control).chain(self.alt_control.iter().copied())
    }
}

/// A4Tech Bloody direct-colour parameters.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct BloodyParams {
    /// Vendor collection that takes feature report 7: usage page and usage (hex). On the
    /// documented models the usage equals the model id the mouse reports for itself.
    pub usage_page: String,
    pub usage: String,
    /// Number of LED slots in the direct-colour report (byte 8 + 3·n).
    pub leds: u8,
}

impl BloodyParams {
    pub fn page(&self) -> u16 {
        u16::from_str_radix(&self.usage_page, 16).unwrap_or(0)
    }
    pub fn usage(&self) -> u16 {
        u16::from_str_radix(&self.usage, 16).unwrap_or(0)
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct RazerParams {
    /// Transaction id byte (hex string, e.g. "0x1F").
    pub transaction_id: String,
    /// Custom-frame command form: `extended` (0F/03), `standard` (03/0B) or `none`.
    pub frame: RazerFrame,
    /// Custom-frame matrix size.
    #[serde(default = "one")]
    pub rows: u8,
    #[serde(default)]
    pub cols: u8,
    /// LED ids (hex, e.g. "0x04") in frame order, for `per_led` devices.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub led_ids: Vec<String>,
    /// Highest DPI the sensor accepts; 0 = DPI not controlled.
    #[serde(default)]
    pub max_dpi: u32,
    /// Polling rates the device accepts, in Hz (empty = not controlled).
    #[serde(default)]
    pub polling: Vec<u32>,
    /// Battery and charging queries apply.
    #[serde(default)]
    pub battery: bool,
    /// Frame interval in ms (rate limit). Wired default 33 ms, wireless 46 ms.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub frame_ms: Option<u16>,
    /// Second transaction id tried by the read-only identity check when the sources disagree.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub alt_transaction_id: Option<String>,
    /// Per-command-group transaction ids where the device uses another one
    /// (`firmware`, `battery`, `dpi`, `polling`, `lighting`).
    #[serde(default, skip_serializing_if = "std::collections::BTreeMap::is_empty")]
    pub tid_overrides: std::collections::BTreeMap<String, String>,
    /// Polling rate uses the HyperPolling commands (00/40, 00/C0) instead of 00/05.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub hyperpolling: bool,
    /// Wait between a command and reading its reply, in microseconds (receivers answer slowly).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub reply_wait_us: Option<u32>,
    /// HID collection carrying the control report: interface, usage page, usage.
    #[serde(default = "control")]
    pub control: [u16; 3],
    /// Other collections the control report may be on (firmware revisions differ), tried in order.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub alt_control: Vec<[u16; 3]>,
}

fn control() -> [u16; 3] {
    [0, 0x0001, 0x0002]
}

fn one() -> u8 {
    1
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum RazerFrame {
    /// `0F/03` rows, activated with `0F/02` effect 08.
    Extended,
    /// `03/0B` rows, activated with `03/0A` effect 05.
    Standard,
    /// `03/0C` single row, activated with `03/0A` effect 05.
    StandardOneRow,
    /// No frame: each LED is set on its own with `03/01` (after `03/00` on and `03/02` static).
    PerLed,
    /// No custom frame (no software lighting).
    None,
}

/// One independently addressable lighting zone (or LED) of a mouse or mousepad.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Zone {
    pub id: String,
    pub label: String,
    /// Index in the custom frame (row * cols + col).
    pub led: u16,
    pub x: f32,
    pub y: f32,
    pub w: f32,
    pub h: f32,
    /// `rect`, `ellipse`, `led` (small dot) or `strip`.
    #[serde(default = "rect")]
    pub shape: String,
}

fn rect() -> String {
    "rect".into()
}

/// A keyboard drawn from rows of keys in key units.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct KeyboardLayout {
    /// Physical variant this layout draws (ANSI, ISO, JIS…).
    pub variant: String,
    #[serde(default)]
    pub rows: Vec<Row>,
    /// Keys placed one by one with their LED slots, for maps that are not one LED per key in
    /// reading order (Razer matrices). Used instead of `rows` when present.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub keys: Vec<ps_core::KeyPos>,
    /// Lights of keys that only some regional versions have, for a layout drawn as ANSI:
    /// `iso1` beside the left Shift, `iso2` beside Enter, and the Japanese `yen`, `ro`,
    /// `muhenkan`, `henkan` and `kana`. See `regional.rs`.
    #[serde(default, skip_serializing_if = "std::collections::BTreeMap::is_empty")]
    pub regional: std::collections::BTreeMap<String, u16>,
    /// Knobs, screens, indicators and strips around the keys.
    #[serde(default)]
    pub extras: Vec<ps_core::ArtPart>,
    /// Case margin around the keys (key units).
    #[serde(default = "margin")]
    pub margin: f32,
    /// Case corner radius (key units).
    #[serde(default)]
    pub radius: f32,
}

fn margin() -> f32 {
    0.45
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Row {
    pub y: f32,
    #[serde(default)]
    pub x: f32,
    /// `"Label"`, `"Label:1.5"` (width in units), `"Label:1:2"` (width and height) or `":0.25"` (gap).
    pub keys: Vec<String>,
    #[serde(default = "one_f")]
    pub h: f32,
}

fn one_f() -> f32 {
    1.0
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Feature {
    pub status: FeatureStatus,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub note: Option<String>,
}

/// One product.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Definition {
    /// Stable id, e.g. `razer-cobra-pro`. Also the adapter id the device runs under, so
    /// permissions, calibration and profiles stay per model.
    pub id: String,
    pub vendor: String,
    pub model: String,
    pub family: String,
    pub kind: Kind,
    pub usb: Vec<UsbId>,
    pub protocol: Protocol,
    pub status: Status,
    /// Added without any hardware test: only a Latest Release version offers to control it.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub experimental: bool,
    /// Owners' test reports for this model were accepted (docs/hardware-tests.md).
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub owner_tested: bool,
    /// Features by id (`lighting`, `zones`, `dpi`, `polling`, `battery`, `remap`, `macros`, …).
    #[serde(default)]
    pub features: std::collections::BTreeMap<String, Feature>,
    /// Mouse and mousepad drawing (millimetres).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub art: Option<ps_core::Art>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub size: Option<[f32; 2]>,
    #[serde(default)]
    pub zones: Vec<Zone>,
    /// Keyboard layouts (one per physical variant).
    #[serde(default)]
    pub keyboards: Vec<KeyboardLayout>,
    /// Plain-language limitations shown on the device page and in the compatibility table.
    #[serde(default)]
    pub limitations: Vec<String>,
    /// Where each fact comes from (URLs, file names).
    #[serde(default)]
    pub sources: Vec<String>,
    /// Set on definitions written by a generator script (which may rewrite them).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub generated: Option<String>,
    /// AULA (BY Tech) model ids: bytes 4–5 of the read-only `0x82` identity reply, hex. Tells
    /// apart keyboards that share the F75's USB ids.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub model_ids: Vec<String>,
}

impl Definition {
    pub fn matches(&self, vid: u16, pid: u16) -> Option<&UsbId> {
        self.usb.iter().find(|u| u.ids() == Some((vid, pid)))
    }

    /// Whether these ids and product string identify this model (a product requirement, when
    /// present, must be met).
    pub fn matches_product(&self, vid: u16, pid: u16, product: &str) -> bool {
        self.usb.iter().any(|u| u.ids() == Some((vid, pid)) && u.product.as_deref().is_none_or(|want| squash(product).contains(&squash(want))))
    }

    /// The AULA model id as a number, if listed.
    pub fn has_model_id(&self, id: u16) -> bool {
        self.model_ids.iter().any(|m| u16::from_str_radix(m, 16).ok() == Some(id))
    }

    pub fn feature(&self, id: &str) -> Option<FeatureStatus> {
        self.features.get(id).map(|f| f.status)
    }

    pub fn bloody(&self) -> Option<&BloodyParams> {
        match &self.protocol {
            Protocol::Bloody(p) => Some(p),
            _ => None,
        }
    }

    /// Driven through `ps-drivers`' experimental direct-colour layer.
    pub fn direct(&self) -> Option<&DirectParams> {
        match &self.protocol {
            Protocol::Direct(p) => Some(p),
            _ => None,
        }
    }

    /// Driven by software frames through a built-in protocol other than Razer's, with lighting
    /// that is implemented (verified or not) and a drawing to render it on.
    pub fn soft_lighting(&self) -> bool {
        matches!(self.protocol, Protocol::AulaLive | Protocol::AulaSonix | Protocol::Bloody(_) | Protocol::Direct(_))
            && self.controllable()
            && matches!(self.feature("lighting"), Some(FeatureStatus::Verified | FeatureStatus::Unverified))
            && (!self.zones.is_empty() || !self.keyboards.is_empty())
    }

    pub fn razer(&self) -> Option<&RazerParams> {
        match &self.protocol {
            Protocol::Razer(p) => Some(p),
            _ => None,
        }
    }

    pub fn support_level(&self) -> ps_core::SupportLevel {
        match self.status {
            Status::Verified => ps_core::SupportLevel::Verified,
            _ if !self.controllable() => ps_core::SupportLevel::Known,
            _ if self.owner_tested => ps_core::SupportLevel::Community,
            _ => ps_core::SupportLevel::Untested,
        }
    }

    /// Whether Peripheral Studio may ever send this device anything.
    pub fn controllable(&self) -> bool {
        !matches!(self.protocol, Protocol::None) && !matches!(self.status, Status::DetectionOnly | Status::Unsupported)
    }

    /// Whether this version of the app offers to control it: experimental models need the
    /// Latest Release version.
    pub fn offered(&self) -> bool {
        self.controllable() && (!self.experimental || crate::experimental())
    }
}
