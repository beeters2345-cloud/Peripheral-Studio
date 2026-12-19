//! Settings → Diagnostics: what discovery found and why, each device's lighting chain, the log
//! file, and which copy of Peripheral Studio is running and starts at login.
//!
//! Everything here is read-only except the owner's own buttons: rescan, retry, and replacing a
//! login entry that starts a different copy of the app.

use std::io::Write;
use std::path::{Path, PathBuf};
use std::sync::Arc;

use serde::Serialize;
use tauri::State;

use crate::lighting::Lighting;

// ---- log file ----------------------------------------------------------------------------------

const LOG_LIMIT: u64 = 2 * 1024 * 1024;

pub fn log_path() -> PathBuf {
    ps_profiles::paths::data_root().join("logs").join("peripheral-studio.log")
}

/// Writes every log line to stderr and to the log file (rotated at 2 MB, one old file kept).
struct Tee {
    file: Option<std::fs::File>,
    path: PathBuf,
    written: u64,
}

impl Tee {
    fn open(path: PathBuf) -> Self {
        if let Some(d) = path.parent() {
            let _ = std::fs::create_dir_all(d);
        }
        let written = std::fs::metadata(&path).map(|m| m.len()).unwrap_or(0);
        let file = std::fs::OpenOptions::new().create(true).append(true).open(&path).ok();
        Self { file, path, written }
    }

    fn rotate(&mut self) {
        self.file = None;
        let old = self.path.with_extension("log.1");
        let _ = std::fs::remove_file(&old);
        let _ = std::fs::rename(&self.path, &old);
        self.file = std::fs::OpenOptions::new().create(true).append(true).open(&self.path).ok();
        self.written = 0;
    }
}

impl Write for Tee {
    fn write(&mut self, buf: &[u8]) -> std::io::Result<usize> {
        let _ = std::io::stderr().write_all(buf);
        if self.written > LOG_LIMIT {
            self.rotate();
        }
        if let Some(f) = self.file.as_mut() {
            if f.write_all(buf).is_ok() {
                self.written += buf.len() as u64;
            }
        }
        Ok(buf.len())
    }

    fn flush(&mut self) -> std::io::Result<()> {
        if let Some(f) = self.file.as_mut() {
            f.flush()?;
        }
        Ok(())
    }
}

/// Starts logging to stderr and the log file (`info` unless `RUST_LOG` says otherwise).
pub fn init_logging() {
    let tee = Tee::open(log_path());
    env_logger::Builder::from_env(env_logger::Env::default().default_filter_or("info"))
        .format_timestamp_millis()
        .target(env_logger::Target::Pipe(Box::new(tee)))
        .init();
    log::info!("Peripheral Studio {} started from {}", env!("CARGO_PKG_VERSION"), std::env::current_exe().map(|p| p.display().to_string()).unwrap_or_default());
}

fn log_tail(lines: usize) -> Vec<String> {
    let text = std::fs::read_to_string(log_path()).unwrap_or_default();
    let all: Vec<&str> = text.lines().collect();
    all[all.len().saturating_sub(lines)..].iter().map(|s| s.to_string()).collect()
}

// ---- login entries -----------------------------------------------------------------------------

/// Something set to start at login that is (or launches) Peripheral Studio.
#[derive(Debug, Clone, Serialize, PartialEq, Eq)]
pub struct LoginEntry {
    /// `startup_folder` (a shortcut) or `run_key` (the registry entry this app writes).
    pub source: String,
    /// The shortcut file, or the registry value name.
    pub location: String,
    pub target: String,
    /// Whether the entry starts this very copy.
    pub this_copy: bool,
}

/// The target of a Windows shortcut (`.lnk`): the LinkInfo local base path (MS-SHLLINK 2.3).
pub fn lnk_target(bytes: &[u8]) -> Option<String> {
    let u16_at = |o: usize| bytes.get(o..o + 2).map(|b| u16::from_le_bytes([b[0], b[1]]) as usize);
    let u32_at = |o: usize| bytes.get(o..o + 4).map(|b| u32::from_le_bytes([b[0], b[1], b[2], b[3]]) as usize);
    if u32_at(0)? != 0x4C {
        return None;
    }
    let flags = u32_at(0x14)?;
    let mut at = 0x4C;
    if flags & 0x1 != 0 {
        at += 2 + u16_at(at)?;
    }
    if flags & 0x2 == 0 {
        return None;
    }
    let info = at;
    let base = u32_at(info + 0x10)?;
    let start = info + base;
    let end = start + bytes.get(start..)?.iter().position(|&b| b == 0)?;
    let s: String = bytes[start..end].iter().map(|&b| b as char).collect();
    (!s.is_empty()).then_some(s)
}

fn same_file(a: &str, b: &Path) -> bool {
    let norm = |p: &Path| p.canonicalize().unwrap_or_else(|_| p.to_path_buf()).display().to_string().to_ascii_lowercase();
    norm(Path::new(a.trim_matches('"'))) == norm(b)
}

#[cfg(windows)]
fn startup_folder() -> Option<PathBuf> {
    std::env::var_os("APPDATA").map(|a| PathBuf::from(a).join(r"Microsoft\Windows\Start Menu\Programs\Startup"))
}

#[cfg(windows)]
fn run_key_value() -> Option<String> {
    use windows_sys::Win32::System::Registry::{HKEY_CURRENT_USER, RRF_RT_REG_SZ, RegGetValueW};
    let key: Vec<u16> = r"Software\Microsoft\Windows\CurrentVersion\Run".encode_utf16().chain([0]).collect();
    let name: Vec<u16> = "Peripheral Studio".encode_utf16().chain([0]).collect();
    let mut buf = vec![0u16; 1024];
    let mut size = (buf.len() * 2) as u32;
    // SAFETY: the buffers outlive the call and `size` is their size in bytes.
    let r = unsafe { RegGetValueW(HKEY_CURRENT_USER, key.as_ptr(), name.as_ptr(), RRF_RT_REG_SZ, std::ptr::null_mut(), buf.as_mut_ptr().cast(), &mut size) };
    if r != 0 {
        return None;
    }
    let n = buf.iter().position(|&c| c == 0).unwrap_or(buf.len());
    Some(String::from_utf16_lossy(&buf[..n]))
}

/// Login entries that start Peripheral Studio (this copy or another one).
pub fn login_entries() -> Vec<LoginEntry> {
    let mut out = Vec::new();
    let me = std::env::current_exe().unwrap_or_default();
    #[cfg(windows)]
    {
        if let Some(dir) = startup_folder() {
            for e in std::fs::read_dir(dir).into_iter().flatten().flatten() {
                let p = e.path();
                let name = p.file_name().map(|n| n.to_string_lossy().to_ascii_lowercase()).unwrap_or_default();
                if !name.ends_with(".lnk") {
                    continue;
                }
                let Some(target) = std::fs::read(&p).ok().and_then(|b| lnk_target(&b)) else { continue };
                if !(name.contains("peripheral") || target.to_ascii_lowercase().contains("peripheral")) {
                    continue;
                }
                out.push(LoginEntry { source: "startup_folder".into(), location: p.display().to_string(), this_copy: same_file(&target, &me), target });
            }
        }
        if let Some(v) = run_key_value() {
            let exe = if let Some(rest) = v.strip_prefix('"') { rest.split('"').next().unwrap_or("").to_string() } else { v.split(" --").next().unwrap_or(&v).to_string() };
            out.push(LoginEntry { source: "run_key".into(), location: "Peripheral Studio".into(), this_copy: same_file(&exe, &me), target: v });
        }
    }
    let _ = &me;
    out
}

// ---- report ------------------------------------------------------------------------------------

#[derive(Serialize)]
pub struct DeviceReport {
    pub device: ps_core::DeviceInfo,
    pub output: Option<crate::lighting::OutputStatus>,
    pub chain: Option<crate::lighting::Diagnostics>,
    /// Live write numbers while the device is driven (frames per second, write time, errors).
    pub link: Option<crate::lighting::LinkStatus>,
}

#[derive(Serialize)]
pub struct Report {
    pub version: &'static str,
    pub exe: String,
    pub platform: String,
    pub generated: String,
    pub devices: Vec<DeviceReport>,
    pub decisions: Vec<ps_discovery::Decision>,
    pub login: Vec<LoginEntry>,
    pub log_file: String,
    pub log: Vec<String>,
}

fn now_text() -> String {
    let s = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_secs()).unwrap_or(0);
    format!("{s} (seconds since 1970, UTC)")
}

pub fn build(devices: &[ps_core::DeviceInfo], svc: &Lighting, log_lines: usize) -> Report {
    Report {
        version: env!("CARGO_PKG_VERSION"),
        exe: std::env::current_exe().map(|p| p.display().to_string()).unwrap_or_default(),
        platform: format!("{} {}", std::env::consts::OS, std::env::consts::ARCH),
        generated: now_text(),
        devices: devices
            .iter()
            .map(|d| {
                let link = svc.link_statuses().into_iter().find(|l| l.device == d.id);
                DeviceReport { device: d.clone(), output: svc.status(&d.id), chain: svc.diagnostics(&d.id).ok(), link }
            })
            .collect(),
        decisions: ps_discovery::report(),
        login: login_entries(),
        log_file: log_path().display().to_string(),
        log: log_tail(log_lines),
    }
}

/// Replaces identifying details: device instance ids and serial-like path parts, the user's
/// folder and name. Vendor and product ids stay (they identify the model, not the person).
pub fn redact(text: &str, ids: &[String]) -> String {
    let mut t = text.to_string();
    for (i, id) in ids.iter().enumerate() {
        if !id.is_empty() {
            t = t.replace(id, &format!("device-{}", i + 1));
            t = t.replace(&id.replace('\\', "\\\\"), &format!("device-{}", i + 1));
        }
    }
    for var in ["USERPROFILE", "HOME"] {
        if let Some(home) = std::env::var_os(var).map(|h| h.to_string_lossy().to_string()).filter(|h| h.len() > 3) {
            t = t.replace(&home, "%USERPROFILE%");
            t = t.replace(&home.replace('\\', "\\\\"), "%USERPROFILE%");
        }
    }
    if let Some(user) = std::env::var_os("USERNAME").or_else(|| std::env::var_os("USER")).map(|u| u.to_string_lossy().to_string()).filter(|u| u.len() > 2) {
        t = t.replace(&user, "<user>");
    }
    t
}

fn ids_of(r: &Report) -> Vec<String> {
    let mut ids: Vec<String> = r.decisions.iter().map(|d| d.id.clone()).collect();
    for d in &r.devices {
        if !ids.contains(&d.device.id) {
            ids.push(d.device.id.clone());
        }
    }
    // Longest first, so an id that contains another is replaced whole.
    ids.sort_by_key(|s| std::cmp::Reverse(s.len()));
    ids
}

// ---- commands ----------------------------------------------------------------------------------

#[tauri::command]
pub fn diagnostics_report(devices: State<'_, crate::Devices>, svc: State<'_, Arc<Lighting>>) -> Report {
    let list = devices.0.lock().map(|d| d.clone()).unwrap_or_default();
    build(&list, &svc, 60)
}

/// The full report as text, redacted unless the owner turns that off.
#[tauri::command]
pub fn diagnostics_text(devices: State<'_, crate::Devices>, svc: State<'_, Arc<Lighting>>, redacted: bool) -> String {
    let list = devices.0.lock().map(|d| d.clone()).unwrap_or_default();
    let r = build(&list, &svc, 400);
    let text = serde_json::to_string_pretty(&r).unwrap_or_default();
    if redacted { redact(&text, &ids_of(&r)) } else { text }
}

/// Saves the report to a file the owner picked.
#[tauri::command]
pub fn diagnostics_export(devices: State<'_, crate::Devices>, svc: State<'_, Arc<Lighting>>, path: PathBuf, redacted: bool) -> Result<(), String> {
    let text = diagnostics_text(devices, svc, redacted);
    std::fs::write(&path, text).map_err(|e| e.to_string())
}

#[tauri::command]
pub fn diagnostics_rescan() {
    ps_discovery::rescan();
}

#[tauri::command]
pub fn diagnostics_retry() {
    ps_discovery::retry_all();
}

/// Makes this copy the one that starts at login: removes Startup-folder shortcuts that start a
/// different copy of Peripheral Studio, and (re)writes this copy's own login entry. Only ever
/// run from the owner's button.
#[tauri::command]
pub fn login_use_this_copy() -> Result<Vec<LoginEntry>, String> {
    for e in login_entries() {
        if e.source == "startup_folder" && !e.this_copy {
            std::fs::remove_file(&e.location).map_err(|err| format!("Could not remove {}: {err}", e.location))?;
            log::info!("removed a login shortcut that started another copy: {} -> {}", e.location, e.target);
        }
    }
    crate::shell::set_login(true)?;
    Ok(login_entries())
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A shortcut built by Windows to `C:\Projects\PeripheralStudio\bin\Peripheral Studio.exe`
    /// has this LinkInfo shape; the test builds the minimal valid file around it.
    fn lnk(target: &str) -> Vec<u8> {
        let mut b = vec![0u8; 0x4C];
        b[0] = 0x4C;
        b[0x14] = 0x02; // HasLinkInfo only
        let info_start = b.len();
        let header = 0x1C;
        let size = header + target.len() + 1;
        b.extend((size as u32).to_le_bytes());
        b.extend((header as u32).to_le_bytes());
        b.extend(1u32.to_le_bytes()); // VolumeIDAndLocalBasePath
        b.extend(0u32.to_le_bytes()); // VolumeIDOffset
        b.extend((header as u32).to_le_bytes()); // LocalBasePathOffset
        b.extend(0u32.to_le_bytes());
        b.extend(0u32.to_le_bytes());
        assert_eq!(b.len() - info_start, header);
        b.extend(target.as_bytes());
        b.push(0);
        b
    }

    #[test]
    fn shortcut_targets_are_read() {
        assert_eq!(lnk_target(&lnk(r"C:\Projects\PeripheralStudio\bin\Peripheral Studio.exe")).as_deref(), Some(r"C:\Projects\PeripheralStudio\bin\Peripheral Studio.exe"));
        assert_eq!(lnk_target(b"not a shortcut"), None);
    }

    #[test]
    fn the_users_real_startup_shortcut_points_where_windows_says() {
        // Only runs where that shortcut exists (the maintainer's laptop); elsewhere it is skipped.
        let Some(appdata) = std::env::var_os("APPDATA") else { return };
        let p = PathBuf::from(appdata).join(r"Microsoft\Windows\Start Menu\Programs\Startup\Peripheral Studio.lnk");
        let Ok(bytes) = std::fs::read(&p) else { return };
        let t = lnk_target(&bytes).expect("target");
        assert!(t.to_ascii_lowercase().ends_with(".exe"), "{t}");
    }

    #[test]
    fn redaction_hides_ids_and_the_user_folder() {
        let id = r"USB\VID_258A&PID_010C\7&2F1B&0&4".to_string();
        let text = format!("{{\"id\":\"{}\",\"exe\":\"{}\"}}", id.replace('\\', "\\\\"), "C:\\\\Users\\\\someone\\\\app.exe");
        let out = redact(&text, &[id]);
        assert!(out.contains("device-1"));
        assert!(!out.contains("7&2F1B"));
    }
}
