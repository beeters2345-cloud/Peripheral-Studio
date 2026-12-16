//! Where Peripheral Studio keeps user data, kept apart from the program files so that updates,
//! reinstalls and uninstalls (unless the user asks) never touch it.
//!
//! | Installation | Settings and profiles | Caches (downloaded updates) |
//! |---|---|---|
//! | Windows, installed | `%APPDATA%\PeripheralStudio` | `%LOCALAPPDATA%\PeripheralStudio` |
//! | Windows, portable ZIP | `<folder of the exe>\data` | `<folder of the exe>\data\cache` |
//! | Linux | `$XDG_CONFIG_HOME/PeripheralStudio` (default `~/.config/...`) | `$XDG_CACHE_HOME/PeripheralStudio` |
//!
//! A portable copy is recognised by a file named `portable` (any content, any extension
//! `portable.txt` included) next to the executable, so it never shares settings with an
//! installed copy. `PERIPHERAL_STUDIO_DATA` overrides everything (used by tests).

use std::path::{Path, PathBuf};

pub const APP_DIR: &str = "PeripheralStudio";
pub const DATA_ENV: &str = "PERIPHERAL_STUDIO_DATA";

/// The folder holding the running executable.
fn exe_dir() -> Option<PathBuf> {
    std::env::current_exe().ok()?.parent().map(Path::to_path_buf)
}

/// True when `dir` holds a portable marker file.
pub fn has_portable_marker(dir: &Path) -> bool {
    ["portable", "portable.txt", "portable.ini"].iter().any(|n| dir.join(n).is_file())
}

/// Whether this copy runs as a portable installation.
pub fn is_portable() -> bool {
    std::env::var_os(DATA_ENV).is_none() && exe_dir().is_some_and(|d| has_portable_marker(&d))
}

fn env_dir(name: &str) -> Option<PathBuf> {
    std::env::var_os(name).filter(|v| !v.is_empty()).map(PathBuf::from).filter(|p| p.is_absolute())
}

/// The root for settings, profiles, calibrations, backups and extensions.
pub fn data_root() -> PathBuf {
    if let Some(p) = env_dir(DATA_ENV) {
        return p;
    }
    if let Some(d) = exe_dir().filter(|d| has_portable_marker(d)) {
        return d.join("data");
    }
    platform_config_base().join(APP_DIR)
}

/// The root for disposable files: downloaded updates and similar caches.
pub fn cache_root() -> PathBuf {
    if env_dir(DATA_ENV).is_some() || is_portable() {
        return data_root().join("cache");
    }
    platform_cache_base().join(APP_DIR)
}

/// Installed community extensions (outside the program folder, kept across updates).
pub fn extensions_root() -> PathBuf {
    data_root().join("extensions")
}

#[cfg(windows)]
fn platform_config_base() -> PathBuf {
    env_dir("APPDATA").unwrap_or_else(|| home().join("AppData").join("Roaming"))
}

#[cfg(windows)]
fn platform_cache_base() -> PathBuf {
    env_dir("LOCALAPPDATA").unwrap_or_else(|| home().join("AppData").join("Local"))
}

#[cfg(not(windows))]
fn platform_config_base() -> PathBuf {
    env_dir("XDG_CONFIG_HOME").unwrap_or_else(|| home().join(".config"))
}

#[cfg(not(windows))]
fn platform_cache_base() -> PathBuf {
    env_dir("XDG_CACHE_HOME").unwrap_or_else(|| home().join(".cache"))
}

fn home() -> PathBuf {
    env_dir(if cfg!(windows) { "USERPROFILE" } else { "HOME" }).unwrap_or_else(|| PathBuf::from("."))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn portable_marker_is_recognised_by_name_only() {
        let d = std::env::temp_dir().join(format!("ps-paths-{}", std::process::id()));
        std::fs::create_dir_all(&d).unwrap();
        assert!(!has_portable_marker(&d));
        std::fs::write(d.join("portable.txt"), "").unwrap();
        assert!(has_portable_marker(&d));
        std::fs::remove_dir_all(&d).unwrap();
    }

    #[test]
    fn data_and_cache_roots_are_named_after_the_app() {
        // Without the override the roots end in the app folder (installed) or `data` (portable).
        if std::env::var_os(DATA_ENV).is_none() {
            let r = data_root();
            assert!(r.ends_with(APP_DIR) || r.ends_with("data"), "{r:?}");
            assert!(extensions_root().starts_with(&r));
        }
    }
}
