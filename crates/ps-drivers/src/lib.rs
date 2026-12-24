//! One interface for every device that shows streamed frames.
//!
//! The output engine knows only [`LightingDriver`]. Drivers written before this layer (Razer,
//! AULA, Bloody) keep their own crates and are wrapped in [`existing`]; newer protocols are in
//! [`direct`]. Keyboards with firmware effects (AULA F75) and the ASUS laptop backlight are not
//! frame devices and keep their own paths in the app.

pub mod adapter;
pub mod direct;
pub mod existing;
pub mod lamparray;
pub mod laptop;
pub mod receivers;

use ps_core::{Collection, DeviceInfo, Result};

/// What became of one frame. `Unchanged` and `TooSoon` must stay apart: an unchanged frame is
/// done, a frame that came too soon still has to be sent.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FrameResult {
    Sent,
    Unchanged,
    TooSoon,
}

/// Choices the owner made that a driver needs.
#[derive(Debug, Clone, Copy, Default)]
pub struct Options {
    /// Razer Naga Pro: whether the fitted side plate has lights.
    pub naga_side_lit: bool,
    /// Local time as the AULA SONiX start report wants it.
    pub clock: Option<aula_sonix::protocol::Clock>,
}

pub trait LightingDriver: Send {
    /// Shows a frame: the colour of each LED slot of the device's drawing.
    fn frame(&mut self, colours: &[[u8; 3]]) -> Result<FrameResult>;
    /// Status text while frames reach the device.
    fn live_message(&self) -> &'static str;
    /// Follows a changed choice without reopening the device.
    fn set_options(&mut self, _o: &Options) {}
    /// Gives the lighting back to the device, where the protocol has a command for that.
    fn release(&mut self) -> Result<()> {
        Ok(())
    }
}

/// Whether [`open`] has a driver for this adapter or definition id.
pub fn is_frame_device(adapter: &str) -> bool {
    existing::is_existing(adapter) || is_direct(adapter) || lamparray::is_adapter(adapter) || laptop::is_adapter(adapter)
}

pub use ps_devices::{experimental, set_experimental};

/// Driven by the experimental direct-colour layer (never in a Stable version).
pub fn is_direct(adapter: &str) -> bool {
    experimental() && has_direct_driver(adapter)
}

/// Whether an experimental driver exists for this definition, in any version.
pub fn has_direct_driver(adapter: &str) -> bool {
    ps_devices::get(adapter).is_some_and(|d| d.direct().is_some() && d.soft_lighting())
}

/// Opens the driver for a device discovery has described. `cols` are the device's collections.
pub fn open(d: &DeviceInfo, cols: &[Collection], o: &Options) -> Result<Box<dyn LightingDriver>> {
    let adapter = d.adapter.as_deref().unwrap_or_default();
    if is_direct(adapter) {
        let def = ps_devices::get(adapter).expect("checked above");
        return Ok(Box::new(direct::open(def, d.connection, cols)?));
    }
    if lamparray::is_adapter(adapter) {
        return Ok(Box::new(lamparray::open(cols)?));
    }
    if laptop::is_adapter(adapter) {
        return Ok(Box::new(laptop::open(cols)?));
    }
    existing::open(adapter, d.connection, cols, o)
}
