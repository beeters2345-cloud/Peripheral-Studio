//! Peripheral Studio desktop shell.
//!
//! Runs device discovery on a background thread and pushes the device list to the UI
//! (`devices` event, `list_devices` command), and hosts the lighting service (previews, live
//! output, saves, profiles). Closing the window hides it to the tray so lighting keeps running;
//! Quit is in the tray menu and restores the keyboard's own effect if live output was on.

#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod ambient;
mod changelog;
mod keyinput;
mod lighting;
mod reference;
mod updates;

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
use tauri_plugin_autostart::ManagerExt as _;
use updates::Updates;

#[derive(Default)]
struct Devices(Arc<Mutex<Vec<DeviceInfo>>>);

type Svc<'a> = State<'a, Arc<Lighting>>;

#[tauri::command]
fn list_devices(state: State<'_, Devices>) -> Vec<DeviceInfo> {
    state.0.lock().map(|d| d.clone()).unwrap_or_default()
}

/// Set when the data folder could not be migrated at start-up (shown in Settings).
static MIGRATION_ERROR: Mutex<Option<String>> = Mutex::new(None);

#[tauri::command]
fn app_info() -> serde_json::Value {
    serde_json::json!({
        "version": env!("CARGO_PKG_VERSION"),
        "license": env!("CARGO_PKG_LICENSE"),
        "platform": std::env::consts::OS,
        "arch": std::env::consts::ARCH,
        "kind": updates::InstallKind::detect(),
        // Linux builds are a beta until promoted on purpose.
        "beta_platform": cfg!(target_os = "linux"),
        "data_dir": ps_profiles::paths::data_root(),
        "extensions_dir": ps_profiles::paths::extensions_root(),
        "extension_api": ps_extensions::API_VERSION,
        "migration_error": MIGRATION_ERROR.lock().ok().and_then(|e| e.clone()),
    })
}

/// Opens a page of this project on GitHub in the default browser. Nothing else may be opened.
#[tauri::command]
fn open_project_page(app: AppHandle, url: String) -> Result<(), String> {
    use tauri_plugin_opener::OpenerExt;
    let base = format!("https://github.com/{}", updates::REPO);
    if url != base && !url.starts_with(&format!("{base}/")) {
        return Err("Only Peripheral Studio's own GitHub pages can be opened.".into());
    }
    app.opener().open_url(url, None::<&str>).map_err(|e| e.to_string())
}

/// Installed extensions (declarative content only; nothing is executed), with any problem found.
#[tauri::command]
fn extensions_list() -> Vec<ps_extensions::Installed> {
    ps_extensions::installed(&ps_profiles::paths::extensions_root(), env!("CARGO_PKG_VERSION"), std::env::consts::OS)
}

/// Launch at login (Windows registry Run key / XDG autostart entry), started hidden in the tray.
#[tauri::command]
fn autostart_get(app: AppHandle) -> Result<bool, String> {
    app.autolaunch().is_enabled().map_err(|e| e.to_string())
}

#[tauri::command]
fn autostart_set(app: AppHandle, on: bool) -> Result<bool, String> {
    let a = app.autolaunch();
    if on { a.enable() } else { a.disable() }.map_err(|e| e.to_string())?;
    a.is_enabled().map_err(|e| e.to_string())
}

/// Brings the data folder to the current layout before anything reads it.
fn migrate_data() {
    let root = ps_profiles::paths::data_root();
    match ps_profiles::schema::prepare(&root, env!("CARGO_PKG_VERSION"), |i, n, label| {
        if n > 0 && label != "done" {
            log::info!("migrating settings: step {} of {n}: {label}", i + 1);
        }
    }) {
        Ok(r) if r.newer_data => log::warn!("settings were written by a newer Peripheral Studio (layout {}); left unchanged", r.from),
        Ok(r) if !r.steps.is_empty() => log::info!("settings migrated from layout {} to {} (backup in {:?})", r.from, r.to, r.backup),
        Ok(_) => {}
        Err(e) => {
            log::error!("settings migration failed: {e}");
            if let Ok(mut m) = MIGRATION_ERROR.lock() {
                *m = Some(e);
            }
        }
    }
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
fn device_model_set(svc: Svc<'_>, vid: u16, pid: u16, definition: Option<String>) -> Result<Settings, String> {
    svc.set_model(vid, pid, definition)
}

#[tauri::command]
async fn device_performance(svc: tauri::State<'_, std::sync::Arc<lighting::Lighting>>, device: String) -> Result<lighting::Performance, String> {
    let svc = svc.inner().clone();
    tauri::async_runtime::spawn_blocking(move || svc.performance(&device)).await.map_err(|e| e.to_string())?
}

#[tauri::command]
async fn device_dpi_set(svc: tauri::State<'_, std::sync::Arc<lighting::Lighting>>, device: String, x: u16, y: u16) -> Result<lighting::Performance, String> {
    let svc = svc.inner().clone();
    tauri::async_runtime::spawn_blocking(move || svc.set_dpi(&device, x, y)).await.map_err(|e| e.to_string())?
}

#[tauri::command]
async fn device_polling_set(svc: tauri::State<'_, std::sync::Arc<lighting::Lighting>>, device: String, hz: u32) -> Result<lighting::Performance, String> {
    let svc = svc.inner().clone();
    tauri::async_runtime::spawn_blocking(move || svc.set_polling(&device, hz)).await.map_err(|e| e.to_string())?
}

#[tauri::command]
fn device_database() -> Vec<serde_json::Value> {
    // Name, kind and status of every model, for the model chooser and the compatibility list.
    ps_devices::all()
        .iter()
        .map(|d| serde_json::json!({ "id": d.id, "vendor": d.vendor, "model": d.model, "kind": d.kind, "status": d.status, "limitations": d.limitations }))
        .collect()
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

// ---- adaptive hardware calibration and the Caps Lock indicator -----------------------------

#[tauri::command]
fn adaptive_get(svc: Svc<'_>, adapter: String) -> Result<ps_rgb::AdaptiveState, String> {
    svc.adaptive_state(&adapter)
}

/// Saves the adaptive profiles (enable flag, active profile, list) and applies the result.
#[tauri::command]
fn adaptive_save(svc: Svc<'_>, adapter: String, state: ps_rgb::AdaptiveState) -> Result<ps_rgb::AdaptiveState, String> {
    svc.save_adaptive(&adapter, state)
}

/// The adaptive wizard's working profile for one device (`None` = back to the stored one).
#[tauri::command]
fn adaptive_preview(svc: Svc<'_>, device: String, profile: Option<ps_rgb::SidePanelProfile>) -> Result<(), String> {
    svc.preview_adaptive(&device, profile)
}

/// What the stored calibration and a profile do to some colours (calibrated, then compensated).
#[tauri::command]
fn adaptive_evaluate(svc: Svc<'_>, adapter: String, profile: Option<ps_rgb::AdaptiveProfile>, colors: Vec<ps_core::Rgb>) -> Vec<lighting::Evaluated> {
    svc.evaluate(&adapter, profile, &colors)
}

/// Which colour stages the device gets while a calibration tool compares them (never stored).
#[tauri::command]
fn lighting_compare(svc: Svc<'_>, device: String, mode: lighting::CompareMode) -> Result<(), String> {
    svc.set_compare(&device, mode)
}

/// A test colour on some slots of a device (`None` = back to its lighting).
#[tauri::command]
fn lighting_zone_test(svc: Svc<'_>, device: String, test: Option<lighting::ZoneTest>) -> Result<(), String> {
    svc.zone_test(&device, test)
}

/// Live screen-brightness numbers of a single-zone white keyboard (Ambient Awareness).
#[tauri::command]
fn ambient_mono_status(svc: Svc<'_>, device: String) -> Option<lighting::MonoStatus> {
    svc.mono_status(&device)
}

/// The last frame handed to the device after every colour stage (for fault reports).
#[tauri::command]
fn lighting_sent(svc: Svc<'_>, device: String) -> Option<Vec<ps_core::Rgb>> {
    svc.last_sent(&device)
}

#[tauri::command]
fn caps_indicator_set(svc: Svc<'_>, caps: lighting::CapsIndicator) -> Result<Settings, String> {
    svc.set_caps_indicator(caps)
}

#[tauri::command]
fn caps_lock_state() -> bool {
    keyinput::caps_lock()
}

#[tauri::command]
async fn displays_list() -> Result<Vec<ps_capture::DisplayInfo>, String> {
    blocking(|| ps_capture::displays().map_err(|e| e.to_string())).await
}

#[tauri::command]
fn ambient_status(svc: Svc<'_>) -> Vec<ambient::AmbientStatus> {
    svc.ambient_status()
}

/// Where each LED of a device samples the display under a layer's mapping (the same function the
/// lighting uses), for the screen mapping editor. `aspect` = display width / height.
#[tauri::command]
fn ambient_mapping(state: State<'_, Devices>, device: String, params: ps_rgb::AmbientParams, aspect: f32) -> Result<Vec<ps_rgb::ambient::MappedPoint>, String> {
    let layout = state.0.lock().map_err(|_| "device list lock")?.iter().find(|d| d.id == device).and_then(|d| d.layout.clone()).ok_or("The device has no lighting layout.")?;
    let points = ps_rgb::led_points(&layout);
    Ok(ps_rgb::ambient::map_points(&points, &params.mapping(), aspect))
}

/// A coarse mosaic (32 × 18 cell averages) of the display a layer samples, for the screen
/// mapping editor's preview. Only requested while the editor is open; nothing is stored.
#[derive(serde::Serialize)]
struct Snapshot {
    cols: usize,
    rows: usize,
    aspect: f32,
    content_rect: [f32; 4],
    cells: Vec<ps_core::Rgb>,
}

#[tauri::command]
fn ambient_snapshot(svc: Svc<'_>, params: ps_rgb::AmbientParams) -> Option<Snapshot> {
    let f = svc.screen_frame(&params)?;
    Some(Snapshot {
        cols: ps_rgb::ambient::GRID_W,
        rows: ps_rgb::ambient::GRID_H,
        aspect: f.aspect,
        content_rect: f.content_rect,
        cells: f.full.mean.iter().map(|c| c.to_rgb()).collect(),
    })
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

    migrate_data();
    let started_hidden = std::env::args().any(|a| a == "--minimized");

    let app = tauri::Builder::default()
        .plugin(tauri_plugin_single_instance::init(|app, _args, _cwd| show_main(app)))
        .plugin(tauri_plugin_dialog::init())
        .plugin(tauri_plugin_updater::Builder::new().build())
        .plugin(tauri_plugin_opener::init())
        .plugin(tauri_plugin_autostart::Builder::new().args(["--minimized"]).app_name("Peripheral Studio").build())
        .manage(Devices::default())
        .invoke_handler(tauri::generate_handler![
            list_devices,
            hardware_permission_set,
            device_diagnostics,
            naga_side_plate_set,
            device_model_set,
            device_performance,
            device_dpi_set,
            device_polling_set,
            device_database,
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
            ambient_mapping,
            ambient_snapshot,
            adaptive_get,
            adaptive_save,
            adaptive_preview,
            adaptive_evaluate,
            lighting_compare,
            lighting_zone_test,
            lighting_sent,
            ambient_mono_status,
            caps_indicator_set,
            caps_lock_state,
            reference::reference_show,
            reference::reference_hide,
            reference::reference_pattern,
            autostart_get,
            extensions_list,
            open_project_page,
            autostart_set,
            updates::update_state,
            updates::update_check,
            updates::update_set_prefs,
            updates::update_restart,
            updates::update_later,
            updates::update_startup_ok,
            updates::update_ack,
            updates::changelog_text,
        ])
        .setup(move |app| {
            let handle = app.handle().clone();
            let up = Updates::new(handle.clone());
            up.on_start();
            app.manage(up.clone());
            up.start();
            if !started_hidden {
                if let Some(w) = app.get_webview_window("main") {
                    let _ = w.show();
                }
            }
            let store = app.state::<Devices>().0.clone();
            let svc = Lighting::new(handle.clone(), store.clone(), ambient::CaptureHub::new());
            app.manage(svc.clone());
            {
                let svc = svc.clone();
                let h = handle.clone();
                keyinput::on_caps(move |on| {
                    let _ = h.emit("caps-lock", on);
                });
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
                    "quit" => {
                        if let Some(u) = app.try_state::<Arc<Updates>>() {
                            u.quitting();
                        }
                        app.exit(0)
                    }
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
            // After "Later": finish the staged update now that the user quit from the tray.
            if let Some(u) = app.try_state::<Arc<Updates>>() {
                u.on_exit();
            }
        }
    });
}
