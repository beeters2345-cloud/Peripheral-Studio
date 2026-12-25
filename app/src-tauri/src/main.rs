//! Peripheral Studio desktop shell.
//!
//! Runs device discovery on a background thread and pushes the device list to the UI
//! (`devices` event, `list_devices` command), and hosts the lighting service (previews, live
//! output, saves, profiles). The window and its web view are created only when the owner opens
//! them (a start at sign-in has none); closing the window hides it to the tray so lighting keeps
//! running, unless the owner chose otherwise. See `shell.rs` for start-up modes and the tray.

#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

#![cfg_attr(feature = "simulation", allow(unused))]
mod ambient;
mod changelog;
mod community;
mod compat;
mod diagnostics;
mod host;
mod keyinput;
mod lighting;
mod peripherals;
mod reference;
mod shell;
mod shortcuts;
#[cfg(feature = "simulation")]
mod simulation;
#[cfg(feature = "simulation")]
mod simulation_lit;
mod updates;

use std::path::PathBuf;
use std::sync::{Arc, Mutex};
use std::time::Duration;

use aula_f75::lighting::HardwareLighting;
use lighting::{Lighting, OutputStatus, Power, Settings, Target};
use ps_core::DeviceInfo;
use ps_profiles::LightingProfile;
use tauri::tray::{MouseButton, MouseButtonState, TrayIconBuilder, TrayIconEvent};
use tauri::{AppHandle, Emitter, Manager, RunEvent, State, WindowEvent};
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
        "beta_platform": cfg!(any(target_os = "linux", target_os = "macos")),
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
    let allowed = [format!("https://github.com/{}", updates::REPO), format!("https://github.com/{}", COMMUNITY_REPO), PAGES.to_string()];
    if !allowed.iter().any(|base| url == *base || url.starts_with(&format!("{base}/")) || url.starts_with(&format!("{base}?")) || url.starts_with(&format!("{base}#"))) {
        return Err("Only Peripheral Studio's own GitHub pages can be opened.".into());
    }
    app.opener().open_url(url, None::<&str>).map_err(|e| e.to_string())
}

/// The community repository (packages, registry, AI prompts) and the project website.
const COMMUNITY_REPO: &str = "beeters2345-cloud/Peripheral-Studio-Community";
const PAGES: &str = "https://beeters2345-cloud.github.io/Peripheral-Studio";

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

/// Opens real devices, except in a measurement build.
fn service_host(app: &AppHandle) -> host::Host {
    #[cfg(feature = "simulation")]
    return simulation_lit::host(app.clone());
    #[cfg(not(feature = "simulation"))]
    host::Host::real(app.clone())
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

/// The owner has several units of this model (or has not).
#[tauri::command]
fn device_separate_set(svc: Svc<'_>, definition: String, on: bool) -> Result<Settings, String> {
    svc.set_separate(&definition, on)
}

/// The keyboard's regional arrangement (ANSI, ISO, ABNT2, JIS).
#[tauri::command]
fn device_arrangement_set(svc: Svc<'_>, definition: String, variant: Option<String>) -> Result<Settings, String> {
    svc.set_arrangement(&definition, variant)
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
        .into_iter()
        .map(|d| serde_json::json!({ "id": d.id, "vendor": d.vendor, "model": d.model, "kind": d.kind, "status": d.status, "limitations": d.limitations }))
        .collect()
}

#[tauri::command]
fn naga_side_plate_set(svc: Svc<'_>, per: State<'_, Arc<peripherals::Peripherals>>, plate: razer_naga_pro::SidePlate) -> Result<Settings, String> {
    // A choice made here is a choice for the buttons too, and wins over what the mouse reports.
    for (id, adapter, _) in svc.lighting_devices() {
        if adapter == razer_naga_pro::ADAPTER {
            let _ = per.choose_panel(&id, Some(panel_of(plate)));
        }
    }
    svc.set_side_plate(plate)
}

fn panel_of(p: razer_naga_pro::SidePlate) -> ps_remap::Panel {
    match p {
        razer_naga_pro::SidePlate::Two => ps_remap::Panel::Two,
        razer_naga_pro::SidePlate::Six => ps_remap::Panel::Six,
        razer_naga_pro::SidePlate::Twelve => ps_remap::Panel::Twelve,
    }
}

#[tauri::command]
fn connection_brightness_set(svc: Svc<'_>, adapter: String, connection: ps_core::Connection, limit: Option<u8>) -> Result<Settings, String> {
    svc.set_connection_brightness(&adapter, connection, limit)
}

/// The button and identity service on real devices.
fn peripherals_service(app: &AppHandle, svc: Arc<Lighting>, store: lighting::SharedDevices) -> Arc<peripherals::Peripherals> {
    let (a, b, c, h) = (svc.clone(), svc.clone(), svc, app.clone());
    peripherals::Peripherals::new(
        peripherals::Ports {
            open: Box::new(|d| if cfg!(feature = "simulation") { Err("No devices in this build.".into()) } else { peripherals::open_real(d) }),
            // Reading and explicit assignments need permission and a verified identity, not Sync,
            // like the sensitivity settings.
            access: Box::new(move |d| a.check_access(d, false)),
            changed: Box::new(move |()| {
                let _ = h.emit("peripherals", ());
            }),
            triggers: Box::new(keyinput::set_launches),
            plate: Box::new(move |p| {
                let plate = match p {
                    ps_remap::Panel::Two => razer_naga_pro::SidePlate::Two,
                    ps_remap::Panel::Six => razer_naga_pro::SidePlate::Six,
                    ps_remap::Panel::Twelve => razer_naga_pro::SidePlate::Twelve,
                };
                if b.settings().naga_side_plate != plate
                    && let Err(e) = b.set_side_plate(plate)
                {
                    log::warn!("side plate: {e}");
                }
            }),
            auto: Box::new(|| shell::prefs().restore_lighting),
            separate: Box::new(move || c.settings().separate_models.iter().cloned().collect()),
            rescan: Box::new(ps_discovery::rescan),
            root: ps_profiles::paths::data_root(),
            trial: Duration::from_secs(15),
        },
        store,
    )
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
fn profile_rename(app: AppHandle, svc: Svc<'_>, adapter: String, id: String, name: String) -> Result<LightingProfile, String> {
    let p = svc.store().rename(&adapter, &id, &name).map_err(|e| e.to_string())?;
    shell::refresh_tray(&app);
    Ok(p)
}

#[tauri::command]
fn profile_activate(app: AppHandle, svc: Svc<'_>, adapter: String, id: Option<String>) -> Result<(), String> {
    svc.store().set_active(&adapter, id.as_deref()).map_err(|e| e.to_string())?;
    shell::refresh_tray(&app);
    Ok(())
}

/// Makes a profile active and applies it to the model's connected devices (first-run guide).
#[tauri::command]
fn profile_apply(app: AppHandle, svc: Svc<'_>, adapter: String, id: String) -> Result<(), String> {
    shell::set_paused(false);
    svc.activate_and_apply(&adapter, &id)?;
    shell::refresh_tray(&app);
    Ok(())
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

fn main() {
    shell::start_clock();
    #[cfg(feature = "simulation")]
    simulation::guard();
    diagnostics::init_logging();
    // Untested drivers exist only in pre-release versions (the Latest Release channel).
    ps_drivers::set_experimental(env!("CARGO_PKG_VERSION").contains('-'));
    let mode = shell::launch_mode(std::env::args().skip(1));

    migrate_data();
    // Preferences chosen in the installer (start-up, tray, updates) are applied once, before
    // anything reads them. `--apply-install-settings` does only that (the installer's Finish
    // without starting the app).
    if let Some(p) = shell::apply_install_prefs() {
        log::info!("applied the installer's preferences: {p:?}");
    }
    if mode.apply_install {
        return;
    }

    let app = tauri::Builder::default()
        .plugin(tauri_plugin_single_instance::init(|app, args, _cwd| {
            // A second start: a shortcut, the Start menu, the installer. Never a second copy.
            let m = shell::launch_mode(args.iter().skip(1));
            if m.quit {
                log::info!("asked to exit by another start (installer)");
                shell::quit(app);
            } else if m.settings {
                shell::open_page(app, "settings");
            } else if !m.background {
                shell::show_main(app);
            }
        }))
        .plugin(tauri_plugin_dialog::init())
        .plugin(tauri_plugin_updater::Builder::new().build())
        .plugin(tauri_plugin_opener::init())
        .manage(Devices::default())
        .invoke_handler(tauri::generate_handler![
            list_devices,
            diagnostics::diagnostics_report,
            diagnostics::diagnostics_text,
            diagnostics::diagnostics_export,
            diagnostics::diagnostics_rescan,
            diagnostics::diagnostics_retry,
            diagnostics::login_use_this_copy,
            compat::compat_report,
            compat::compat_save,
            hardware_permission_set,
            device_diagnostics,
            naga_side_plate_set,
            connection_brightness_set,
            peripherals::peripheral_state,
            peripherals::peripheral_read,
            peripherals::peripheral_plate,
            peripherals::buttons_save,
            peripherals::buttons_duplicate,
            peripherals::buttons_delete,
            peripherals::buttons_activate,
            peripherals::buttons_keep,
            peripherals::buttons_revert,
            peripherals::buttons_restore,
            peripherals::buttons_panel,
            peripherals::buttons_onboard,
            peripherals::buttons_experimental,
            peripherals::buttons_export,
            peripherals::buttons_import,
            peripherals::peripheral_settings_save,
            peripherals::identity_state,
            peripherals::identity_later,
            peripherals::identity_change,
            device_model_set,
            device_separate_set,
            device_arrangement_set,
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
            profile_apply,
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
            shell::autostart_get,
            shell::autostart_set,
            shell::shell_state,
            shell::shell_prefs_set,
            shell::take_pending_nav,
            shell::startup_metrics,
            shortcuts::shortcuts_get,
            shortcuts::shortcuts_set,
            community::community_overview,
            community::community_install,
            community::community_check,
            community::community_read_folder,
            community::community_import_folder,
            community::community_set_enabled,
            community::community_activate,
            community::community_uninstall,
            community::community_set_revoked,
            community::community_export,
            community::community_write_folder,
            open_project_page,
            updates::update_state,
            updates::update_check,
            updates::update_set_prefs,
            updates::update_restart,
            updates::update_later,
            updates::update_stable_offer,
            updates::update_install_stable,
            updates::update_beta_notice,
            updates::update_startup_ok,
            updates::update_ack,
            updates::changelog_text,
        ])
        .setup(move |app| {
            if mode.quit {
                // Nothing was running to ask: there is nothing to do.
                app.handle().exit(0);
                return Ok(());
            }
            shell::mark("core started");
            let handle = app.handle().clone();

            // Hardware first: devices and lighting must not wait for the window or the network.
            let store = app.state::<Devices>().0.clone();
            let svc = Lighting::new(service_host(&handle), store.clone(), ambient::CaptureHub::new());
            app.manage(svc.clone());
            let per = peripherals_service(&handle, svc.clone(), store.clone());
            app.manage(per.clone());
            #[cfg(not(feature = "simulation"))]
            {
                let per = per.clone();
                ps_discovery::set_identify(Arc::new(move |list| per.identify(list)));
            }
            {
                let svc = svc.clone();
                let h = handle.clone();
                keyinput::on_caps(move |on| {
                    let _ = h.emit("caps-lock", on);
                });
                if cfg!(not(feature = "simulation")) {
                    keyinput::start(move |key| svc.key_from_hardware(key));
                }
            }

            // Updates: the check itself runs later, off this thread (see updates.rs).
            let up = Updates::new(handle.clone());
            #[cfg(not(feature = "simulation"))]
            up.on_start();
            app.manage(up.clone());

            // Community device definitions and layouts join the device database before the first scan.
            community::reload(false);

            #[cfg(feature = "simulation")]
            {
                simulation::start(handle.clone(), svc.clone());
                return Ok(());
            }
            #[cfg(not(feature = "simulation"))]
            {
            let svc2 = svc.clone();
            let h2 = handle.clone();
            let up2 = up.clone();
            ps_discovery::watch(Duration::from_secs(2), Duration::from_secs(30), move |list| {
                if let Ok(mut d) = store.lock() {
                    *d = list.clone();
                }
                let _ = handle.emit("devices", list);
                svc2.devices_changed();
                per.devices_changed();
                shell::refresh_tray(&h2);
                if !shell::startup_metrics().iter().any(|m| m.what == "first device scan") {
                    shell::mark("first device scan");
                    // The essential start-up work is done: confirm a just-installed update now,
                    // whether or not a window is ever opened in this session.
                    up2.startup_ok();
                }
            });

            TrayIconBuilder::with_id("main")
                .icon(app.default_window_icon().cloned().expect("window icon"))
                .tooltip("Peripheral Studio")
                .show_menu_on_left_click(false)
                .on_menu_event(|app, e| shell::on_menu(app, e.id.as_ref()))
                .on_tray_icon_event(|tray, e| {
                    if let TrayIconEvent::Click { button: MouseButton::Left, button_state: MouseButtonState::Up, .. } = e {
                        shell::show_main(tray.app_handle());
                    }
                })
                .build(app)?;
            shell::refresh_tray(&app.handle().clone());
            shell::mark("tray ready");
            shortcuts::apply(app.handle());

            up.start();
            if mode.settings {
                shell::open_page(app.handle(), "settings");
            } else if !mode.background {
                shell::show_main(app.handle());
            }
            Ok(())
            }
        })
        .on_window_event(|window, event| {
            // Only the main window hides to the tray; the reference window just closes.
            if window.label() != "main" {
                return;
            }
            if let WindowEvent::CloseRequested { api, .. } = event {
                if let Some(w) = window.app_handle().get_webview_window("main") {
                    if shell::on_close_requested(&w) {
                        api.prevent_close();
                    }
                }
            }
        })
        .build(tauri::generate_context!())
        .expect("error while building Peripheral Studio");

    app.run(|app, event| match event {
        // No window open (a start at sign-in) must not end the app: it lives in the tray.
        RunEvent::ExitRequested { code: None, api, .. } => api.prevent_exit(),
        RunEvent::Exit => {
            // Stop live output so the keyboard returns to its own stored effect.
            if let Some(svc) = app.try_state::<Arc<Lighting>>() {
                svc.stop_all();
            }
            if let Some(p) = app.try_state::<Arc<peripherals::Peripherals>>() {
                p.stop();
            }
            // After "Later": finish the staged update now that the user quit from the tray.
            if let Some(u) = app.try_state::<Arc<Updates>>() {
                u.on_exit();
            }
        }
        _ => {}
    });
}
