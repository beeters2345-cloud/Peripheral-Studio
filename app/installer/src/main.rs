//! Peripheral Studio Setup (`PeripheralStudio-Setup.exe`): the Windows installer, built with the
//! same interface as the app. It installs, updates, repairs, changes or removes Peripheral Studio
//! and reports every step as it really happens. Copied into the installation as `uninstall.exe`,
//! it is also the uninstaller, and it is the package the app's automatic updater runs.
//!
//! Linux (`PeripheralStudio.deb`) and macOS (`PeripheralStudio.dmg`) use their system's own
//! installation instead.

#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

#[cfg(windows)]
mod app;
#[cfg(windows)]
mod plan;
#[cfg(windows)]
mod report;
#[cfg(windows)]
mod sys;
#[cfg(windows)]
mod win;

#[cfg(windows)]
fn main() {
    app::main();
}

#[cfg(not(windows))]
fn main() {
    eprintln!("Peripheral Studio Setup is the Windows installer. On Linux install PeripheralStudio.deb; on macOS open PeripheralStudio.dmg.");
    std::process::exit(1);
}
