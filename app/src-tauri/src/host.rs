//! What the lighting service needs from the outside: opening devices, telling the window, where
//! files live. The app uses [`Host::real`]; tests use simulated devices (`lighting_tests.rs`), so
//! the code that sends frames is the same in both.

use std::path::PathBuf;

use asus_tuf_a14::acpi::Acpi;
use aula_f75::device::FeatureIo;
use aula_f75::F75;
use ps_core::{Collection, DeviceInfo, Result};
use ps_drivers::{LightingDriver, Options};
use tauri::{AppHandle, Emitter};

use crate::lighting::{FramePayload, OutputStatus};

/// An open F75 behind any transport.
pub type AnyF75 = F75<Box<dyn FeatureIo>>;

pub enum Event {
    Status(OutputStatus),
    Frame(FramePayload),
}

type Fun<A, R> = Box<dyn Fn(A) -> R + Send + Sync>;

pub struct Host {
    pub emit: Fun<Event, ()>,
    /// Opens the wired F75 after its identity check.
    pub f75: Box<dyn Fn(&DeviceInfo) -> Result<AnyF75> + Send + Sync>,
    /// Opens a device that takes streamed frames.
    pub frames: Box<dyn Fn(&DeviceInfo, &Options) -> Result<Box<dyn LightingDriver>> + Send + Sync>,
    /// Opens the ASUS laptop backlight.
    pub asus: Box<dyn Fn() -> Result<Box<dyn Acpi>> + Send + Sync>,
    /// Whether a device gets its profile back as soon as it appears.
    pub auto_restore: Box<dyn Fn() -> bool + Send + Sync>,
    /// Settings and backups.
    pub root: PathBuf,
    pub profiles: PathBuf,
}

/// The collections of this device and no other.
fn collections(d: &DeviceInfo) -> Result<Vec<Collection>> {
    Ok(ps_hid::snapshot()?.into_iter().filter(|c| c.physical_id == d.id).collect())
}

impl Host {
    pub fn real(app: AppHandle) -> Self {
        Self {
            emit: Box::new(move |e| {
                let _ = match e {
                    Event::Status(s) => app.emit("output-status", s),
                    Event::Frame(f) => app.emit("rgb-frame", f),
                };
            }),
            f75: Box::new(|d| aula_f75::open_wired_boxed(&collections(d)?)),
            frames: Box::new(|d, o| ps_drivers::open(d, &collections(d)?, o)),
            asus: Box::new(|| Ok(Box::new(asus_tuf_a14::acpi::SystemAcpi::open()?))),
            auto_restore: Box::new(crate::shell::auto_restore),
            root: ps_profiles::paths::data_root(),
            profiles: ps_profiles::ProfileStore::default_root(),
        }
    }
}
