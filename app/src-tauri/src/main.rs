//! Peripheral Studio desktop shell.
//!
//! Runs device discovery on a background thread and pushes the device list to the UI
//! (`devices` event, `list_devices` command). Closing the window hides it to the tray so
//! lighting can keep running; Quit is in the tray menu.

#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

use std::sync::{Arc, Mutex};
use std::time::Duration;

use ps_core::DeviceInfo;
use tauri::menu::{Menu, MenuItem};
use tauri::tray::{MouseButton, MouseButtonState, TrayIconBuilder, TrayIconEvent};
use tauri::{AppHandle, Emitter, Manager, State, WindowEvent};

#[derive(Default)]
struct Devices(Arc<Mutex<Vec<DeviceInfo>>>);

#[tauri::command]
fn list_devices(state: State<'_, Devices>) -> Vec<DeviceInfo> {
    state.0.lock().map(|d| d.clone()).unwrap_or_default()
}

#[tauri::command]
fn app_info() -> serde_json::Value {
    serde_json::json!({
        "version": env!("CARGO_PKG_VERSION"),
        "license": env!("CARGO_PKG_LICENSE"),
    })
}

fn show_main(app: &AppHandle) {
    if let Some(w) = app.get_webview_window("main") {
        let _ = w.show();
        let _ = w.unminimize();
        let _ = w.set_focus();
    }
}

fn main() {
    env_logger::Builder::from_env(env_logger::Env::default().default_filter_or("info")).init();

    tauri::Builder::default()
        .plugin(tauri_plugin_single_instance::init(|app, _args, _cwd| show_main(app)))
        .manage(Devices::default())
        .invoke_handler(tauri::generate_handler![list_devices, app_info])
        .setup(|app| {
            let handle = app.handle().clone();
            let store = app.state::<Devices>().0.clone();
            ps_discovery::watch(Duration::from_secs(2), Duration::from_secs(30), move |list| {
                if let Ok(mut d) = store.lock() {
                    *d = list.clone();
                }
                let _ = handle.emit("devices", list);
            });

            let show = MenuItem::with_id(app, "show", "Open Peripheral Studio", true, None::<&str>)?;
            let quit = MenuItem::with_id(app, "quit", "Quit", true, None::<&str>)?;
            let menu = Menu::with_items(app, &[&show, &quit])?;
            TrayIconBuilder::with_id("main")
                .icon(app.default_window_icon().cloned().expect("window icon"))
                .tooltip("Peripheral Studio")
                .menu(&menu)
                .show_menu_on_left_click(false)
                .on_menu_event(|app, e| match e.id.as_ref() {
                    "show" => show_main(app),
                    "quit" => app.exit(0),
                    _ => {}
                })
                .on_tray_icon_event(|tray, e| {
                    if let TrayIconEvent::Click { button: MouseButton::Left, button_state: MouseButtonState::Up, .. } = e {
                        show_main(tray.app_handle());
                    }
                })
                .build(app)?;
            Ok(())
        })
        .on_window_event(|window, event| {
            if let WindowEvent::CloseRequested { api, .. } = event {
                api.prevent_close();
                let _ = window.hide();
            }
        })
        .run(tauri::generate_context!())
        .expect("error while running Peripheral Studio");
}
