//! Peripheral Studio desktop shell.
//!
//! Runs device discovery on a background thread and pushes the device list to the UI
//! (`devices` event, `list_devices` command), and hosts the lighting service (previews, live
//! output, saves, profiles). Closing the window hides it to the tray so lighting keeps running;
//! Quit is in the tray menu and restores the keyboard's own effect if live output was on.

#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod keyinput;
mod lighting;

use std::path::PathBuf;
use std::sync::{Arc, Mutex};
use std::time::Duration;

use aula_f75::lighting::HardwareLighting;
use lighting::{Lighting, Settings, Source};
use ps_core::DeviceInfo;
use ps_profiles::LightingProfile;
use tauri::menu::{Menu, MenuItem};
use tauri::tray::{MouseButton, MouseButtonState, TrayIconBuilder, TrayIconEvent};
use tauri::{AppHandle, Emitter, Manager, RunEvent, State, WindowEvent};

#[derive(Default)]
struct Devices(Arc<Mutex<Vec<DeviceInfo>>>);

type Svc<'a> = State<'a, Arc<Lighting>>;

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

/// Runs blocking device work off the UI thread.
async fn blocking<T: Send + 'static>(f: impl FnOnce() -> Result<T, String> + Send + 'static) -> Result<T, String> {
    tauri::async_runtime::spawn_blocking(f).await.map_err(|e| e.to_string())?
}

// ---- lighting --------------------------------------------------------------------------------

#[tauri::command]
fn f75_effects() -> &'static [aula_f75::protocol::EffectInfo] {
    aula_f75::protocol::EFFECTS
}

#[tauri::command]
async fn lighting_read(svc: Svc<'_>, device: String) -> Result<HardwareLighting, String> {
    let svc = svc.inner().clone();
    blocking(move || svc.read(&device)).await
}

#[tauri::command]
async fn lighting_apply(svc: Svc<'_>, device: String, lighting: HardwareLighting) -> Result<String, String> {
    let svc = svc.inner().clone();
    blocking(move || svc.apply(&device, lighting)).await
}

#[tauri::command]
fn preview_set(svc: Svc<'_>, device: String, source: Source) -> Result<(), String> {
    svc.preview(&device, source)
}

#[tauri::command]
fn live_scene(svc: Svc<'_>, device: String, scene: ps_rgb::Scene) -> Result<(), String> {
    svc.live_scene(&device, scene)
}

#[tauri::command]
fn preview_stop(svc: Svc<'_>, device: String) {
    svc.preview_stop(&device);
}

#[tauri::command]
fn preview_key(svc: Svc<'_>, device: String, slot: u16) {
    svc.key(&device, slot);
}

#[tauri::command]
async fn live_set(svc: Svc<'_>, device: String, on: bool) -> Result<(), String> {
    let svc = svc.inner().clone();
    blocking(move || svc.set_live(&device, on)).await
}

#[tauri::command]
fn settings_get(svc: Svc<'_>) -> Settings {
    svc.settings()
}

#[tauri::command]
fn hardware_output_set(svc: Svc<'_>, adapter: String, on: bool) -> Result<Settings, String> {
    svc.set_hardware_output(&adapter, on)
}

// ---- profiles --------------------------------------------------------------------------------

#[derive(serde::Serialize)]
struct ProfileList {
    profiles: Vec<LightingProfile>,
    active: Option<String>,
}

#[tauri::command]
fn profiles_list(svc: Svc<'_>, adapter: String) -> Result<ProfileList, String> {
    let (profiles, active) = svc.profiles(&adapter)?;
    Ok(ProfileList { profiles, active })
}

#[tauri::command]
fn profile_save(svc: Svc<'_>, profile: LightingProfile) -> Result<LightingProfile, String> {
    svc.store().save(profile).map_err(|e| e.to_string())
}

#[tauri::command]
fn profile_delete(svc: Svc<'_>, adapter: String, id: String) -> Result<(), String> {
    svc.store().delete(&adapter, &id).map_err(|e| e.to_string())
}

#[tauri::command]
fn profile_duplicate(svc: Svc<'_>, adapter: String, id: String) -> Result<LightingProfile, String> {
    svc.store().duplicate(&adapter, &id).map_err(|e| e.to_string())
}

#[tauri::command]
fn profile_rename(svc: Svc<'_>, adapter: String, id: String, name: String) -> Result<LightingProfile, String> {
    svc.store().rename(&adapter, &id, &name).map_err(|e| e.to_string())
}

#[tauri::command]
fn profile_activate(svc: Svc<'_>, adapter: String, id: Option<String>) -> Result<(), String> {
    svc.store().set_active(&adapter, id.as_deref()).map_err(|e| e.to_string())
}

#[tauri::command]
fn profile_export(svc: Svc<'_>, adapter: String, id: String, path: PathBuf) -> Result<(), String> {
    svc.store().export(&adapter, &id, &path).map_err(|e| e.to_string())
}

#[tauri::command]
fn profile_import(svc: Svc<'_>, adapter: String, path: PathBuf) -> Result<LightingProfile, String> {
    svc.store().import(&adapter, &path).map_err(|e| e.to_string())
}

// ---- shell -----------------------------------------------------------------------------------

fn show_main(app: &AppHandle) {
    if let Some(w) = app.get_webview_window("main") {
        let _ = w.show();
        let _ = w.unminimize();
        let _ = w.set_focus();
    }
}

fn main() {
    env_logger::Builder::from_env(env_logger::Env::default().default_filter_or("info")).init();

    let app = tauri::Builder::default()
        .plugin(tauri_plugin_single_instance::init(|app, _args, _cwd| show_main(app)))
        .plugin(tauri_plugin_dialog::init())
        .manage(Devices::default())
        .invoke_handler(tauri::generate_handler![
            list_devices,
            app_info,
            f75_effects,
            lighting_read,
            lighting_apply,
            preview_set,
            preview_stop,
            live_scene,
            preview_key,
            live_set,
            settings_get,
            hardware_output_set,
            profiles_list,
            profile_save,
            profile_delete,
            profile_duplicate,
            profile_rename,
            profile_activate,
            profile_export,
            profile_import,
        ])
        .setup(|app| {
            let handle = app.handle().clone();
            let store = app.state::<Devices>().0.clone();
            let svc = Lighting::new(handle.clone(), store.clone());
            app.manage(svc.clone());
            {
                let svc = svc.clone();
                keyinput::start(move |slot| svc.key_from_hardware(slot));
            }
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
        .build(tauri::generate_context!())
        .expect("error while building Peripheral Studio");

    app.run(|app, event| {
        if let RunEvent::Exit = event {
            // Stop live output so the keyboard returns to its own stored effect.
            if let Some(svc) = app.try_state::<Arc<Lighting>>() {
                svc.stop_all();
            }
        }
    });
}
