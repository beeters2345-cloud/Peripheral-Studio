//! Local, low-resolution screen sampling for Ambient Awareness.
//!
//! On Windows this uses the **DXGI Desktop Duplication API**, chosen over Windows Graphics
//! Capture because:
//!
//! * it hands over the desktop as a GPU texture without a capture border or a per-window
//!   consent prompt, and works for a whole display, which is exactly what is sampled;
//! * it reports "no new frame" (timeout) and "only the cursor moved" (`LastPresentTime == 0`) for
//!   free, so unchanged screens cost no GPU or CPU work;
//! * it supports HDR (FP16 scRGB) desktops through `DuplicateOutput1`.
//!
//! The full-resolution desktop never leaves the GPU: a small pixel shader reads the duplicated
//! texture directly and averages 64 samples per output pixel into a 128-pixel-wide render target
//! (about 128×72). Only that image (about 74 KB) is copied to the CPU. No screenshot is stored,
//! sent anywhere or handed to the user interface.
//!
//! The GPU work runs at a lowered GPU thread priority so games and video come first.

pub mod audio;

use ps_rgb::Color;
use serde::Serialize;

/// Width of the sampled image (height follows the display's aspect ratio).
pub const SAMPLE_WIDTH: u32 = 128;

/// A connected display.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct DisplayInfo {
    /// GDI device name, e.g. `\\.\DISPLAY1`. Stable while the display stays connected.
    pub id: String,
    /// Monitor name from its EDID, when Windows reports one.
    pub name: String,
    pub width: u32,
    pub height: u32,
    pub x: i32,
    pub y: i32,
    pub primary: bool,
    /// Windows HDR (advanced colour with the PQ colour space) is on for this display.
    pub hdr: bool,
    /// SDR content brightness in HDR mode, in nits (80 when unknown or SDR).
    pub sdr_white_nits: f32,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum CaptureError {
    /// The duplication is gone (mode change, display switched, secure desktop, sleep). Reopen.
    Lost(String),
    /// Capture is not possible right now (another app holds too many duplications, no display).
    Unavailable(String),
    /// The requested display is not connected.
    NotFound(String),
}

impl std::fmt::Display for CaptureError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            CaptureError::Lost(m) => write!(f, "capture interrupted: {m}"),
            CaptureError::Unavailable(m) => write!(f, "capture unavailable: {m}"),
            CaptureError::NotFound(m) => write!(f, "display not found: {m}"),
        }
    }
}

impl std::error::Error for CaptureError {}

/// The small sampled image, gamma-encoded (sRGB) 0..1, top row first. Reused between frames.
#[derive(Debug, Clone, Default)]
pub struct Image {
    pub width: usize,
    pub height: usize,
    pub pixels: Vec<Color>,
}

/// Result of one [`Capture::grab`].
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Grab {
    /// `out` holds a new image. `age_ms`: time from the frame's presentation to now.
    New { age_ms: Option<f32> },
    /// Nothing on screen changed since the last image (or only the cursor moved).
    Unchanged,
}

/// Converts linear light (scRGB, 1.0 = SDR white after scaling) to gamma-encoded sRGB, with a
/// soft shoulder for HDR highlights so bright areas keep their colour instead of clipping to white.
pub fn linear_to_srgb(v: f32) -> f32 {
    let v = if v.is_finite() { v.max(0.0) } else { 0.0 };
    let v = if v <= 0.8 { v } else { 0.8 + 0.2 * (v - 0.8) / (v - 0.6) };
    if v <= 0.003_130_8 { v * 12.92 } else { 1.055 * v.powf(1.0 / 2.4) - 0.055 }
}

/// IEEE 754 half to f32.
pub fn half_to_f32(h: u16) -> f32 {
    let sign = if h & 0x8000 != 0 { -1.0 } else { 1.0 };
    let exp = ((h >> 10) & 0x1F) as i32;
    let frac = (h & 0x3FF) as f32;
    match exp {
        0 => sign * frac * 2f32.powi(-24),
        31 => {
            if frac == 0.0 {
                sign * f32::INFINITY
            } else {
                f32::NAN
            }
        }
        e => sign * (1.0 + frac / 1024.0) * 2f32.powi(e - 15),
    }
}

/// Maps a pixel of the visible (rotated) desktop to the unrotated texture.
/// `rotation`: 0 or 1 = none, 2 = 90°, 3 = 180°, 4 = 270° (DXGI_MODE_ROTATION).
pub fn rotate_index(rotation: i32, x: usize, y: usize, tex_w: usize, tex_h: usize) -> usize {
    let (tx, ty) = match rotation {
        2 => (y, tex_h - 1 - x),
        3 => (tex_w - 1 - x, tex_h - 1 - y),
        4 => (tex_w - 1 - y, x),
        _ => (x, y),
    };
    ty * tex_w + tx
}

/// Sampled image size for a texture of `w`×`h`.
pub fn sample_size(w: u32, h: u32) -> (u32, u32) {
    let (w, h) = (w.max(1), h.max(1));
    if w >= h {
        (SAMPLE_WIDTH, ((SAMPLE_WIDTH * h + w / 2) / w).max(8))
    } else {
        (((SAMPLE_WIDTH * w + h / 2) / h).max(8), SAMPLE_WIDTH)
    }
}

pub mod sampler;

#[cfg(windows)]
mod win;
#[cfg(windows)]
pub use win::{displays, dpi_aware, lower_thread_priority, process_stats, Capture, ProcessStats, SystemLoad};

#[cfg(not(windows))]
mod other {
    use super::*;

    pub fn displays() -> Result<Vec<DisplayInfo>, CaptureError> {
        Ok(Vec::new())
    }

    pub struct Capture;

    impl Capture {
        pub fn open(_display: Option<&str>) -> Result<Self, CaptureError> {
            Err(CaptureError::Unavailable("Ambient Awareness is not available on Linux yet (Linux support is a beta). It needs screen capture through the desktop portal (Wayland) or X11, which is planned".into()))
        }
        pub fn info(&self) -> &DisplayInfo {
            unreachable!()
        }
        pub fn hdr(&self) -> bool {
            false
        }
        pub fn method(&self) -> &'static str {
            "none"
        }
        pub fn grab(&mut self, _timeout_ms: u32, _out: &mut Image) -> Result<Grab, CaptureError> {
            Err(CaptureError::Unavailable("Ambient Awareness is not available on Linux yet (Linux support is a beta). It needs screen capture through the desktop portal (Wayland) or X11, which is planned".into()))
        }
    }

    pub fn lower_thread_priority() {}
    pub fn dpi_aware() {}

    #[derive(Default)]
    pub struct SystemLoad;
    impl SystemLoad {
        pub fn sample(&mut self) -> Option<f32> {
            None
        }
    }

    #[derive(Debug, Clone, Copy, Default)]
    pub struct ProcessStats {
        pub cpu_seconds: f64,
        pub working_set: u64,
    }
    pub fn process_stats() -> Option<ProcessStats> {
        None
    }
}
#[cfg(not(windows))]
pub use other::*;

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn half_floats_decode() {
        assert_eq!(half_to_f32(0x0000), 0.0);
        assert_eq!(half_to_f32(0x3C00), 1.0);
        assert_eq!(half_to_f32(0xC000), -2.0);
        assert_eq!(half_to_f32(0x3800), 0.5);
        assert!((half_to_f32(0x0001) - 5.96e-8).abs() < 1e-9);
        assert!(half_to_f32(0x7C00).is_infinite());
        assert!(half_to_f32(0x7E00).is_nan());
    }

    #[test]
    fn srgb_encoding_and_highlight_shoulder() {
        assert_eq!(linear_to_srgb(0.0), 0.0);
        assert!((linear_to_srgb(0.214) - 0.5).abs() < 0.01);
        assert!(linear_to_srgb(f32::NAN) == 0.0 && linear_to_srgb(-1.0) == 0.0);
        // HDR highlights stay below 1 and keep increasing.
        let (a, b, c) = (linear_to_srgb(1.0), linear_to_srgb(4.0), linear_to_srgb(100.0));
        assert!(a < b && b < c && c <= 1.0, "{a} {b} {c}");
    }

    #[test]
    fn rotation_maps_corners() {
        // 4×2 texture shown rotated (visible 2×4).
        let (w, h) = (4, 2);
        assert_eq!(rotate_index(1, 3, 1, w, h), 7);
        assert_eq!(rotate_index(3, 0, 0, w, h), 7);
        // 90°: the texture's top row becomes the visible right column.
        assert_eq!(rotate_index(2, 1, 0, w, h), 0);
        assert_eq!(rotate_index(4, 0, 0, w, h), 3);
    }

    #[test]
    fn sample_sizes_follow_aspect() {
        assert_eq!(sample_size(3840, 2160), (128, 72));
        assert_eq!(sample_size(2560, 1080), (128, 54));
        assert_eq!(sample_size(1080, 1920), (72, 128));
        assert_eq!(sample_size(0, 0), (128, 128));
    }
}
