//! Measurement builds only (`--features simulation`): the whole app with pretend devices.
//!
//! * `ps-hid` is built so that it lists no device and refuses to open one, so nothing here can
//!   reach hardware. There is no tray icon, no visible window, no update check, no keyboard hook
//!   and no screen capture; data goes to `PERIPHERAL_STUDIO_DATA`, which must be set.
//! * `PS_SIM=listed` shows five recognised devices with lighting off. `PS_SIM=lit` drives five
//!   devices with moving effects, `PS_SIM=ambient` with ambient lighting from pretend frames.
//! * `PS_SIM_SECONDS` ends the app cleanly. `PS_SIM_WINDOW=0` leaves the interface out.
use std::sync::Arc;
use std::time::{Duration, Instant};

use ps_core::{Collection, DeviceInfo, ProbeContext};
use tauri::{AppHandle, Emitter, Manager};

use crate::{Devices, lighting::Lighting, shell};

pub fn workload() -> String {
    std::env::var("PS_SIM").unwrap_or_else(|_| "listed".into())
}

/// Stops the build from ever touching the owner's settings.
pub fn guard() {
    assert!(std::env::var_os(ps_profiles::paths::DATA_ENV).is_some(), "a simulation needs its own data folder");
}

fn listed() -> Vec<DeviceInfo> {
    let ids = [(0x1532, 0x025A, "Razer BlackWidow V3 Pro"), (0x1532, 0x0099, "Razer Basilisk V3"), (0x046D, 0xC33F, "G815"), (0x1B1C, 0x1B49, "K70 RGB MK.2"), (0x1234, 0x5678, "USB Keyboard")];
    let cols: Vec<Collection> = ids
        .iter()
        .flat_map(|(v, p, n)| {
            [(0, 1u16, 6u16), (1, 1, 2), (1, 0xFF00, 1)].map(|(i, pg, u)| Collection {
                path: format!("sim{v:04X}{p:04X}{i}{pg}"),
                vid: *v,
                pid: *p,
                interface: i,
                usage_page: pg,
                usage: u,
                product: (*n).into(),
                physical_id: format!("USB\\VID_{v:04X}&PID_{p:04X}\\1"),
                ..Default::default()
            })
        })
        .collect();
    let t = Instant::now();
    let l = ps_discovery::Discovery::for_tests().scan_collections(cols, &ProbeContext::default());
    log::info!("simulation: {} devices recognised in {:?}", l.len(), t.elapsed());
    l
}

pub fn start(app: AppHandle, svc: Arc<Lighting>) {
    std::thread::spawn(move || {
        let list = if workload() == "listed" { listed() } else { crate::simulation_lit::devices() };
        if let Ok(mut d) = app.state::<Devices>().0.lock() {
            *d = list.clone();
        }
        let _ = app.emit("devices", list);
        svc.devices_changed();
        shell::mark("first device scan");
        if std::env::var("PS_SIM_WINDOW").as_deref() != Ok("0") {
            let a = app.clone();
            let _ = app.run_on_main_thread(move || shell::show_main(&a));
        }
        if workload() != "listed" {
            crate::simulation_lit::run(&svc);
        }
        let s = std::env::var("PS_SIM_SECONDS").ok().and_then(|s| s.parse().ok()).unwrap_or(60);
        std::thread::sleep(Duration::from_secs(s));
        crate::simulation_lit::report(&svc);
        shell::mark("asked to exit");
        app.exit(0);
    });
}
