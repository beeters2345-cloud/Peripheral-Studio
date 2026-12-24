//! Automatic updates from GitHub Releases.
//!
//! Built on `tauri-plugin-updater`: every package is checked against the minisign public key
//! compiled into the app (`plugins.updater.pubkey` in tauri.conf.json), and the signature must
//! name the announced version, so neither a tampered feed nor an older signed package is accepted.
//! Feeds are static JSON files attached to the `update-feed` release of the repository
//! (`stable-<os>.json`, `beta-<os>.json`; `stable.json` / `beta.json` for 0.1.0), written by the release workflow only after a maintainer publishes
//! a release, so a failed or draft build never reaches users.
//!
//! Flow: check (shortly after start-up, every six hours, on request, and with backoff after a
//! failure) → download in the background → verify → keep the verified package in the cache →
//! "Update ready". Nothing is installed until the user chooses Restart now, or quits from the tray
//! after choosing Later. A package is verified again right before it is installed.
//!
//! After an installed update starts, the frontend reports that start-up finished
//! (`update_startup_ok`); only then is the update recorded as successful and the "updated" notice
//! shown, once. Three starts of a new version that never finish are recorded as a failed update and
//! pause automatic installs.

use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use semver::Version;
use serde::{Deserialize, Serialize};
use tauri::{AppHandle, Emitter, Manager};
use tauri_plugin_updater::{Update, UpdaterExt};

use crate::lighting::Lighting;

pub const REPO: &str = "beeters2345-cloud/Peripheral-Studio";
const FEED_TAG: &str = "update-feed";
/// First check after start-up: late enough to never compete with it.
const FIRST_CHECK: Duration = Duration::from_secs(45);
const INTERVAL: Duration = Duration::from_secs(6 * 3600);
const RETRY_MIN: Duration = Duration::from_secs(60);
const RETRY_MAX: Duration = Duration::from_secs(3600);
const MAX_START_ATTEMPTS: u32 = 3;
const HISTORY: usize = 20;

pub const VERSION: &str = env!("CARGO_PKG_VERSION");

/// What the user chose to receive (Settings › Updates › Release channel). GitHub still publishes
/// three lines (stable, beta and alpha releases, see [`Track`]); users choose between two options.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "lowercase")]
pub enum Channel {
    /// Stable releases only.
    #[default]
    Stable,
    /// The newest published version of all: alpha, beta or stable, by semantic version.
    /// Earlier versions stored "beta" or "alpha"; both read as Latest Release.
    #[serde(alias = "beta", alias = "alpha")]
    Latest,
}

/// The release line a version is published on: `0.4.0-alpha.1` alpha, `0.3.0-beta.2` beta,
/// `0.3.0` stable. Any other pre-release counts as alpha. Ordered from stable to experimental.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Track {
    Stable,
    Beta,
    Alpha,
}

pub fn track_of(version: &str) -> Track {
    match version.split_once('-').map(|(_, pre)| pre.split('.').next().unwrap_or("").to_ascii_lowercase()) {
        None => Track::Stable,
        Some(p) if p == "beta" || p == "rc" => Track::Beta,
        Some(_) => Track::Alpha,
    }
}

/// Reads `updates.json`, migrating the three-channel preference of earlier versions: "stable"
/// stays Stable, "alpha" becomes Latest Release, and "beta" becomes Latest Release with
/// [`Stored::beta_notice`] set, so the user is told they will now also receive alphas (and
/// can choose Stable) before any alpha is offered.
pub fn load_stored(bytes: &[u8]) -> Option<Stored> {
    let raw: serde_json::Value = serde_json::from_slice(bytes).ok()?;
    let was_beta = raw.pointer("/prefs/channel").and_then(|v| v.as_str()) == Some("beta");
    let mut s: Stored = serde_json::from_value(raw).ok()?;
    if was_beta {
        s.beta_notice = true;
    }
    Some(s)
}

/// How this copy was installed; decides what the updater may do.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum InstallKind {
    /// Windows NSIS installer: downloads, verifies and installs itself.
    Installer,
    /// Linux AppImage: replaces itself in place.
    Appimage,
    /// Linux DEB / RPM: installed through the system package manager, which asks for permission.
    Deb,
    Rpm,
    /// macOS app bundle: replaces itself in place (beta platform).
    Macapp,
    /// Portable ZIP: never modified; new versions are announced with a download link.
    Portable,
    /// A development build: no update checks at all.
    Development,
}

impl InstallKind {
    pub fn detect() -> Self {
        if cfg!(debug_assertions) && !cfg!(feature = "update-test") {
            return Self::Development;
        }
        if ps_profiles::paths::is_portable() {
            return Self::Portable;
        }
        use tauri::utils::config::BundleType;
        match tauri::utils::platform::bundle_type() {
            Some(BundleType::Nsis) | Some(BundleType::Msi) => Self::Installer,
            Some(BundleType::AppImage) => Self::Appimage,
            Some(BundleType::Deb) => Self::Deb,
            Some(BundleType::Rpm) => Self::Rpm,
            Some(BundleType::App) if cfg!(target_os = "macos") => Self::Macapp,
            // A raw executable outside an installer (e.g. unzipped): treat as portable.
            _ if cfg!(windows) => Self::Portable,
            _ => Self::Development,
        }
    }
    /// May the package be downloaded and installed by the app itself?
    pub fn self_installs(self) -> bool {
        matches!(self, Self::Installer | Self::Appimage | Self::Macapp | Self::Deb | Self::Rpm)
    }
    /// May it be installed without a further question (no system password prompt)?
    pub fn silent_install(self) -> bool {
        matches!(self, Self::Installer | Self::Appimage | Self::Macapp)
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct Prefs {
    pub channel: Channel,
    pub auto_check: bool,
    pub auto_download: bool,
    /// Finish a staged update when the app is quit from the tray.
    pub install_on_quit: bool,
    /// Show the "update ready" notice in the window (the tray always says so).
    pub notify_ready: bool,
    /// Show what changed the first time the window opens after an update.
    pub show_notes: bool,
}

impl Default for Prefs {
    fn default() -> Self {
        Self { channel: Channel::Stable, auto_check: true, auto_download: true, install_on_quit: true, notify_ready: true, show_notes: true }
    }
}

/// Applies the update choices made in the installer to `updates.json` (before the app starts).
pub fn apply_install_prefs(ip: &crate::shell::InstallPrefs) {
    let file = ps_profiles::paths::data_root().join("updates.json");
    let mut stored: Stored = std::fs::read(&file).ok().and_then(|b| load_stored(&b)).unwrap_or_default();
    let p = &mut stored.prefs;
    if let Some(v) = ip.auto_check {
        p.auto_check = v;
    }
    if let Some(v) = ip.auto_download {
        p.auto_download = v;
    }
    if let Some(v) = ip.notify_ready {
        p.notify_ready = v;
    }
    if let Some(v) = ip.show_notes {
        p.show_notes = v;
    }
    if let Some(v) = ip.prereleases {
        p.channel = if v { Channel::Latest } else { Channel::Stable };
        stored.beta_notice = false;
    }
    if let Some(d) = file.parent() {
        let _ = std::fs::create_dir_all(d);
    }
    let tmp = file.with_extension("json.tmp");
    if serde_json::to_vec_pretty(&stored).ok().is_some_and(|b| std::fs::write(&tmp, b).is_ok()) {
        let _ = std::fs::rename(&tmp, &file);
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct HistoryEntry {
    pub from: String,
    pub to: String,
    pub at: u64,
    /// "installed" or "failed".
    pub outcome: String,
    #[serde(default)]
    pub detail: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Staged {
    pub version: String,
    pub file: String,
    /// The feed entry as fetched; restored through the updater (which re-checks version and target).
    pub raw: serde_json::Value,
    #[serde(default)]
    pub notes: String,
    #[serde(default)]
    pub size: u64,
    /// An older stable version the user chose to install after switching to Stable.
    #[serde(default)]
    pub downgrade: bool,
}

impl Staged {
    /// Still worth keeping: newer than this build, or a downgrade the user asked for.
    fn usable(&self) -> bool {
        if self.downgrade { newer(VERSION, &self.version) } else { newer(&self.version, VERSION) }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Pending {
    pub from: String,
    pub to: String,
    #[serde(default)]
    pub notes: String,
    #[serde(default)]
    pub attempts: u32,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct Updated {
    pub from: String,
    pub to: String,
    pub notes: String,
}

/// Persistent updater state (`<data>/updates.json`).
#[derive(Debug, Clone, Serialize, Deserialize, Default)]
#[serde(default)]
pub struct Stored {
    pub prefs: Prefs,
    pub last_check: Option<u64>,
    pub last_success: Option<u64>,
    pub latest: Option<String>,
    pub latest_notes: Option<String>,
    pub staged: Option<Staged>,
    pub pending: Option<Pending>,
    pub history: Vec<HistoryEntry>,
    pub last_run_version: Option<String>,
    /// Shown once by the UI, then cleared.
    pub just_updated: Option<Updated>,
    /// Version whose installation failed repeatedly; automatic installs of it are paused.
    pub paused_version: Option<String>,
    /// "Later" was chosen for this version: no more pop-ups for it.
    pub dismissed: Option<String>,
    /// The last check or download error, for diagnostics; cleared by a successful step.
    pub last_error: Option<String>,
    /// A Beta user moved to Latest Release has not yet been told that alphas are now included.
    /// Until they answer, alphas are not offered (the old Beta behaviour continues).
    pub beta_notice: bool,
}

#[derive(Debug, Clone, Serialize, Default, PartialEq)]
#[serde(rename_all = "snake_case")]
pub enum Phase {
    #[default]
    Idle,
    Checking,
    UpToDate,
    Available,
    Downloading,
    Verifying,
    Ready,
    Installing,
    Error,
    Disabled,
}

/// Live status, emitted as `update-status`.
#[derive(Debug, Clone, Serialize, Default)]
pub struct Status {
    pub phase: Phase,
    pub version: Option<String>,
    pub notes: Option<String>,
    pub received: u64,
    pub total: Option<u64>,
    /// Unix milliseconds when the current phase began (for elapsed time and speed).
    pub since: u64,
    pub error: Option<String>,
    pub retry_at: Option<u64>,
    pub message: Option<String>,
}

/// Everything the Settings page shows.
#[derive(Debug, Clone, Serialize)]
pub struct Snapshot {
    pub current: String,
    pub platform: &'static str,
    pub arch: &'static str,
    pub kind: InstallKind,
    pub portable: bool,
    pub stored: Stored,
    pub status: Status,
    pub release_page: String,
}

pub struct Updates {
    app: AppHandle,
    kind: InstallKind,
    file: PathBuf,
    cache: PathBuf,
    stored: Mutex<Stored>,
    status: Mutex<Status>,
    busy: AtomicBool,
    wake: tokio::sync::Notify,
    quitting: AtomicBool,
}

pub fn now_s() -> u64 {
    SystemTime::now().duration_since(UNIX_EPOCH).map(|d| d.as_secs()).unwrap_or(0)
}
fn now_ms() -> u64 {
    SystemTime::now().duration_since(UNIX_EPOCH).map(|d| d.as_millis() as u64).unwrap_or(0)
}

/// Index of the newest of the offered versions (one per feed), by semantic version; the first
/// wins a tie. The updater only offers versions newer than this build (older ones only for an
/// explicit downgrade), so this never picks an older version.
pub fn newest<'a>(versions: impl IntoIterator<Item = &'a str>) -> Option<usize> {
    let mut best: Option<(usize, &str)> = None;
    for (i, v) in versions.into_iter().enumerate() {
        if Version::parse(v.trim_start_matches('v')).is_err() {
            continue;
        }
        if best.is_none_or(|(_, b)| newer(v, b)) {
            best = Some((i, v));
        }
    }
    best.map(|(i, _)| i)
}

/// `a` newer than `b` (semver, prereleases ordered below their release).
pub fn newer(a: &str, b: &str) -> bool {
    match (Version::parse(a.trim_start_matches('v')), Version::parse(b.trim_start_matches('v'))) {
        (Ok(a), Ok(b)) => a > b,
        _ => false,
    }
}

/// The feed URLs for a channel. Stable reads only the stable feed: never a pre-release. Latest
/// Release reads the alpha, beta and stable feeds and takes the newest version of all of them
/// (semantic version), so a newly promoted stable release is offered as soon as it is the newest.
/// `alphas: false` leaves the alpha feed out (a migrated Beta user who has not answered yet).
/// Each operating system has its own feed (`stable-windows.json`, `beta-linux.json`, ...), so a
/// release that only ships for some systems never reaches the others. Each feed always names the
/// newest release of its line, so no list of releases is ever paged through.
pub fn feeds(channel: Channel, alphas: bool) -> Vec<String> {
    feeds_for(channel, std::env::consts::OS, alphas)
}

fn feeds_for(channel: Channel, os: &str, alphas: bool) -> Vec<String> {
    let base = feed_base();
    match channel {
        Channel::Stable => vec![format!("{base}/stable-{os}.json")],
        Channel::Latest if !alphas => vec![format!("{base}/beta-{os}.json"), format!("{base}/stable-{os}.json")],
        Channel::Latest => vec![format!("{base}/alpha-{os}.json"), format!("{base}/beta-{os}.json"), format!("{base}/stable-{os}.json")],
    }
}

fn feed_base() -> String {
    #[cfg(feature = "update-test")]
    if let Ok(u) = std::env::var("PERIPHERAL_STUDIO_UPDATE_FEED") {
        return u.trim_end_matches('/').to_string();
    }
    format!("https://github.com/{REPO}/releases/download/{FEED_TAG}")
}

/// What to do at start-up with a record of an install in progress. Pure, for tests.
#[derive(Debug, PartialEq)]
pub enum StartVerdict {
    Nothing,
    /// The new version is starting; wait for the start-up check.
    Starting,
    /// The new version never finished starting too often.
    CrashLoop,
    /// The installer did not replace the old version.
    NotInstalled,
}

pub fn start_verdict(pending: Option<&Pending>, current: &str) -> StartVerdict {
    match pending {
        None => StartVerdict::Nothing,
        Some(p) if p.to == current && p.attempts >= MAX_START_ATTEMPTS => StartVerdict::CrashLoop,
        Some(p) if p.to == current => StartVerdict::Starting,
        Some(p) if !newer(current, &p.from) => StartVerdict::NotInstalled,
        // Some other version than expected is running (e.g. installed by hand): forget it.
        Some(_) => StartVerdict::Nothing,
    }
}

fn first_check() -> Duration {
    #[cfg(feature = "update-test")]
    if let Some(s) = std::env::var("PERIPHERAL_STUDIO_FIRST_CHECK_SECS").ok().and_then(|v| v.parse().ok()) {
        return Duration::from_secs(s);
    }
    FIRST_CHECK
}

/// Test builds only: install as soon as an update is ready (the end-to-end update test).
fn auto_install_for_test() -> bool {
    cfg!(feature = "update-test") && std::env::var_os("PERIPHERAL_STUDIO_E2E_AUTOINSTALL").is_some()
}

/// Deletes everything in the update cache except `keep` (the staged package) and the folders
/// that contain it. Pure file-system logic, for tests.
fn prune_cache(cache: &Path, keep: Option<&Path>) {
    let Ok(rd) = std::fs::read_dir(cache) else { return };
    for e in rd.flatten() {
        let p = e.path();
        if keep.is_some_and(|k| k == p) {
            continue;
        }
        if p.is_dir() {
            if keep.is_some_and(|k| k.starts_with(&p)) {
                prune_cache(&p, keep);
            } else {
                let _ = std::fs::remove_dir_all(&p);
            }
        } else {
            let _ = std::fs::remove_file(&p);
        }
    }
}

fn retry_delay(failures: u32) -> Duration {
    let d = RETRY_MIN.saturating_mul(1u32 << failures.min(10));
    d.min(RETRY_MAX)
}

fn friendly(e: &tauri_plugin_updater::Error) -> String {
    use tauri_plugin_updater::Error as E;
    match e {
        E::ReleaseNotFound => "No release has been published on this channel yet.".into(),
        E::Network(m) => format!("Could not reach GitHub ({m})."),
        E::Reqwest(r) if r.is_connect() || r.is_timeout() => "No connection to GitHub. Peripheral Studio will try again later.".into(),
        E::Minisign(_) | E::Base64(_) | E::SignatureUtf8(_) => "The download's signature is not valid. It was discarded and nothing was installed.".into(),
        E::MissingSignedVersion | E::SignedVersionMismatch { .. } => "The download is not signed for the announced version. It was discarded and nothing was installed.".into(),
        E::TargetNotFound(_) | E::TargetsNotFound(_) => "This release has no package for this system and installation type.".into(),
        other => other.to_string(),
    }
}

impl Updates {
    pub fn new(app: AppHandle) -> Arc<Self> {
        let kind = InstallKind::detect();
        let file = ps_profiles::paths::data_root().join("updates.json");
        let cache = ps_profiles::paths::cache_root().join("updates");
        let stored: Stored = std::fs::read(&file).ok().and_then(|b| load_stored(&b)).unwrap_or_default();
        let status = Status { phase: if kind == InstallKind::Development { Phase::Disabled } else { Phase::Idle }, since: now_ms(), ..Default::default() };
        Arc::new(Self {
            app,
            kind,
            file,
            cache,
            stored: Mutex::new(stored),
            status: Mutex::new(status),
            busy: AtomicBool::new(false),
            wake: tokio::sync::Notify::new(),
            quitting: AtomicBool::new(false),
        })
    }

    fn save(&self) {
        let Ok(s) = self.stored.lock() else { return };
        let Ok(body) = serde_json::to_vec_pretty(&*s) else { return };
        if let Some(dir) = self.file.parent() {
            let _ = std::fs::create_dir_all(dir);
        }
        let tmp = self.file.with_extension("json.tmp");
        if std::fs::write(&tmp, body).is_ok() {
            let _ = std::fs::rename(&tmp, &self.file);
        }
    }

    fn edit<T>(&self, f: impl FnOnce(&mut Stored) -> T) -> T {
        let r = { let mut s = self.stored.lock().expect("updates state"); f(&mut s) };
        self.save();
        r
    }

    fn set_status(&self, f: impl FnOnce(&mut Status)) {
        let (snap, phase_changed) = {
            let mut s = self.status.lock().expect("update status");
            let before = s.phase.clone();
            f(&mut s);
            (s.clone(), s.phase != before)
        };
        let _ = self.app.emit("update-status", snap);
        if phase_changed {
            // The tray offers "Restart to update" once a package is ready.
            crate::shell::refresh_tray(&self.app);
        }
    }

    /// Whether this copy checks for updates at all (not in development builds).
    pub fn checks_enabled(&self) -> bool {
        self.kind != InstallKind::Development
    }

    fn phase(&self, phase: Phase, version: Option<String>) {
        self.set_status(|s| {
            *s = Status { phase, version, since: now_ms(), ..Default::default() };
        });
    }

    pub fn snapshot(&self) -> Snapshot {
        let stored = self.stored.lock().map(|s| s.clone()).unwrap_or_default();
        let status = self.status.lock().map(|s| s.clone()).unwrap_or_default();
        Snapshot {
            current: VERSION.into(),
            platform: std::env::consts::OS,
            arch: std::env::consts::ARCH,
            kind: self.kind,
            portable: self.kind == InstallKind::Portable,
            stored,
            status,
            release_page: format!("https://github.com/{REPO}/releases"),
        }
    }

    // ---- start-up ----------------------------------------------------------------------------

    /// Runs once at start-up, before the UI asks for anything.
    pub fn on_start(&self) {
        let verdict = { let s = self.stored.lock().expect("updates state"); start_verdict(s.pending.as_ref(), VERSION) };
        match verdict {
            StartVerdict::Nothing => self.edit(|s| s.pending = None),
            StartVerdict::Starting => self.edit(|s| {
                if let Some(p) = s.pending.as_mut() {
                    p.attempts += 1;
                }
            }),
            StartVerdict::CrashLoop => self.edit(|s| {
                let p = s.pending.take().expect("pending");
                push_history(s, HistoryEntry { from: p.from, to: p.to.clone(), at: now_s(), outcome: "failed".into(), detail: format!("Version {} did not finish starting {MAX_START_ATTEMPTS} times. Automatic installs are paused; reinstall a working version from the Releases page if needed.", p.to) });
                s.paused_version = Some(p.to);
            }),
            StartVerdict::NotInstalled => self.edit(|s| {
                let p = s.pending.take().expect("pending");
                push_history(s, HistoryEntry { from: p.from, to: p.to, at: now_s(), outcome: "failed".into(), detail: "The installer did not finish. This version kept running unchanged; the update will be offered again.".into() });
            }),
        }
        self.cleanup();
    }

    /// The UI finished starting (devices listed, settings loaded). Confirms a pending update and
    /// returns the one-time "updated" notice, if any.
    pub fn startup_ok(&self) -> Option<Updated> {
        let out = self.edit(|s| {
            if let Some(p) = s.pending.take_if(|p| p.to == VERSION) {
                push_history(s, HistoryEntry { from: p.from.clone(), to: p.to.clone(), at: now_s(), outcome: "installed".into(), detail: String::new() });
                s.just_updated = Some(Updated { from: p.from, to: p.to, notes: p.notes });
                s.paused_version = None;
            } else if let Some(prev) = s.last_run_version.clone().filter(|v| newer(VERSION, v)) {
                // Updated outside the app (installer run by hand, package manager).
                // An unread notice about an older version is replaced; it still starts from there.
                if s.just_updated.as_ref().is_none_or(|u| u.to != VERSION) {
                    let from = s.just_updated.take().map_or(prev, |u| u.from);
                    s.just_updated = Some(Updated { from, to: VERSION.into(), notes: crate::changelog::section(VERSION).unwrap_or_default() });
                }
            }
            if s.staged.as_ref().is_some_and(|st| !st.usable()) {
                s.staged = None;
            }
            // A beta or alpha installed from GitHub by hand (a new version on its first start)
            // keeps receiving pre-releases: without this, an alpha installed over a Stable copy
            // would never be offered the next alpha. A later switch to Stable is kept, because it
            // happens while the version stays the same.
            if s.last_run_version.as_deref() != Some(VERSION) && track_of(VERSION) != Track::Stable && s.prefs.channel == Channel::Stable {
                log::info!("updates: {VERSION} is a {:?} build: release channel Stable → Latest Release", track_of(VERSION));
                s.prefs.channel = Channel::Latest;
            }
            s.last_run_version = Some(VERSION.into());
            if self.kind == InstallKind::Development { None } else { s.just_updated.clone() }
        });
        self.cleanup();
        out
    }

    pub fn ack_updated(&self) {
        self.edit(|s| s.just_updated = None);
    }

    /// Deletes cached packages that are installed already or no longer staged.
    fn cleanup(&self) {
        let keep = self.stored.lock().ok().and_then(|s| s.staged.clone()).filter(Staged::usable).map(|st| PathBuf::from(st.file));
        prune_cache(&self.cache, keep.as_deref());
    }

    /// Restores a verified staged package after a restart, or discards a corrupt one.
    async fn restore_staged(&self) -> Option<Update> {
        let st = self.stored.lock().ok()?.staged.clone()?;
        if !st.usable() {
            self.edit(|s| s.staged = None);
            return None;
        }
        let updater = self.builder(st.downgrade).build().ok()?;
        let update = updater.restore_update(st.raw.clone()).ok().flatten();
        let ok = match (&update, std::fs::read(&st.file)) {
            (Some(u), Ok(bytes)) => u.verify(&bytes).is_ok(),
            _ => false,
        };
        if !ok {
            log::warn!("staged update {} failed verification; discarding", st.version);
            let _ = std::fs::remove_file(&st.file);
            self.edit(|s| s.staged = None);
            return None;
        }
        update
    }

    // ---- the background loop -----------------------------------------------------------------

    pub fn start(self: &Arc<Self>) {
        if self.kind == InstallKind::Development {
            return;
        }
        let me = self.clone();
        tauri::async_runtime::spawn(async move {
            if me.restore_staged().await.is_some() {
                let st = me.stored.lock().ok().and_then(|s| s.staged.clone());
                if let Some(st) = st {
                    me.set_status(|s| *s = Status { phase: Phase::Ready, version: Some(st.version), notes: Some(st.notes), since: now_ms(), ..Default::default() });
                }
            }
            let _ = tokio::time::timeout(first_check(), me.wake.notified()).await;
            let mut failures = 0u32;
            loop {
                let auto = me.stored.lock().map(|s| s.prefs.auto_check).unwrap_or(true);
                let wait = if auto {
                    match me.check(false).await {
                        Ok(()) => {
                            failures = 0;
                            INTERVAL
                        }
                        Err(retry) if retry => {
                            failures += 1;
                            retry_delay(failures - 1)
                        }
                        Err(_) => INTERVAL,
                    }
                } else {
                    INTERVAL
                };
                if wait != INTERVAL {
                    let at = now_ms() + wait.as_millis() as u64;
                    me.set_status(|s| s.retry_at = Some(at));
                }
                // A manual check, a setting change or a lost connection coming back wakes the loop early.
                let _ = tokio::time::timeout(wait, me.wake.notified()).await;
            }
        });
    }

    /// Wakes the background loop (used after preference changes).
    pub fn poke(&self) {
        self.wake.notify_one();
    }

    /// Checks the feed. `Err(true)` = temporary failure worth retrying soon.
    pub async fn check(&self, manual: bool) -> Result<(), bool> {
        if self.kind == InstallKind::Development {
            return Ok(());
        }
        if self.busy.swap(true, Ordering::SeqCst) {
            return Ok(()); // a check or download is already running
        }
        let r = self.check_inner(manual).await;
        self.busy.store(false, Ordering::SeqCst);
        r
    }

    /// The updater; `downgrade` accepts only versions older than this build (an explicit
    /// "install the latest Stable version" after leaving Latest Release). Signatures and the
    /// signed version are checked either way.
    fn builder(&self, downgrade: bool) -> tauri_plugin_updater::UpdaterBuilder {
        let b = self.app.updater_builder();
        if downgrade { b.version_comparator(|current, release| release.version < current) } else { b }
    }

    /// The newest version offered by `urls` (each feed names one release).
    async fn fetch(&self, urls: Vec<String>, downgrade: bool) -> Result<Option<Update>, tauri_plugin_updater::Error> {
        let mut offers: Vec<Update> = Vec::new();
        let mut last_err = None;
        let mut any_ok = false;
        for url in urls {
            let url = url.parse().map_err(|_| tauri_plugin_updater::Error::ReleaseNotFound)?;
            let updater = self.builder(downgrade).endpoints(vec![url])?.timeout(Duration::from_secs(30)).build()?;
            match updater.check().await {
                Ok(Some(u)) => {
                    any_ok = true;
                    offers.push(u);
                }
                Ok(None) => any_ok = true,
                Err(e) => last_err = Some(e),
            }
        }
        match (any_ok, last_err) {
            (false, Some(e)) => Err(e),
            _ => Ok(newest(offers.iter().map(|u| u.version.as_str())).map(|i| offers.swap_remove(i))),
        }
    }

    async fn check_inner(&self, manual: bool) -> Result<(), bool> {
        let (channel, alphas) = self.stored.lock().map(|s| (s.prefs.channel, !s.beta_notice)).unwrap_or_default();
        self.phase(Phase::Checking, None);
        self.edit(|s| s.last_check = Some(now_s()));
        let update = match self.fetch(feeds(channel, alphas), false).await {
            Ok(u) => u,
            Err(tauri_plugin_updater::Error::ReleaseNotFound) => {
                self.edit(|s| s.last_success = Some(now_s()));
                self.set_status(|s| *s = Status { phase: Phase::UpToDate, message: Some("No release has been published on this channel yet.".into()), since: now_ms(), ..Default::default() });
                return Ok(());
            }
            Err(e) => {
                let msg = friendly(&e);
                log::warn!("update check failed: {e}");
                self.edit(|s| s.last_error = Some(format!("check: {e}")));
                self.set_status(|s| *s = Status { phase: Phase::Error, error: Some(msg), since: now_ms(), ..Default::default() });
                return Err(true);
            }
        };
        self.edit(|s| {
            s.last_success = Some(now_s());
            s.last_error = None;
        });
        let Some(update) = update else {
            self.edit(|s| {
                s.latest = Some(VERSION.into());
                s.latest_notes = None;
            });
            self.phase(Phase::UpToDate, None);
            return Ok(());
        };
        let notes = update.body.clone().unwrap_or_default();
        self.edit(|s| {
            s.latest = Some(update.version.clone());
            s.latest_notes = Some(notes.clone());
        });
        // Already downloaded and still valid?
        let staged = self.stored.lock().ok().and_then(|s| s.staged.clone());
        if let Some(st) = staged.filter(|st| st.version == update.version && !st.downgrade) {
            if std::fs::read(&st.file).ok().is_some_and(|b| update.verify(&b).is_ok()) {
                self.set_status(|s| *s = Status { phase: Phase::Ready, version: Some(st.version), notes: Some(notes), since: now_ms(), ..Default::default() });
                return Ok(());
            }
        }
        let (auto_dl, paused) = self.stored.lock().map(|s| (s.prefs.auto_download, s.paused_version.clone())).unwrap_or((true, None));
        let paused = paused.as_deref() == Some(update.version.as_str());
        self.set_status(|s| *s = Status { phase: Phase::Available, version: Some(update.version.clone()), notes: Some(notes.clone()), since: now_ms(), ..Default::default() });
        if self.kind.self_installs() && (manual || (auto_dl && !paused)) {
            return self.download(update, notes, false).await;
        }
        Ok(())
    }

    /// Downloads and verifies `update` and keeps it in the cache.
    async fn download(&self, update: Update, notes: String, downgrade: bool) -> Result<(), bool> {
        let version = update.version.clone();
        self.set_status(|s| *s = Status { phase: Phase::Downloading, version: Some(version.clone()), notes: Some(notes.clone()), since: now_ms(), ..Default::default() });
        let mut received = 0u64;
        let mut last_emit = 0u64;
        let bytes = update
            .download(
                |n, total| {
                    received += n as u64;
                    let t = now_ms();
                    if t - last_emit >= 250 || total.is_some_and(|tt| received >= tt) {
                        last_emit = t;
                        self.set_status(|s| {
                            s.received = received;
                            s.total = total;
                        });
                    }
                },
                || {
                    self.set_status(|s| {
                        s.phase = Phase::Verifying;
                        s.since = now_ms();
                    })
                },
            )
            .await;
        let bytes = match bytes {
            Ok(b) => b,
            Err(e) => {
                let msg = friendly(&e);
                log::warn!("update download failed: {e}");
                self.edit(|s| s.last_error = Some(format!("download {version}: {e}")));
                let retry = !matches!(e, tauri_plugin_updater::Error::Minisign(_) | tauri_plugin_updater::Error::SignedVersionMismatch { .. } | tauri_plugin_updater::Error::MissingSignedVersion);
                self.set_status(|s| *s = Status { phase: Phase::Error, version: Some(version.clone()), error: Some(msg), since: now_ms(), ..Default::default() });
                return Err(retry);
            }
        };
        // Verified by `download`. Store it atomically; a full disk leaves the old state intact.
        let dir = self.cache.join(&version);
        let name = update.download_url.path_segments().and_then(|mut s| s.next_back()).filter(|n| !n.is_empty()).unwrap_or("package").to_string();
        let file = dir.join(&name);
        let tmp = dir.join(format!("{name}.part"));
        let write = std::fs::create_dir_all(&dir).and_then(|_| std::fs::write(&tmp, &bytes)).and_then(|_| std::fs::rename(&tmp, &file));
        if let Err(e) = write {
            let _ = std::fs::remove_file(&tmp);
            let msg = if e.kind() == std::io::ErrorKind::StorageFull {
                format!("Not enough disk space to keep the update ({:.1} MB needed). Free some space; nothing was changed.", bytes.len() as f64 / 1e6)
            } else {
                format!("Could not save the update: {e}")
            };
            self.edit(|s| s.last_error = Some(msg.clone()));
            self.set_status(|s| *s = Status { phase: Phase::Error, version: Some(version.clone()), error: Some(msg), since: now_ms(), ..Default::default() });
            return Err(true);
        }
        let size = bytes.len() as u64;
        self.edit(|s| {
            s.staged = Some(Staged { version: version.clone(), file: file.to_string_lossy().into_owned(), raw: update.raw_json.clone(), notes: notes.clone(), size, downgrade });
        });
        self.cleanup();
        self.set_status(|s| *s = Status { phase: Phase::Ready, version: Some(version), notes: Some(notes), received: size, total: Some(size), since: now_ms(), ..Default::default() });
        if auto_install_for_test() && !downgrade {
            if let Err(e) = self.install(true).await {
                log::error!("test auto-install failed: {e}");
            }
        }
        Ok(())
    }

    // ---- user actions ------------------------------------------------------------------------

    pub fn set_prefs(&self, p: Prefs) {
        let channel_changed = self.edit(|s| {
            let changed = s.prefs.channel != p.channel;
            s.prefs = p;
            if changed {
                // Choosing a channel answers the "now also alphas" question.
                s.beta_notice = false;
                // A package from the other channel is no longer what the user asked for.
                s.staged = None;
                s.dismissed = None;
            }
            changed
        });
        if channel_changed {
            self.cleanup();
            self.phase(Phase::Idle, None);
        }
        self.poke();
    }

    pub fn dismiss(&self) {
        let v = self.status.lock().ok().and_then(|s| s.version.clone());
        self.edit(|s| s.dismissed = v);
    }

    /// Mark that the next exit comes from the tray's Quit.
    pub fn quitting(&self) {
        self.quitting.store(true, Ordering::SeqCst);
    }

    /// Installs the staged update. `restart`: relaunch afterwards (Restart now); otherwise the
    /// app is exiting anyway (Quit after Later). On Windows this does not return on success.
    pub async fn install(&self, restart: bool) -> Result<(), String> {
        if !self.kind.self_installs() {
            return Err("This copy cannot update itself. Download the new version from the Releases page.".into());
        }
        let Some(update) = self.restore_staged().await else {
            return Err("The downloaded update is missing or damaged. It will be downloaded again.".into());
        };
        let st = self.stored.lock().ok().and_then(|s| s.staged.clone()).ok_or("No update is ready.")?;
        let bytes = std::fs::read(&st.file).map_err(|e| e.to_string())?;
        self.set_status(|s| *s = Status { phase: Phase::Installing, version: Some(st.version.clone()), since: now_ms(), ..Default::default() });

        // Back up settings and profiles before anything changes.
        let root = ps_profiles::paths::data_root();
        if root.is_dir() {
            ps_profiles::schema::backup(&root, &format!("pre-update-{VERSION}"), 3).map_err(|e| format!("Could not back up your settings first, so nothing was installed: {e}"))?;
        }
        self.edit(|s| s.pending = Some(Pending { from: VERSION.into(), to: st.version.clone(), notes: st.notes.clone(), attempts: 0 }));

        let app = self.app.clone();
        let release = move || {
            // Settings and profiles are saved as they change; this releases the hardware cleanly
            // so the keyboard returns to its own effect while the files are replaced.
            if let Some(svc) = app.try_state::<Arc<Lighting>>() {
                svc.stop_all();
            }
        };
        let result = if cfg!(windows) {
            let updater = self
                .builder(st.downgrade)
                .on_before_exit(release)
                .build()
                .map_err(|e| e.to_string())?;
            let u = updater.restore_update(st.raw.clone()).map_err(|e| e.to_string())?.ok_or(if st.downgrade { "That stable version is no longer older than this one." } else { "The update is no longer newer than this version." })?;
            // Passive NSIS install; it relaunches the app when `restart`.
            u.restart_after_install(restart).install(&bytes)
        } else {
            update.install(&bytes).inspect(|_| release())
        };
        match result {
            Ok(()) => {
                if restart {
                    self.app.restart();
                }
                Ok(())
            }
            Err(e) => {
                let msg = friendly(&e);
                self.edit(|s| {
                    s.pending = None;
                    push_history(s, HistoryEntry { from: VERSION.into(), to: st.version.clone(), at: now_s(), outcome: "failed".into(), detail: msg.clone() });
                });
                self.set_status(|s| *s = Status { phase: Phase::Error, version: Some(st.version.clone()), error: Some(msg.clone()), since: now_ms(), ..Default::default() });
                Err(msg)
            }
        }
    }

    /// The latest Stable version, when it is older than this build (a pre-release that has moved
    /// ahead of Stable). `None` when Stable is not older or cannot be reached.
    pub async fn stable_offer(&self) -> Result<Option<String>, String> {
        if !self.checks_enabled() || track_of(VERSION) == Track::Stable {
            return Ok(None);
        }
        match self.fetch(feeds(Channel::Stable, false), true).await {
            Ok(u) => Ok(u.map(|u| u.version)),
            Err(tauri_plugin_updater::Error::ReleaseNotFound) => Ok(None),
            Err(e) => Err(friendly(&e)),
        }
    }

    /// Installs the latest Stable version although it is older than this build: only after
    /// the user chose Stable and confirmed it. Downloads, verifies (signature and signed
    /// version), backs up the settings and restarts into it, like any update.
    pub async fn install_stable(&self) -> Result<(), String> {
        if !self.kind.self_installs() {
            return Err("This copy cannot install other versions itself. Download the Stable version from the Releases page.".into());
        }
        if self.stored.lock().map(|s| s.prefs.channel != Channel::Stable).unwrap_or(true) {
            return Err("Choose the Stable channel first.".into());
        }
        if self.busy.swap(true, Ordering::SeqCst) {
            return Err("An update check or download is already running. Try again in a moment.".into());
        }
        let found = self.fetch(feeds(Channel::Stable, false), true).await;
        let r = match found {
            Ok(Some(update)) => {
                let notes = update.body.clone().unwrap_or_default();
                self.download(update, notes, true).await.map_err(|_| self.status.lock().ok().and_then(|s| s.error.clone()).unwrap_or_else(|| "The download failed.".into()))
            }
            Ok(None) | Err(tauri_plugin_updater::Error::ReleaseNotFound) => Err("There is no stable version older than this one to install.".into()),
            Err(e) => Err(friendly(&e)),
        };
        self.busy.store(false, Ordering::SeqCst);
        r?;
        let r = self.install(true).await;
        if r.is_err() {
            // Never leave an older version waiting to be installed by itself later.
            self.edit(|s| s.staged = s.staged.take().filter(|st| !st.downgrade));
            self.cleanup();
        }
        r
    }

    /// The migrated Beta user's answer: keep Latest Release (alphas included from now on) or
    /// go back to Stable releases only.
    pub fn answer_beta_notice(&self, stable: bool) {
        self.edit(|s| {
            s.beta_notice = false;
            if stable {
                s.prefs.channel = Channel::Stable;
            }
        });
        self.poke();
    }

    /// Called on exit: finishes a staged update after Later, when the user quit from the tray.
    pub fn on_exit(&self) {
        if !self.quitting.load(Ordering::SeqCst) || !self.kind.silent_install() {
            return;
        }
        let ready = self.stored.lock().map(|s| s.prefs.install_on_quit && s.staged.as_ref().is_some_and(|st| newer(&st.version, VERSION)) && s.paused_version.as_deref() != s.staged.as_ref().map(|x| x.version.as_str())).unwrap_or(false);
        if ready {
            let _ = tauri::async_runtime::block_on(self.install(false));
        }
    }
}

fn push_history(s: &mut Stored, e: HistoryEntry) {
    s.history.insert(0, e);
    s.history.truncate(HISTORY);
}

// ---- commands ------------------------------------------------------------------------------

type U<'a> = tauri::State<'a, Arc<Updates>>;

#[tauri::command]
pub fn update_state(u: U<'_>) -> Snapshot {
    u.snapshot()
}

#[tauri::command]
pub async fn update_check(u: U<'_>) -> Result<Snapshot, String> {
    let u = u.inner().clone();
    let _ = u.check(true).await;
    Ok(u.snapshot())
}

#[tauri::command]
pub fn update_set_prefs(u: U<'_>, prefs: Prefs) -> Snapshot {
    u.set_prefs(prefs);
    u.snapshot()
}

#[tauri::command]
pub async fn update_restart(u: U<'_>) -> Result<(), String> {
    let u = u.inner().clone();
    u.install(true).await
}

#[tauri::command]
pub async fn update_stable_offer(u: U<'_>) -> Result<Option<String>, String> {
    let u = u.inner().clone();
    u.stable_offer().await
}

#[tauri::command]
pub async fn update_install_stable(u: U<'_>) -> Result<(), String> {
    let u = u.inner().clone();
    u.install_stable().await
}

#[tauri::command]
pub fn update_beta_notice(u: U<'_>, stable: bool) -> Snapshot {
    u.answer_beta_notice(stable);
    u.snapshot()
}

#[tauri::command]
pub fn update_later(u: U<'_>) {
    u.dismiss();
}

#[tauri::command]
pub fn update_startup_ok(u: U<'_>) -> Option<Updated> {
    u.startup_ok()
}

#[tauri::command]
pub fn update_ack(u: U<'_>) {
    u.ack_updated();
}

#[tauri::command]
pub fn changelog_text() -> &'static str {
    crate::changelog::TEXT
}

#[cfg(test)]
mod tests {
    use super::*;

    fn pending(from: &str, to: &str, attempts: u32) -> Pending {
        Pending { from: from.into(), to: to.into(), notes: String::new(), attempts }
    }

    #[test]
    fn versions_compare_as_semver() {
        assert!(newer("1.2.0", "1.1.9"));
        assert!(newer("1.10.0", "1.9.0"));
        assert!(newer("1.2.0", "1.2.0-beta.1"), "a release is newer than its beta");
        assert!(newer("1.2.0-beta.2", "1.2.0-beta.1"));
        assert!(!newer("1.1.0", "1.2.0-beta.1"), "stable 1.1 is not an update for 1.2 beta: no downgrade");
        assert!(!newer("1.2.0", "1.2.0"));
        assert!(!newer("garbage", "1.0.0"), "unparsable versions are never installed");
        assert!(newer("v2.0.0", "1.9.9"));
    }

    #[test]
    fn channels_never_mix_unless_chosen() {
        let s = feeds_for(Channel::Stable, "windows", true);
        assert_eq!(s.len(), 1, "stable users read only the stable feed");
        assert!(s[0].ends_with("/stable-windows.json") && s[0].starts_with("https://github.com/"));
        assert!(feeds(Channel::Stable, true)[0].ends_with(&format!("-{}.json", std::env::consts::OS)));
        let a = feeds_for(Channel::Latest, "windows", true);
        for f in ["alpha-windows.json", "beta-windows.json", "stable-windows.json"] {
            assert!(a.iter().any(|u| u.ends_with(f)), "Latest Release reads {f}");
        }
        let b = feeds_for(Channel::Latest, "linux", false);
        assert!(b.iter().any(|u| u.ends_with("/beta-linux.json")) && b.iter().any(|u| u.ends_with("/stable-linux.json")));
        assert!(!b.iter().any(|u| u.contains("alpha-")), "a migrated Beta user who has not answered is not offered an alpha");
        assert_eq!(track_of("0.3.0"), Track::Stable);
        assert_eq!(track_of("0.3.0-beta.2"), Track::Beta);
        assert_eq!(track_of("0.3.0-rc.1"), Track::Beta);
        assert_eq!(track_of("0.4.0-alpha.1"), Track::Alpha);
        assert!(newer("0.4.0-alpha.1", "0.3.0-beta.1"), "an alpha of the next version is newer than the current beta");
        assert!(newer("0.3.0-beta.1", "0.3.0-alpha.9"), "beta after alpha of the same version");
        assert!(newer("0.3.0-alpha.10", "0.3.0-alpha.9"), "numeric, not alphabetical");
        assert!(!newer("0.3.0-beta.2", "0.4.0-alpha.1"), "a later beta of an older version is no update for an alpha");
    }

    /// The example from the request: what each choice receives, and promotions later on.
    #[test]
    fn latest_release_takes_the_newest_of_all_lines() {
        // Offers in feed order: alpha, beta, stable.
        fn pick<'a>(offers: &[&'a str]) -> Option<&'a str> {
            newest(offers.iter().copied()).map(|i| offers[i])
        }
        assert_eq!(pick(&["0.4.0-alpha.5", "0.3.0-beta.1", "0.2.1"]), Some("0.4.0-alpha.5"));
        // 0.4.0 stable is published: newer than its own alphas.
        assert_eq!(pick(&["0.4.0-alpha.5", "0.3.0-beta.1", "0.4.0"]), Some("0.4.0"));
        // Then 0.5.0-alpha.1.
        assert_eq!(pick(&["0.5.0-alpha.1", "0.3.0-beta.1", "0.4.0"]), Some("0.5.0-alpha.1"));
        // A beta overtakes an older alpha line.
        assert_eq!(pick(&["0.4.0-alpha.5", "0.5.0-beta.1", "0.4.0"]), Some("0.5.0-beta.1"));
        // Numeric pre-release order, not text order.
        assert_eq!(pick(&["0.4.0-alpha.10", "0.4.0-alpha.9"]), Some("0.4.0-alpha.10"));
        // Unreadable versions are ignored; nothing offered, nothing picked.
        assert_eq!(pick(&["garbage", "0.2.1"]), Some("0.2.1"));
        assert_eq!(pick(&[]), None);
        // Stable reads only the stable feed: 0.2.1, whatever the pre-releases are.
        assert_eq!(feeds_for(Channel::Stable, "windows", true).len(), 1);
        // Never older: an offer is only made when newer than the running build.
        assert!(!newer("0.2.1", "0.4.0-alpha.5") && !newer("0.4.0-alpha.5", "0.4.0"));
    }

    #[test]
    fn three_channel_preferences_migrate() {
        let read = |j: &str| load_stored(j.as_bytes()).unwrap();
        let s = read(r#"{"prefs":{"channel":"stable"},"history":[{"from":"0.1.0","to":"0.2.0","at":1,"outcome":"installed"}]}"#);
        assert_eq!(s.prefs.channel, Channel::Stable);
        assert!(!s.beta_notice && s.history.len() == 1, "nothing else changes");
        let b = read(r#"{"prefs":{"channel":"beta","auto_download":false}}"#);
        assert_eq!(b.prefs.channel, Channel::Latest);
        assert!(b.beta_notice, "Beta users are told that alphas are now included");
        assert!(!b.prefs.auto_download, "other preferences are kept");
        let a = read(r#"{"prefs":{"channel":"alpha"}}"#);
        assert_eq!(a.prefs.channel, Channel::Latest);
        assert!(!a.beta_notice, "Alpha users already received alphas");
        // Written back as "latest", and read again without a second notice.
        let again = read(&serde_json::to_string(&Stored { beta_notice: false, ..b }).unwrap());
        assert_eq!(again.prefs.channel, Channel::Latest);
        assert!(!again.beta_notice);
        assert_eq!(serde_json::to_value(Channel::Latest).unwrap(), "latest");
        // Garbage is ignored rather than trusted.
        assert!(load_stored(b"not json").is_none());
    }

    #[test]
    fn staged_downgrades_are_kept_only_when_asked_for() {
        let st = |v: &str, downgrade: bool| Staged { version: v.into(), file: String::new(), raw: serde_json::Value::Null, notes: String::new(), size: 0, downgrade };
        assert!(st("999.0.0", false).usable(), "a newer version is kept");
        assert!(!st("0.0.1", false).usable(), "an older version is never kept by itself");
        assert!(st("0.0.1", true).usable(), "an older version the user chose is kept");
        assert!(!st(VERSION, true).usable(), "the running version is never a downgrade");
        assert!(!st("999.0.0", true).usable(), "a 'downgrade' that is newer is invalid");
    }

    #[test]
    fn start_up_verdicts() {
        assert_eq!(start_verdict(None, "1.1.0"), StartVerdict::Nothing);
        assert_eq!(start_verdict(Some(&pending("1.0.0", "1.1.0", 0)), "1.1.0"), StartVerdict::Starting);
        assert_eq!(start_verdict(Some(&pending("1.0.0", "1.1.0", 3)), "1.1.0"), StartVerdict::CrashLoop);
        assert_eq!(start_verdict(Some(&pending("1.0.0", "1.1.0", 0)), "1.0.0"), StartVerdict::NotInstalled);
        assert_eq!(start_verdict(Some(&pending("1.0.0", "1.1.0", 0)), "1.2.0"), StartVerdict::Nothing);
    }

    #[test]
    fn retries_back_off_and_are_capped() {
        assert_eq!(retry_delay(0), Duration::from_secs(60));
        assert_eq!(retry_delay(1), Duration::from_secs(120));
        assert_eq!(retry_delay(3), Duration::from_secs(480));
        assert_eq!(retry_delay(30), RETRY_MAX);
    }

    #[test]
    fn stored_state_reads_older_files_with_defaults() {
        let s: Stored = serde_json::from_str(r#"{"prefs":{"channel":"beta"}}"#).unwrap();
        assert_eq!(s.prefs.channel, Channel::Latest);
        assert!(s.prefs.auto_check && s.prefs.auto_download && s.prefs.install_on_quit);
        let empty: Stored = serde_json::from_str("{}").unwrap();
        assert_eq!(empty.prefs.channel, Channel::Stable, "stable is the default channel");
    }

    #[test]
    fn install_kinds() {
        assert!(InstallKind::Installer.self_installs() && InstallKind::Installer.silent_install());
        assert!(InstallKind::Appimage.silent_install());
        assert!(InstallKind::Macapp.self_installs() && InstallKind::Macapp.silent_install());
        assert!(InstallKind::Deb.self_installs() && !InstallKind::Deb.silent_install(), "deb asks the system for permission");
        assert!(!InstallKind::Portable.self_installs(), "portable copies are never modified");
        assert!(!InstallKind::Development.self_installs());
    }

    #[test]
    fn cache_cleanup_keeps_the_staged_package() {
        // Regression: the staged package lives in <cache>/<version>/, and cleanup used to delete
        // that whole folder right after staging, so every update failed at install time.
        let cache = std::env::temp_dir().join(format!("ps-upd-cache-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&cache);
        let staged = cache.join("0.0.2").join("PeripheralStudio-Setup-x64.exe");
        std::fs::create_dir_all(staged.parent().unwrap()).unwrap();
        std::fs::write(&staged, b"pkg").unwrap();
        std::fs::write(cache.join("0.0.2").join("old.part"), b"x").unwrap();
        std::fs::create_dir_all(cache.join("0.0.1")).unwrap();
        std::fs::write(cache.join("0.0.1").join("pkg.exe"), b"x").unwrap();
        std::fs::write(cache.join("stray.tmp"), b"x").unwrap();

        prune_cache(&cache, Some(&staged));
        assert!(staged.exists(), "staged package must survive");
        assert!(!cache.join("0.0.2").join("old.part").exists());
        assert!(!cache.join("0.0.1").exists());
        assert!(!cache.join("stray.tmp").exists());

        prune_cache(&cache, None);
        assert!(std::fs::read_dir(&cache).unwrap().next().is_none(), "nothing staged: cache emptied");
        let _ = std::fs::remove_dir_all(&cache);
    }
}
