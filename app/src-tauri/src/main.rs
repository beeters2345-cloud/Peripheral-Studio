//! Peripheral Studio desktop shell.
//!
//! Runs device discovery on a background thread and pushes the device list to the UI
//! (`devices` event, `list_devices` command), and hosts the lighting service (previews, live
//! output, saves, profiles). Closing the window hides it to the tray so lighting keeps running;
//! Quit is in the tray menu and restores the keyboard's own effect if live output was on.

#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod ambient;
mod keyinput;
mod lighting;
mod reference;

use std::path::PathBuf;
use std::sync::{Arc, Mutex};
use std::time::Duration;

use aula_f75::lighting::HardwareLighting;
use lighting::{Lighting, OutputStatus, Power, Settings, Target};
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

/// The UI's single lighting call: preview immediately and, when allowed, apply to the device.
#[tauri::command]
fn lighting_set(svc: Svc<'_>, device: String, target: Target, power: Option<Power>) -> Result<(), String> {
    svc.set_target(&device, target, power)
}

#[tauri::command]
fn preview_enable(svc: Svc<'_>, device: String, on: bool) -> Result<(), String> {
    svc.set_preview(&device, on)
}

#[tauri::command]
fn preview_pause(svc: Svc<'_>, device: String, paused: bool) -> Result<(), String> {
    svc.set_paused(&device, paused)
}

#[tauri::command]
fn preview_scene(svc: Svc<'_>, device: String, scene: Option<ps_rgb::Scene>) -> Result<(), String> {
    svc.set_preview_scene(&device, scene)
}

#[tauri::command]
fn preview_key(svc: Svc<'_>, device: String, slot: u16) {
    svc.key(&device, slot);
}

#[tauri::command]
fn output_status(svc: Svc<'_>, device: String) -> Option<OutputStatus> {
    svc.status(&device)
}

/// Stores per-key colours in the keyboard's own per-key memory (explicit request only).
#[tauri::command]
async fn lighting_store_per_key(svc: Svc<'_>, device: String, colors: std::collections::BTreeMap<u16, ps_core::Rgb>) -> Result<String, String> {
    let svc = svc.inner().clone();
    blocking(move || svc.store_per_key(&device, colors)).await
}

#[tauri::command]
fn settings_get(svc: Svc<'_>) -> Settings {
    svc.settings()
}

#[tauri::command]
fn desk_list(svc: Svc<'_>) -> Result<Vec<serde_json::Value>, String> {
    svc.store().desks().map_err(|e| e.to_string())
}

#[tauri::command]
fn desk_save(svc: Svc<'_>, desk: serde_json::Value) -> Result<serde_json::Value, String> {
    svc.store().save_desk(desk).map_err(|e| e.to_string())
}

#[tauri::command]
fn desk_delete(svc: Svc<'_>, id: String) -> Result<(), String> {
    svc.store().delete_desk(&id).map_err(|e| e.to_string())
}

#[tauri::command]
fn hardware_permission_set(svc: Svc<'_>, adapter: String, on: bool) -> Result<Settings, String> {
    svc.set_permitted(&adapter, on)
}

#[tauri::command]
fn device_diagnostics(svc: Svc<'_>, device: String) -> Result<lighting::Diagnostics, String> {
    svc.diagnostics(&device)
}

#[tauri::command]
fn naga_side_plate_set(svc: Svc<'_>, plate: razer_naga_pro::SidePlate) -> Result<Settings, String> {
    svc.set_side_plate(plate)
}

#[tauri::command]
fn hardware_output_set(svc: Svc<'_>, adapter: String, on: bool) -> Result<Settings, String> {
    svc.set_hardware_output(&adapter, on)
}

// ---- calibration and ambient awareness -------------------------------------------------------

#[tauri::command]
fn calibration_get(svc: Svc<'_>, adapter: String) -> Result<ps_profiles::CalibrationState, String> {
    svc.calibration_state(&adapter)
}

/// Saves the presets (enable flag, active preset, list) and applies the result immediately.
#[tauri::command]
fn calibration_save(svc: Svc<'_>, adapter: String, state: ps_profiles::CalibrationState) -> Result<ps_profiles::CalibrationState, String> {
    svc.save_calibration(&adapter, state)
}

/// The calibration wizard's working calibration for one keyboard (`None` = back to the stored one).
#[tauri::command]
fn calibration_preview(svc: Svc<'_>, device: String, calibration: Option<ps_rgb::Calibration>) -> Result<(), String> {
    svc.preview_calibration(&device, calibration)
}

/// What a calibration does to some colours (for the comparison swatches).
#[tauri::command]
fn calibration_correct(calibration: ps_rgb::Calibration, colors: Vec<ps_core::Rgb>) -> Vec<ps_core::Rgb> {
    let k = calibration.compile();
    colors.into_iter().map(|c| k.apply_rgb(c)).collect()
}

/// A test pattern on the keyboard instead of its lighting (`None` = back to the lighting).
#[tauri::command]
fn lighting_override(svc: Svc<'_>, device: String, scene: Option<ps_rgb::Scene>) -> Result<(), String> {
    svc.set_override(&device, scene)
}

#[tauri::command]
async fn displays_list() -> Result<Vec<ps_capture::DisplayInfo>, String> {
    blocking(|| ps_capture::displays().map_err(|e| e.to_string())).await
}

#[tauri::command]
fn ambient_status(svc: Svc<'_>) -> Vec<ambient::AmbientStatus> {
    svc.ambient_status()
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
            hardware_permission_set,
            device_diagnostics,
            naga_side_plate_set,
            desk_list,
            desk_save,
            desk_delete,
            app_info,
            f75_effects,
            lighting_read,
            lighting_set,
            lighting_store_per_key,
            preview_enable,
            preview_key,
            preview_pause,
            preview_scene,
            output_status,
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
            calibration_get,
            calibration_save,
            calibration_preview,
            calibration_correct,
            lighting_override,
            displays_list,
            ambient_status,
            reference::reference_show,
            reference::reference_hide,
            reference::reference_pattern,
        ])
        .setup(|app| {
            let handle = app.handle().clone();
            let store = app.state::<Devices>().0.clone();
            let svc = Lighting::new(handle.clone(), store.clone(), ambient::CaptureHub::new());
            app.manage(svc.clone());
            {
                let svc = svc.clone();
                keyinput::start(move |key| svc.key_from_hardware(key));
            }
            let svc2 = svc.clone();
            ps_discovery::watch(Duration::from_secs(2), Duration::from_secs(30), move |list| {
                if let Ok(mut d) = store.lock() {
                    *d = list.clone();
                }
                let _ = handle.emit("devices", list);
                svc2.devices_changed();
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
            // Only the main window hides to the tray; the reference window just closes.
            if window.label() != "main" {
                return;
            }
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
