//! What the installer offers and decides, without touching the system (unit-tested).

use serde::{Deserialize, Serialize};

/// How Peripheral Studio is installed. Windows has one way: per user, with shortcuts and
/// automatic updates (kept as an enum so the page and the requests stay explicit).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Hash)]
#[serde(rename_all = "lowercase")]
pub enum MethodId {
    Standard,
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
    /// Which option groups apply: "shortcuts", "startup".
    pub groups: Vec<&'static str>,
}

/// Everything the installer asks, plus the app preferences it hands over (defaults are the
/// recommended installation; only the shortcut and start-up choices are shown).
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
        }
    }
}

impl Prefs {
    /// The `install-prefs.json` the app applies once (`--apply-install-settings`).
    pub fn to_app_json(&self, _method: MethodId) -> serde_json::Value {
        serde_json::json!({
            "close_to_tray": self.close_to_tray,
            "restore_lighting": self.restore_lighting,
            "auto_check": self.auto_check,
            "notify_ready": self.notify_ready,
            "show_notes": self.show_notes,
            "prereleases": self.prereleases,
            "launch_at_login": self.launch_at_login,
            "start_silently": self.start_silently,
            "auto_download": self.auto_download,
        })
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
    /// Whether a desktop / Start menu shortcut exists now (kept as they are by an update).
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

/// The maintenance actions offered for an existing installation. Never a downgrade: when a
/// newer version is installed, or this is the uninstaller (no files inside), only changing the
/// options and uninstalling remain.
pub fn actions(existing: &Existing, payload_version: Option<&str>) -> Vec<Action> {
    let mut v = Vec::new();
    if let Some(pv) = payload_version {
        if newer(pv, &existing.version) {
            v.push(Action::Update);
        } else if !newer(&existing.version, pv) {
            v.push(Action::Repair);
        }
    }
    v.push(Action::Modify);
    v.push(Action::Uninstall);
    v
}

/// Space needed on the target drive: the files plus room for staging them, and for the old
/// files kept until the new ones are in place (all removed afterwards).
pub fn space_needed(installed: u64, replacing: bool) -> u64 {
    installed + installed / 2 + if replacing { installed } else { 0 }
}

/// Arguments the automatic updater passes to the package it downloaded
/// (`tauri-plugin-updater`: `[/P | /S] /UPDATE [/R /ARGS <the app's own arguments>]`).
#[derive(Debug, Clone, Default, PartialEq)]
pub struct UpdateArgs {
    /// No window at all (`/S`); otherwise a small progress window that closes itself (`/P`).
    pub quiet: bool,
    /// Start Peripheral Studio again afterwards (Restart now), with `relaunch_args`.
    pub relaunch: bool,
    pub relaunch_args: Vec<String>,
}

pub fn update_args(args: &[String]) -> Option<UpdateArgs> {
    let flag = |f: &str| args.iter().take_while(|a| !a.eq_ignore_ascii_case("/ARGS")).any(|a| a.eq_ignore_ascii_case(f));
    if !flag("/UPDATE") {
        return None;
    }
    let relaunch_args = args.iter().skip_while(|a| !a.eq_ignore_ascii_case("/ARGS")).skip(1).map(|a| a.trim_matches('"').to_string()).filter(|a| !a.is_empty()).collect();
    Some(UpdateArgs { quiet: flag("/S"), relaunch: flag("/R"), relaunch_args })
}

/// No window: `--silent`, or `/S` as Windows tools (and NSIS habits) pass it.
pub fn silent(args: &[String]) -> bool {
    args.iter().take_while(|a| !a.eq_ignore_ascii_case("/ARGS")).any(|a| a == "--silent" || a.eq_ignore_ascii_case("/S"))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn existing(v: &str) -> Existing {
        Existing { version: v.into(), location: "C:\\x".into(), method: MethodId::Standard, has_settings: true, data_dir: String::new(), desktop_shortcut: true, menu_shortcut: true }
    }

    #[test]
    fn maintenance_never_downgrades() {
        assert_eq!(actions(&existing("0.1.0"), Some("0.2.0")), vec![Action::Update, Action::Modify, Action::Uninstall]);
        assert_eq!(actions(&existing("0.2.0"), Some("0.2.0")), vec![Action::Repair, Action::Modify, Action::Uninstall]);
        // A newer version is installed: this (older) installer only changes options or removes.
        assert_eq!(actions(&existing("0.3.0"), Some("0.2.0")), vec![Action::Modify, Action::Uninstall]);
        // Pre-releases sort below their release.
        assert_eq!(actions(&existing("0.2.0-beta.1"), Some("0.2.0"))[0], Action::Update);
        // The uninstaller in the installation folder has no files to install.
        assert_eq!(actions(&existing("0.2.0"), None), vec![Action::Modify, Action::Uninstall]);
    }

    #[test]
    fn recommended_defaults() {
        let p = Prefs::default();
        assert!(p.desktop_shortcut && p.menu_shortcut);
        assert!(p.launch_at_login && p.start_silently && p.close_to_tray && p.restore_lighting);
        assert!(p.auto_check && p.auto_download && p.notify_ready && p.show_notes);
        assert!(!p.prereleases);
        let j = p.to_app_json(MethodId::Standard);
        assert_eq!(j["launch_at_login"], true);
        assert_eq!(j["prereleases"], false);
    }

    #[test]
    fn space_includes_staging_and_old_files() {
        assert_eq!(space_needed(100, false), 150);
        assert_eq!(space_needed(100, true), 250);
    }

    #[test]
    fn updater_arguments() {
        let a = |s: &[&str]| s.iter().map(|x| x.to_string()).collect::<Vec<_>>();
        assert_eq!(update_args(&a(&["setup.exe"])), None);
        // Restart now: passive window, start again with the app's own arguments.
        let u = update_args(&a(&["setup.exe", "/P", "/UPDATE", "/R", "/ARGS", "--background"])).unwrap();
        assert!(!u.quiet && u.relaunch);
        assert_eq!(u.relaunch_args, vec!["--background"]);
        // Installed on quit after Later: no restart.
        let u = update_args(&a(&["setup.exe", "/P", "/UPDATE"])).unwrap();
        assert!(!u.relaunch && u.relaunch_args.is_empty());
        let u = update_args(&a(&["setup.exe", "/S", "/UPDATE", "/R", "/ARGS"])).unwrap();
        assert!(u.quiet && u.relaunch);
        // A "/S" among the app's own arguments is not this installer's flag.
        let u = update_args(&a(&["setup.exe", "/P", "/UPDATE", "/R", "/ARGS", "/S"])).unwrap();
        assert!(!u.quiet);
        assert!(!silent(&a(&["setup.exe", "/P", "/UPDATE", "/R", "/ARGS", "/S"])));
        assert!(silent(&a(&["uninstall.exe", "/S"])) && silent(&a(&["setup.exe", "--silent"])));
    }
}
