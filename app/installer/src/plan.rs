//! What the installer offers and decides, without touching the system (unit-tested).

use serde::{Deserialize, Serialize};

/// The installation methods. Only the ones valid for this system are shown.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Hash)]
#[serde(rename_all = "lowercase")]
pub enum MethodId {
    /// Windows: per-user installation with shortcuts and updates.
    Standard,
    /// Windows: the same, with every choice shown.
    Custom,
    /// Windows: a folder that keeps its settings beside the program.
    Portable,
    /// Linux.
    Appimage,
    Deb,
    Rpm,
    /// macOS: the app in Applications.
    App,
}

impl MethodId {
    /// The payload's installed-size key for this method.
    pub fn size_key(self) -> &'static str {
        match self {
            Self::Standard | Self::Custom => "standard",
            Self::Portable => "portable",
            Self::Appimage => "appimage",
            Self::Deb => "deb",
            Self::Rpm => "rpm",
            Self::App => "app",
        }
    }
    /// Methods where the installer itself is the updater's package format.
    pub fn self_updating(self) -> bool {
        !matches!(self, Self::Portable)
    }
    pub fn needs_admin(self) -> bool {
        matches!(self, Self::Deb | Self::Rpm)
    }
}

#[derive(Debug, Clone, Serialize)]
pub struct Method {
    pub id: MethodId,
    pub label: &'static str,
    pub description: String,
    pub recommended: bool,
    pub available: bool,
    /// Why it is not available here.
    pub reason: Option<String>,
    pub default_dir: Option<String>,
    /// Whether the folder can be chosen.
    pub choose_dir: bool,
    pub installed_size: u64,
    pub needs_admin: bool,
    /// Which preference groups apply: "shortcuts", "startup", "updates", "udev".
    pub groups: Vec<&'static str>,
}

/// Everything the installer asks (defaults are the recommended installation).
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(default)]
pub struct Prefs {
    pub desktop_shortcut: bool,
    pub menu_shortcut: bool,
    pub launch_at_login: bool,
    pub start_silently: bool,
    pub close_to_tray: bool,
    pub restore_lighting: bool,
    pub auto_check: bool,
    pub auto_download: bool,
    pub notify_ready: bool,
    pub show_notes: bool,
    pub prereleases: bool,
    /// Linux: install the device-access rule (asks for the password once).
    pub udev_rules: bool,
}

impl Default for Prefs {
    fn default() -> Self {
        Self {
            desktop_shortcut: true,
            menu_shortcut: true,
            launch_at_login: true,
            start_silently: true,
            close_to_tray: true,
            restore_lighting: true,
            auto_check: true,
            auto_download: true,
            notify_ready: true,
            show_notes: true,
            prereleases: false,
            udev_rules: true,
        }
    }
}

impl Prefs {
    /// A portable copy never registers itself with the system or updates itself.
    pub fn for_portable(mut self) -> Self {
        self.desktop_shortcut = false;
        self.menu_shortcut = false;
        self.launch_at_login = false;
        self.auto_download = false;
        self
    }

    /// The `install-prefs.json` the app applies at its next start (only what was asked).
    pub fn to_app_json(&self, method: MethodId) -> serde_json::Value {
        let mut v = serde_json::json!({
            "close_to_tray": self.close_to_tray,
            "restore_lighting": self.restore_lighting,
            "auto_check": self.auto_check,
            "notify_ready": self.notify_ready,
            "show_notes": self.show_notes,
            "prereleases": self.prereleases,
        });
        if method != MethodId::Portable {
            v["launch_at_login"] = self.launch_at_login.into();
            v["start_silently"] = self.start_silently.into();
            v["auto_download"] = self.auto_download.into();
        }
        v
    }
}

/// What to do with what is already installed.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Action {
    Install,
    Update,
    Repair,
    Modify,
    Reinstall,
    Uninstall,
}

/// An installation found on this computer.
#[derive(Debug, Clone, Serialize, PartialEq)]
pub struct Existing {
    pub version: String,
    pub location: String,
    pub method: MethodId,
    pub has_settings: bool,
    pub data_dir: String,
    /// Whether a desktop / menu shortcut exists now (kept as they are by an update).
    pub desktop_shortcut: bool,
    pub menu_shortcut: bool,
}

/// `a` newer than `b` (semver; pre-releases below their release; unparsable = not newer).
pub fn newer(a: &str, b: &str) -> bool {
    match (semver::Version::parse(a.trim_start_matches('v')), semver::Version::parse(b.trim_start_matches('v'))) {
        (Ok(a), Ok(b)) => a > b,
        _ => false,
    }
}

/// The maintenance actions offered for an existing installation. Never a silent downgrade:
/// when a newer version is installed, only Modify and Uninstall remain.
pub fn actions(existing: &Existing, payload_version: &str) -> Vec<Action> {
    let mut v = Vec::new();
    if newer(payload_version, &existing.version) {
        v.push(Action::Update);
    } else if !newer(&existing.version, payload_version) {
        v.push(Action::Repair);
    }
    v.push(Action::Modify);
    if !newer(&existing.version, payload_version) {
        v.push(Action::Reinstall);
    }
    v.push(Action::Uninstall);
    v
}

/// Space needed on the target drive: the files plus room for the staging copy and a backup of
/// an existing installation (all removed afterwards).
pub fn space_needed(installed: u64, replacing: bool) -> u64 {
    installed + installed / 2 + if replacing { installed } else { 0 }
}

/// Linux: which package format fits, from /etc/os-release and the tools present.
#[cfg_attr(not(target_os = "linux"), allow(dead_code))]
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize)]
pub struct LinuxSystem {
    pub id: String,
    pub id_like: Vec<String>,
    pub pretty: String,
    pub has_apt: bool,
    pub has_dpkg: bool,
    pub has_dnf: bool,
    pub has_zypper: bool,
    pub has_rpm: bool,
    pub has_pkexec: bool,
    pub desktop: String,
    pub session: String,
}

#[cfg_attr(not(target_os = "linux"), allow(dead_code))]
impl LinuxSystem {
    pub fn parse_os_release(text: &str) -> (String, Vec<String>, String) {
        let mut id = String::new();
        let mut like = Vec::new();
        let mut pretty = String::new();
        for line in text.lines() {
            let Some((k, v)) = line.split_once('=') else { continue };
            let v = v.trim().trim_matches('"').trim_matches('\'').to_string();
            match k.trim() {
                "ID" => id = v.to_lowercase(),
                "ID_LIKE" => like = v.split_whitespace().map(|s| s.to_lowercase()).collect(),
                "PRETTY_NAME" => pretty = v,
                _ => {}
            }
        }
        (id, like, pretty)
    }
    fn is(&self, family: &str) -> bool {
        self.id == family || self.id_like.iter().any(|l| l == family)
    }
    pub fn debian_like(&self) -> bool {
        self.is("debian") || self.is("ubuntu")
    }
    pub fn rpm_like(&self) -> bool {
        self.is("fedora") || self.is("rhel") || self.is("suse") || self.is("opensuse") || self.id.starts_with("opensuse")
    }
    pub fn deb_ok(&self) -> Result<(), String> {
        if !self.has_dpkg || !self.has_apt {
            return Err("Needs APT (Debian, Ubuntu, Linux Mint and their relatives).".into());
        }
        if !self.has_pkexec {
            return Err("Needs pkexec to ask for your password (install policykit-1).".into());
        }
        Ok(())
    }
    pub fn rpm_ok(&self) -> Result<(), String> {
        if !self.has_rpm || !(self.has_dnf || self.has_zypper) {
            return Err("Needs DNF or Zypper (Fedora, openSUSE and their relatives).".into());
        }
        if !self.has_pkexec {
            return Err("Needs pkexec to ask for your password (install polkit).".into());
        }
        Ok(())
    }
    /// The recommended method: the native package where it fits, else the AppImage.
    pub fn recommended(&self) -> MethodId {
        if self.debian_like() && self.deb_ok().is_ok() {
            MethodId::Deb
        } else if self.rpm_like() && self.rpm_ok().is_ok() {
            MethodId::Rpm
        } else {
            MethodId::Appimage
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn existing(v: &str) -> Existing {
        Existing { version: v.into(), location: "C:\\x".into(), method: MethodId::Standard, has_settings: true, data_dir: String::new(), desktop_shortcut: true, menu_shortcut: true }
    }

    #[test]
    fn maintenance_never_downgrades() {
        assert_eq!(actions(&existing("0.1.0"), "0.2.0"), vec![Action::Update, Action::Modify, Action::Reinstall, Action::Uninstall]);
        assert_eq!(actions(&existing("0.2.0"), "0.2.0"), vec![Action::Repair, Action::Modify, Action::Reinstall, Action::Uninstall]);
        // A newer version is installed: this (older) installer only modifies or removes.
        assert_eq!(actions(&existing("0.3.0"), "0.2.0"), vec![Action::Modify, Action::Uninstall]);
        // Pre-releases sort below their release.
        assert_eq!(actions(&existing("0.2.0-beta.1"), "0.2.0")[0], Action::Update);
    }

    #[test]
    fn portable_preferences_stay_out_of_the_system() {
        let p = Prefs::default().for_portable();
        assert!(!p.launch_at_login && !p.desktop_shortcut && !p.menu_shortcut && !p.auto_download);
        let j = p.to_app_json(MethodId::Portable);
        assert!(j.get("launch_at_login").is_none(), "a portable copy never registers a login entry");
        assert!(j.get("auto_download").is_none());
        assert_eq!(j["auto_check"], true, "it can still tell the owner about new versions");
    }

    #[test]
    fn recommended_defaults() {
        let p = Prefs::default();
        assert!(p.launch_at_login && p.start_silently && p.close_to_tray && p.restore_lighting);
        assert!(p.auto_check && p.auto_download && p.notify_ready && p.show_notes);
        assert!(!p.prereleases);
        let j = p.to_app_json(MethodId::Standard);
        assert_eq!(j["launch_at_login"], true);
        assert_eq!(j["prereleases"], false);
    }

    #[test]
    fn linux_method_detection() {
        let (id, like, pretty) = LinuxSystem::parse_os_release("NAME=\"Linux Mint\"\nID=linuxmint\nID_LIKE=\"ubuntu debian\"\nPRETTY_NAME=\"Linux Mint 22\"\n");
        let mint = LinuxSystem { id, id_like: like, pretty, has_apt: true, has_dpkg: true, has_pkexec: true, ..Default::default() };
        assert!(mint.debian_like());
        assert_eq!(mint.recommended(), MethodId::Deb);
        assert!(mint.rpm_ok().is_err());

        let (id, like, pretty) = LinuxSystem::parse_os_release("ID=fedora\nPRETTY_NAME=\"Fedora Linux 41\"\n");
        let fedora = LinuxSystem { id, id_like: like, pretty, has_rpm: true, has_dnf: true, has_pkexec: true, ..Default::default() };
        assert_eq!(fedora.recommended(), MethodId::Rpm);
        assert!(fedora.deb_ok().is_err());

        // Arch: no native package here, so the AppImage.
        let (id, like, pretty) = LinuxSystem::parse_os_release("ID=arch\n");
        let arch = LinuxSystem { id, id_like: like, pretty, has_pkexec: true, ..Default::default() };
        assert_eq!(arch.recommended(), MethodId::Appimage);

        // Debian without pkexec: the package cannot ask for a password, so the AppImage.
        let deb = LinuxSystem { id: "debian".into(), has_apt: true, has_dpkg: true, ..Default::default() };
        assert_eq!(deb.recommended(), MethodId::Appimage);
    }

    #[test]
    fn space_includes_staging_and_backup() {
        assert_eq!(space_needed(100, false), 150);
        assert_eq!(space_needed(100, true), 250);
    }
}
