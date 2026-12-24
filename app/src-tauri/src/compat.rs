//! "Test this device": turns the owner's answers into a compatibility report file. Nothing is
//! uploaded; the report is shown first and written only where the owner chooses.

use std::path::PathBuf;

use ps_core::DeviceInfo;
use ps_extensions::compat::{Answer, Device, Report};
use tauri::State;

fn device(d: &DeviceInfo, interfaces: Vec<String>) -> Device {
    let lights = d.layout.as_ref().map(|l| l.leds().map(|(_, s)| s).collect::<std::collections::BTreeSet<_>>().len()).unwrap_or(0);
    Device {
        name: d.name.clone(),
        definition: d.definition.clone(),
        driver: d.adapter.clone().unwrap_or_default(),
        usb: format!("{:04X}:{:04X}", d.vid, d.pid),
        connection: format!("{:?}", d.connection).to_lowercase(),
        firmware: d.firmware.clone(),
        interfaces,
        arrangement: d.layout.as_ref().map(|l| l.variant.clone()).filter(|v| !v.is_empty()),
        lights: lights as u16,
    }
}

fn build(d: &DeviceInfo, interfaces: Vec<String>, answers: Vec<Answer>, notes: String, date: String) -> Result<String, String> {
    let r = Report::new(env!("CARGO_PKG_VERSION"), std::env::consts::OS, date, device(d, interfaces), answers, notes).map_err(|p| p.join(" "))?;
    serde_json::to_string_pretty(&r).map_err(|e| e.to_string())
}

/// The report as text, for the owner to read.
#[tauri::command]
pub fn compat_report(devices: State<'_, crate::Devices>, device: String, answers: Vec<Answer>, notes: String, date: String) -> Result<String, String> {
    let list = devices.0.lock().map_err(|_| "device list")?;
    let d = list.iter().find(|d| d.id == device).ok_or("This device is not connected.")?;
    let interfaces = ps_discovery::report().into_iter().find(|r| r.id == device).map(|r| r.collections).unwrap_or_default();
    build(d, interfaces, answers, notes, date)
}

/// Saves a report the owner has read. Only a valid report is written.
#[tauri::command]
pub fn compat_save(path: PathBuf, text: String) -> Result<(), String> {
    Report::parse(&text).map_err(|p| p.join(" "))?;
    std::fs::write(&path, text).map_err(|e| e.to_string())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_report_never_contains_the_device_instance() {
        let def = ps_devices::get("logitech-g815-rgb-mechanical-gaming-keyboard").unwrap();
        let c = ps_core::Collection { vid: 0x046D, pid: 0xC33F, serial: "SECRET1".into(), ..Default::default() };
        let mut d = ps_devices::detection_info(def, "USB\\VID_046D&PID_C33F\\SECRET1", &c, 1, ps_core::Connection::Wired, Vec::new());
        d.layout = ps_devices::layout(def);
        let t = build(&d, vec!["if1 FF43:0602".into()], vec![Answer::Dark { ok: true }], String::new(), "2026-12-22".into()).unwrap();
        assert!(!t.contains("SECRET1"), "{t}");
        assert!(Report::parse(&t).unwrap().device.lights > 100);
    }
}
