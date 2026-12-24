//! Extension foundation for a future, free, community-run marketplace.
//!
//! What exists today:
//! * the **manifest** format (`extension.json`, API version [`API_VERSION`]) and its validation;
//! * the **registry index** format (a static JSON file in a GitHub repository; no server);
//! * **integrity** checks (SHA-256 of every packaged file, listed in the registry entry);
//! * **device matching**: which installed or listed extensions apply to a connected USB device;
//! * the **store**: extensions live in `<data>/extensions/<id>/<version>/`, outside the program
//!   folder, so updates and reinstalls keep them.
//!
//! * the **package manager** ([`store`]): install, update, rollback, enable, disable, uninstall,
//!   with checksums, size and type limits, permission approval and registry revocation;
//! * **content checks** ([`content`]) for every kind this build installs.
//!
//! What deliberately does not exist: running native extension code. Every installable kind is
//! data the core validates and interprets; community effects are scripts in PSFX, a sandboxed
//! maths language with no access to files, network, input or hardware (`ps-fx`). Executable kinds
//! (community device drivers, integrations) are reserved in the format and refused by
//! [`Manifest::validate`]; new hardware protocols reach users through reviewed changes to the app.

pub mod compat;
pub mod content;
pub mod store;

use std::collections::BTreeSet;
use std::path::{Path, PathBuf};

use semver::{Version, VersionReq};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};

/// The extension API this build understands.
pub const API_VERSION: u32 = 1;
pub const MANIFEST_FILE: &str = "extension.json";

/// What an extension provides.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum ContentKind {
    /// Device identity, zones and LED layout for hardware an existing protocol already drives.
    DeviceDefinition,
    /// Key/LED geometry for the visual editors.
    DeviceLayout,
    /// A layered lighting scene (Chroma Studio format).
    LightingEffect,
    /// Parameter sets for the built-in ambient algorithms.
    AmbientPreset,
    /// Parameter sets for the built-in audio-reactive effects.
    AudioPreset,
    /// Colour or adaptive calibration data for a device model.
    CalibrationProfile,
    /// Interface colour tokens (validated against the design system's token list).
    Theme,
    /// Settings bundles (profiles) to import.
    Preset,
    /// A device-independent lighting profile (Studio scene).
    LightingProfile,
    /// A multi-device arrangement with shared layers (unified Chroma Studio desk).
    DeskProfile,
    /// Reserved: code that talks to hardware. Refused until sandboxed execution exists.
    DeviceDriver,
    /// Reserved: bridges to other software. Refused until sandboxed execution exists.
    Integration,
}

impl ContentKind {
    /// Kinds that would run code. Not loadable in API version 1.
    pub fn executes_code(self) -> bool {
        matches!(self, Self::DeviceDriver | Self::Integration)
    }
}

/// Capabilities an extension may request. Declarative kinds need none; listed for the future
/// sandbox so users can review them before installing.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum Permission {
    /// HID access to the devices listed in `devices` only.
    HidDevices,
    /// Screen sampling (ambient algorithms).
    ScreenCapture,
    /// Audio loopback levels (audio-reactive effects).
    AudioCapture,
    /// Network access to the listed hosts only.
    Network,
    /// When keys are pressed (timing and position on the board, never which key or what text).
    KeyPresses,
}

impl Permission {
    pub fn label(self) -> &'static str {
        match self {
            Permission::HidDevices => "device access",
            Permission::ScreenCapture => "screen colours",
            Permission::AudioCapture => "audio level",
            Permission::Network => "network",
            Permission::KeyPresses => "key press timing",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct DeviceMatch {
    /// USB vendor id, e.g. "1532".
    pub vid: String,
    /// USB product id, e.g. "008f".
    pub pid: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub name: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Author {
    pub name: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub url: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Content {
    pub kind: ContentKind,
    /// Path inside the extension folder.
    pub path: String,
}

/// `extension.json`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Manifest {
    /// Extension API version the manifest is written for.
    pub api_version: u32,
    /// Reverse-domain style id, e.g. `io.github.someone.naga-trinity-layout`.
    pub id: String,
    pub name: String,
    pub version: String,
    pub author: Author,
    pub description: String,
    /// SPDX expression, e.g. `MIT` or `Apache-2.0`.
    pub license: String,
    /// Minimum Peripheral Studio version (semver).
    pub min_app_version: String,
    /// `windows`, `linux`; empty = all.
    #[serde(default)]
    pub platforms: Vec<String>,
    #[serde(default)]
    pub devices: Vec<DeviceMatch>,
    #[serde(default)]
    pub permissions: Vec<Permission>,
    /// Other extensions by id → semver requirement.
    #[serde(default)]
    pub dependencies: std::collections::BTreeMap<String, String>,
    pub contents: Vec<Content>,
    /// Where updates are announced: a GitHub repository `owner/name`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub repository: Option<String>,
    /// Search words (at most 10).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub tags: Vec<String>,
    /// Preview images inside the package (PNG, JPEG or WebP).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub previews: Vec<String>,
    /// What changed in this version.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub changelog: Option<String>,
    /// Known problems users should read before installing.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub known_issues: Vec<String>,
    /// How it was tested (devices, physical or simulated). Shown on the package page.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub testing: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Invalid(pub Vec<String>);

impl std::fmt::Display for Invalid {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{}", self.0.join("; "))
    }
}

fn hex4(s: &str) -> bool {
    s.len() == 4 && s.chars().all(|c| c.is_ascii_hexdigit())
}

/// Reverse-domain package id: lowercase letters, digits and '-', at least three parts.
pub fn valid_id(id: &str) -> bool {
    id.len() <= 100 && id.split('.').count() >= 3 && id.split('.').all(|p| !p.is_empty() && p.chars().all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '-'))
}

pub(crate) fn safe_relative(p: &str) -> bool {
    let path = Path::new(p);
    !p.is_empty() && !path.is_absolute() && !p.contains('\\') && path.components().all(|c| matches!(c, std::path::Component::Normal(_)))
}

impl Manifest {
    pub fn parse(json: &str) -> Result<Self, Invalid> {
        serde_json::from_str(json).map_err(|e| Invalid(vec![format!("not a valid manifest: {e}")]))
    }

    /// Checks the manifest against this build. Nothing is loaded unless this passes.
    pub fn validate(&self, app_version: &str, platform: &str) -> Result<(), Invalid> {
        let mut e = Vec::new();
        if self.api_version != API_VERSION {
            e.push(format!("written for extension API {}, this Peripheral Studio supports API {API_VERSION}", self.api_version));
        }
        if !valid_id(&self.id) {
            e.push(format!("id {:?} must be reverse-domain style (lowercase letters, digits, '-', at least three parts)", self.id));
        }
        if self.name.trim().is_empty() || self.name.len() > 80 {
            e.push("name must be 1 to 80 characters".into());
        }
        if Version::parse(&self.version).is_err() {
            e.push(format!("version {:?} is not semantic versioning", self.version));
        }
        match Version::parse(&self.min_app_version) {
            Err(_) => e.push(format!("minAppVersion {:?} is not semantic versioning", self.min_app_version)),
            Ok(min) => {
                if Version::parse(app_version).is_ok_and(|v| v < min) {
                    e.push(format!("needs Peripheral Studio {min} or newer"));
                }
            }
        }
        if self.license.trim().is_empty() {
            e.push("license (an SPDX expression) is required".into());
        }
        if !self.platforms.is_empty() && !self.platforms.iter().any(|p| p == platform) {
            e.push(format!("not made for {platform}"));
        }
        for d in &self.devices {
            if !hex4(&d.vid) || !hex4(&d.pid) {
                e.push(format!("device {}:{} must use four hex digits each", d.vid, d.pid));
            }
        }
        if self.contents.is_empty() {
            e.push("contents is empty".into());
        }
        for c in &self.contents {
            if c.kind.executes_code() {
                e.push(format!("{:?} content runs code, which extension API {API_VERSION} does not allow", c.kind));
            }
            if !safe_relative(&c.path) {
                e.push(format!("content path {:?} must stay inside the extension folder", c.path));
            }
        }
        if self.permissions.contains(&Permission::HidDevices) && self.devices.is_empty() {
            e.push("hid-devices permission requires a devices list".into());
        }
        if self.tags.len() > 10 || self.tags.iter().any(|t| t.is_empty() || t.len() > 24) {
            e.push("tags: at most 10, each 1 to 24 characters".into());
        }
        for p in &self.previews {
            let img = [".png", ".jpg", ".jpeg", ".webp"].iter().any(|x| p.to_ascii_lowercase().ends_with(x));
            if !safe_relative(p) || !img {
                e.push(format!("preview {p:?} must be a PNG, JPEG or WebP inside the package"));
            }
        }
        if self.description.trim().is_empty() || self.description.len() > 500 {
            e.push("description must be 1 to 500 characters".into());
        }
        if self.dependencies.contains_key(&self.id) {
            e.push("a package cannot depend on itself".into());
        }
        for (dep, req) in &self.dependencies {
            if VersionReq::parse(req).is_err() {
                e.push(format!("dependency {dep} has an invalid version requirement {req:?}"));
            }
        }
        if e.is_empty() { Ok(()) } else { Err(Invalid(e)) }
    }

    /// Whether this extension declares support for a connected device.
    pub fn matches_device(&self, vid: u16, pid: u16) -> bool {
        self.devices.iter().any(|d| u16::from_str_radix(&d.vid, 16) == Ok(vid) && u16::from_str_radix(&d.pid, 16) == Ok(pid))
    }

    pub fn kinds(&self) -> BTreeSet<ContentKind> {
        self.contents.iter().map(|c| c.kind).collect()
    }
}

// ---- registry ---------------------------------------------------------------------------------

/// One release of an extension in the registry index.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct RegistryEntry {
    pub manifest: Manifest,
    /// HTTPS download of the packaged extension (a GitHub release asset).
    pub download: String,
    /// SHA-256 (hex) of the downloaded archive.
    pub sha256: String,
}

/// `index.json` of a community registry repository (served from GitHub, no backend).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct RegistryIndex {
    pub registry_version: u32,
    pub extensions: Vec<RegistryEntry>,
}

impl RegistryIndex {
    /// Entries compatible with this build and platform that support the device, newest first.
    pub fn for_device(&self, vid: u16, pid: u16, app_version: &str, platform: &str) -> Vec<&RegistryEntry> {
        let mut v: Vec<&RegistryEntry> = self
            .extensions
            .iter()
            .filter(|e| e.manifest.matches_device(vid, pid) && e.manifest.validate(app_version, platform).is_ok() && e.download.starts_with("https://"))
            .collect();
        v.sort_by(|a, b| Version::parse(&b.manifest.version).ok().cmp(&Version::parse(&a.manifest.version).ok()));
        v
    }
}

/// Verifies a downloaded archive against the registry's checksum.
pub fn verify_sha256(bytes: &[u8], expected_hex: &str) -> bool {
    let got = Sha256::digest(bytes);
    let hex: String = got.iter().map(|b| format!("{b:02x}")).collect();
    hex.eq_ignore_ascii_case(expected_hex.trim())
}

// ---- local store ------------------------------------------------------------------------------

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Installed {
    pub manifest: Manifest,
    pub dir: PathBuf,
    /// Why it is not active, if it is not.
    pub problem: Option<String>,
}

/// Lists `<root>/<id>/<version>/extension.json`, validating each; nothing is executed.
pub fn installed(root: &Path, app_version: &str, platform: &str) -> Vec<Installed> {
    let mut out = Vec::new();
    let Ok(ids) = std::fs::read_dir(root) else { return out };
    for id in ids.flatten().filter(|e| e.path().is_dir()) {
        let Ok(vers) = std::fs::read_dir(id.path()) else { continue };
        for ver in vers.flatten().filter(|e| e.path().is_dir()) {
            let dir = ver.path();
            let Ok(text) = std::fs::read_to_string(dir.join(MANIFEST_FILE)) else { continue };
            match Manifest::parse(&text) {
                Ok(m) => {
                    let mut problem = m.validate(app_version, platform).err().map(|e| e.to_string());
                    if problem.is_none() && (m.id != id.file_name().to_string_lossy() || m.version != ver.file_name().to_string_lossy()) {
                        problem = Some("folder name does not match the manifest's id and version".into());
                    }
                    if problem.is_none() {
                        if let Some(c) = m.contents.iter().find(|c| !dir.join(&c.path).is_file()) {
                            problem = Some(format!("missing content file {}", c.path));
                        }
                    }
                    out.push(Installed { manifest: m, dir, problem });
                }
                Err(e) => out.push(Installed {
                    manifest: Manifest { api_version: 0, id: id.file_name().to_string_lossy().into(), name: String::new(), version: ver.file_name().to_string_lossy().into(), author: Author { name: String::new(), url: None }, description: String::new(), license: String::new(), min_app_version: "0.0.0".into(), platforms: vec![], devices: vec![], permissions: vec![], dependencies: Default::default(), contents: vec![], repository: None, tags: vec![], previews: vec![], changelog: None, known_issues: vec![], testing: None },
                    dir,
                    problem: Some(e.to_string()),
                }),
            }
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    const EXAMPLE: &str = include_str!("../../../docs/extensions/example/extension.json");

    #[test]
    fn the_documented_example_is_valid() {
        let m = Manifest::parse(EXAMPLE).unwrap();
        m.validate("0.1.0", "windows").unwrap();
        m.validate("0.1.0", "linux").unwrap();
        assert!(m.matches_device(0x1532, 0x008F));
        assert!(!m.matches_device(0x1532, 0x0001));
    }

    #[test]
    fn code_paths_versions_and_ids_are_checked() {
        let mut m = Manifest::parse(EXAMPLE).unwrap();
        m.contents.push(Content { kind: ContentKind::DeviceDriver, path: "driver.wasm".into() });
        m.contents.push(Content { kind: ContentKind::Preset, path: "../../settings.json".into() });
        m.min_app_version = "9.0.0".into();
        m.id = "Bad Id".into();
        m.api_version = 2;
        let e = m.validate("0.1.0", "windows").unwrap_err().0.join("\n");
        for want in ["runs code", "inside the extension folder", "needs Peripheral Studio 9.0.0", "reverse-domain", "API 2"] {
            assert!(e.contains(want), "missing {want:?} in {e}");
        }
    }

    #[test]
    fn registry_matches_devices_newest_first_and_skips_incompatible() {
        let m = Manifest::parse(EXAMPLE).unwrap();
        let mut newer = m.clone();
        newer.version = "1.1.0".into();
        let mut future = m.clone();
        future.version = "2.0.0".into();
        future.min_app_version = "5.0.0".into();
        let entry = |m: Manifest| RegistryEntry { manifest: m, download: "https://github.com/x/y/releases/download/v1/x.zip".into(), sha256: "00".into() };
        let idx = RegistryIndex { registry_version: 1, extensions: vec![entry(m), entry(newer), entry(future)] };
        let found: Vec<_> = idx.for_device(0x1532, 0x008F, "0.1.0", "windows").iter().map(|e| e.manifest.version.clone()).collect();
        assert_eq!(found, ["1.1.0", "1.0.0"]);
        assert!(idx.for_device(0x258A, 0x010C, "0.1.0", "windows").is_empty());
    }

    #[test]
    fn integrity_is_sha256() {
        assert!(verify_sha256(b"abc", "BA7816BF8F01CFEA414140DE5DAE2223B00361A396177A9CB410FF61F20015AD"));
        assert!(!verify_sha256(b"abd", "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad"));
    }

    #[test]
    fn the_store_lists_and_checks_installed_extensions() {
        let root = std::env::temp_dir().join(format!("ps-ext-{}", std::process::id()));
        let m = Manifest::parse(EXAMPLE).unwrap();
        let dir = root.join(&m.id).join(&m.version);
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::write(dir.join(MANIFEST_FILE), EXAMPLE).unwrap();
        let list = installed(&root, "0.1.0", "windows");
        assert_eq!(list.len(), 1);
        assert!(list[0].problem.as_deref().unwrap().contains("missing content"));
        for c in &m.contents {
            let p = dir.join(&c.path);
            std::fs::create_dir_all(p.parent().unwrap()).unwrap();
            std::fs::write(p, "{}").unwrap();
        }
        assert_eq!(installed(&root, "0.1.0", "windows")[0].problem, None);
        let _ = std::fs::remove_dir_all(&root);
    }
}
