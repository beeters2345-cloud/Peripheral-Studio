//! The calibration wizard's reference colour, full screen on the chosen display.
//!
//! A borderless, always-on-top window covers the selected monitor and shows what the wizard
//! sends (a solid colour or a gradient). It changes nothing about the display itself: no
//! brightness, colour profile, HDR or GPU setting is touched.

use std::sync::Mutex;

use tauri::{AppHandle, Emitter, Manager, PhysicalPosition, PhysicalSize, WebviewUrl, WebviewWindowBuilder};

const LABEL: &str = "reference";

/// The last pattern, for a reference page that loads after it was sent.
static PATTERN: Mutex<Option<serde_json::Value>> = Mutex::new(None);

/// Shows `pattern` full screen on `display` (a GDI name such as `\\.\DISPLAY2`).
/// Async: creating a window from a synchronous command can deadlock on Windows.
#[tauri::command]
pub async fn reference_show(app: AppHandle, display: String, pattern: serde_json::Value) -> Result<(), String> {
    if let Ok(mut p) = PATTERN.lock() {
        *p = Some(pattern.clone());
    }
    let monitors = app.available_monitors().map_err(|e| e.to_string())?;
    let m = monitors.into_iter().find(|m| m.name().is_some_and(|n| *n == display)).ok_or("That display is not connected.")?;
    let (pos, size) = (*m.position(), *m.size());
    let win = match app.get_webview_window(LABEL) {
        Some(w) => w,
        None => WebviewWindowBuilder::new(&app, LABEL, WebviewUrl::App("index.html".into()))
            .title("Peripheral Studio calibration reference")
            .decorations(false)
            .resizable(false)
            .skip_taskbar(true)
            .always_on_top(true)
            .focused(false)
            .visible(false)
            .build()
            .map_err(|e| e.to_string())?,
    };
    let on_monitor = win.outer_position().ok() == Some(PhysicalPosition::new(pos.x, pos.y)) && win.is_visible().unwrap_or(false);
    if !on_monitor {
        let _ = win.set_fullscreen(false);
        win.set_position(PhysicalPosition::new(pos.x, pos.y)).map_err(|e| e.to_string())?;
        win.set_size(PhysicalSize::new(size.width, size.height)).map_err(|e| e.to_string())?;
        win.show().map_err(|e| e.to_string())?;
        let _ = win.set_fullscreen(true);
    }
    app.emit_to(LABEL, "reference-pattern", pattern).map_err(|e| e.to_string())
}

#[tauri::command]
pub fn reference_hide(app: AppHandle) {
    if let Ok(mut p) = PATTERN.lock() {
        *p = None;
    }
    if let Some(w) = app.get_webview_window(LABEL) {
        let _ = w.destroy();
    }
}

/// The current pattern (for the reference page when it loads).
#[tauri::command]
pub fn reference_pattern() -> Option<serde_json::Value> {
    PATTERN.lock().ok().and_then(|p| p.clone())
}
