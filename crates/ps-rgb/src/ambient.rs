//! Ambient Awareness: device lighting from the screen.
//!
//! A capture backend (outside this crate) hands over a small, already downsampled image of one
//! display. [`ScreenFrame::analyze`] reduces it to a fixed grid of cells. Each cell holds:
//! - its plain mean colour;
//! - a *vivid* colour: a mean weighted towards saturated, lit pixels, so white text, subtitles
//!   and grey UI don't wash out the hue;
//! - both of those in OKLab;
//! - a coarse luma/saturation histogram, used by white-area detection for white-only keyboards.
//!
//! Black bars are found with [`BarTracker`] (strict, symmetric, confirmed over time).
//!
//! [`AmbientState`] turns frames into lighting.
//! - **RGB devices:** one colour per LED. Spatial mapping uses overlapping Gaussian zones,
//!   alongside dominant colour, average, screen edges and custom regions.
//!   - **Lightness** comes from the plain local mean, so a black screen area gives a dark key.
//!     Colourful or bright neighbours can't lift it.
//!   - **Hue and chroma** come from the vivid colours, so small white text doesn't bleach the
//!     colour and mixed hues don't average into grey or brown.
//!   - Colours then pass through the layer's tone controls
//!     ([`crate::colorproc::Tone`], OKLab, black-preserving) and an adaptive temporal filter.
//! - **Single-zone white devices:** one brightness. In white-area mode it follows the share and
//!   intensity of white or near-white screen content (luminance *and* saturation, so saturated
//!   red, green or blue screens leave the keyboard off). Screen-luminance mode follows the
//!   brightness of all colours.
//!
//! Black means off everywhere in this module. There is no white or grey fallback: an empty zone
//! is black, a missing frame holds the last colours for [`MISSING_HOLD`] seconds and then fades
//! to black.
//!
//! Nothing here touches the screen or any device; frames are plain numbers.

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

use crate::color::Color;
use crate::colorproc::{from_oklab, to_oklab, Lab, Tone};
use crate::effects::LedPoint;

/// Analysis grid size.
pub const GRID_W: usize = 32;
pub const GRID_H: usize = 18;

/// White-detection histogram: a coarser grid of cells, each with luma × saturation bins.
pub const HIST_W: usize = 16;
pub const HIST_H: usize = 9;
const LUMA_BINS: usize = 10;
/// Upper edges of the saturation bins ((max − min) / max).
const SAT_EDGES: [f32; 6] = [0.03, 0.06, 0.10, 0.15, 0.22, 1.0];
const SAT_BINS: usize = SAT_EDGES.len();
const BINS: usize = LUMA_BINS * SAT_BINS;

/// Seconds a missing screen frame (capture failure) is bridged before fading to black.
pub const MISSING_HOLD: f32 = 1.0;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "snake_case")]
pub enum SamplingMode {
    /// Each key shows the part of the screen at the same place.
    #[default]
    Spatial,
    /// The screen's most prominent colour on every key.
    Dominant,
    /// The plain average of the screen on every key.
    Average,
    /// Keys follow the nearest screen edge (top, bottom, left, right).
    Edges,
    /// Spatial mapping of a chosen screen rectangle.
    Region,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "snake_case")]
pub enum DarkScene {
    /// Dim along with the screen.
    #[default]
    Follow,
    /// Keep the last colours while the whole screen is dark (fades to black, loading screens).
    Hold,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "snake_case")]
pub enum Performance {
    /// 10 samples per second.
    Eco,
    /// 24 samples per second.
    #[default]
    Balanced,
    /// Up to 60 samples per second.
    High,
    /// `rate` samples per second.
    Custom,
}

/// What a single-zone white keyboard follows.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "snake_case")]
pub enum MonoMode {
    /// Share and intensity of white or near-white content (default).
    #[default]
    WhiteArea,
    /// Brightness of all screen colours.
    Luminance,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "snake_case")]
pub enum ResponseCurve {
    #[default]
    Linear,
    /// Slow start: small amounts of white change little.
    EaseIn,
    /// Fast start: small amounts of white already light the keyboard.
    EaseOut,
    /// Slow at both ends.
    Smooth,
}

/// Settings used only on single-zone white devices (the ASUS TUF A14 keyboard).
///
/// The whole selected display is always measured (black-bar detection and spatial mapping do not
/// apply: cropping a dark letterbox away would make a white centre count as a fully white
/// screen). The result is a *logical* brightness 0..1 that follows the white share linearly by
/// default (25 % white → 25 %); the device turns it into one of its physical levels.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct MonoParams {
    pub mode: MonoMode,
    /// White detection threshold: luma (0.5..=0.98) from which a neutral pixel counts as white.
    pub white_level: f32,
    /// Saturation tolerance (0.02..=0.4): how tinted a pixel may be and still count as white.
    pub tolerance: f32,
    /// Requested brightness range when anything is detected, 0..=1.
    pub min: f32,
    pub max: f32,
    /// 0.25..=4: multiplies the detected share before the curve.
    pub sensitivity: f32,
    pub curve: ResponseCurve,
    /// 0.4..=2.5.
    pub gamma: f32,
    /// Black screen threshold 0..=0.2: a detected amount below this is treated as a black screen
    /// (brightness 0).
    pub black_threshold: f32,
    /// Response speed 0..=1: overall speed of the brightness transitions.
    pub response: f32,
    /// Brightening speed 0..=1 (relative to the response speed).
    pub rise: f32,
    /// Dimming speed 0..=1 (relative to the response speed).
    pub fall: f32,
    /// Transition smoothness 0..=1: how strongly small fluctuations are calmed.
    pub smoothness: f32,
    /// Dead band 0..=0.15 around each hardware level boundary (brightness units).
    pub hysteresis: f32,
}

impl Default for MonoParams {
    fn default() -> Self {
        Self {
            mode: MonoMode::WhiteArea,
            white_level: 0.8,
            tolerance: 0.12,
            min: 0.0,
            max: 1.0,
            sensitivity: 1.0,
            curve: ResponseCurve::Linear,
            gamma: 1.0,
            black_threshold: 0.01,
            response: 0.6,
            rise: 0.7,
            fall: 0.5,
            smoothness: 0.5,
            hysteresis: 0.06,
        }
    }
}

impl MonoParams {
    /// Seconds the device should keep a hardware level before stepping to a neighbouring one
    /// (prevents oscillation; large jumps and black are followed at once).
    pub fn dwell(&self) -> f32 {
        0.12 + 0.5 * self.smoothness.clamp(0.0, 1.0)
    }
}

/// What a single-zone white device measured on the last frame, for the live view.
#[derive(Debug, Clone, Copy, PartialEq, Default, Serialize)]
pub struct MonoReading {
    /// Share of white or near-white content, intensity weighted, 0..1.
    pub coverage: f32,
    /// Perceived brightness of the whole display (mean OKLab lightness), 0..1.
    pub luminance: f32,
    /// Logical brightness this frame asks for, before smoothing, 0..1.
    pub target: f32,
    /// Logical brightness after temporal smoothing, 0..1.
    pub requested: f32,
}

/// Settings of an Ambient Awareness layer. New fields default so older profiles load unchanged.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct AmbientParams {
    /// Display id (e.g. `\\.\DISPLAY2`); `None` = the primary display.
    pub display: Option<String>,
    pub mode: SamplingMode,
    /// Region mode: x0, y0, x1, y1 as fractions of the screen.
    pub region: [f32; 4],
    /// Maximum brightness, 0..=1.
    pub brightness: f32,
    /// Chroma factor 0..=3 (0 = greyscale, 1 = as sampled).
    pub saturation: f32,
    /// 0..=1: extra chroma for weak colours only.
    pub vibrance: f32,
    /// 0 = plain local averages, 1 = favour colourful parts of the screen over white and grey.
    pub sensitivity: f32,
    /// 0.5..=2.
    pub contrast: f32,
    /// 0.4..=2.5.
    pub gamma: f32,
    /// Colour intensity (lightness gain) 0.5..=2.
    pub intensity: f32,
    /// OKLab lightness 0..=0.4 below which a colour is off.
    pub black_threshold: f32,
    /// OKLab lightness 0.5..=1 above which a colour is full brightness.
    pub white_threshold: f32,
    /// 0..=1.
    pub highlight_protection: f32,
    /// 0..=1.
    pub shadow_protection: f32,
    pub dark_scene: DarkScene,
    /// Brightness floor 0..=0.5 for lit colours.
    pub min_brightness: f32,
    /// Black stays off even with a minimum brightness (default on).
    pub preserve_black: bool,
    /// Ignore letterbox and pillarbox bars.
    pub black_bars: bool,
    /// 0..=1: how strongly small changes are smoothed.
    pub smoothing: f32,
    /// 0..=1: how quickly large changes (scene cuts) are followed.
    pub response: f32,
    /// Seconds a colour change takes, 0.05..=2.
    pub transition: f32,
    pub performance: Performance,
    /// Samples per second when `performance` is Custom (5..=60).
    pub rate: u32,
    /// Single-zone white devices only.
    pub mono: MonoParams,
    /// Spatial screen mapping per display id (`primary` for the automatic choice).
    pub mappings: BTreeMap<String, ScreenMapping>,
}

/// How a display is laid over a device for Spatial mapping.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "snake_case")]
pub enum MapMode {
    /// The whole display across the whole lighting area, stretched as needed (default).
    #[default]
    Full,
    /// The whole display at its own proportions; keys outside it stay off.
    Fit,
    /// The lighting area filled at the display's proportions; the display's overhang is cropped.
    Fill,
    /// A chosen rectangle of the display.
    Custom,
}

/// Which part of the display each key samples.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct ScreenMapping {
    pub mode: MapMode,
    /// Custom mode: x0, y0, x1, y1 as fractions of the display.
    pub region: [f32; 4],
    /// Shift of the sampled area, as fractions of the display (-1..=1).
    pub offset: [f32; 2],
    /// Horizontal and vertical size of the sampled area relative to the mode's (0.2..=3).
    pub scale: [f32; 2],
    /// Magnification 1..=4: the sampled area shrinks around its centre.
    pub zoom: f32,
    pub flip_x: bool,
    pub flip_y: bool,
    /// Keep horizontal and vertical scale equal (the editor enforces it).
    pub lock_aspect: bool,
    /// Desk Chroma Studio: map the display across the whole desk instead of each device.
    pub span_desk: bool,
}

impl Default for ScreenMapping {
    fn default() -> Self {
        Self {
            mode: MapMode::Full,
            region: [0.0, 0.0, 1.0, 1.0],
            offset: [0.0, 0.0],
            scale: [1.0, 1.0],
            zoom: 1.0,
            flip_x: false,
            flip_y: false,
            lock_aspect: false,
            span_desk: false,
        }
    }
}

fn fin(v: f32, d: f32) -> f32 {
    if v.is_finite() { v } else { d }
}

impl ScreenMapping {
    pub fn sanitized(mut self) -> Self {
        self.region = region(self.region);
        self.offset = [fin(self.offset[0], 0.0).clamp(-1.0, 1.0), fin(self.offset[1], 0.0).clamp(-1.0, 1.0)];
        self.scale = [fin(self.scale[0], 1.0).clamp(0.2, 3.0), fin(self.scale[1], 1.0).clamp(0.2, 3.0)];
        if self.lock_aspect {
            self.scale[1] = self.scale[0];
        }
        self.zoom = fin(self.zoom, 1.0).clamp(1.0, 4.0);
        self
    }

    /// The display area the device's lighting area covers: centre x, centre y, width, height, as
    /// fractions of the display (width or height above 1 = larger than the display). `screen`
    /// and `board` are width / height of the display and of the device's lighting area.
    pub fn source(&self, screen: f32, board: f32) -> [f32; 4] {
        let m = self.sanitized();
        let (screen, board) = (fin(screen, 16.0 / 9.0).max(0.05), fin(board, 1.0).max(0.05));
        let (cx, cy, w, h) = match m.mode {
            MapMode::Full => (0.5, 0.5, 1.0, 1.0),
            // Board relatively wider than the display: the display fills the board's height
            // and the board's sides look past the display's edges (keys there stay off).
            MapMode::Fit if board > screen => (0.5, 0.5, board / screen, 1.0),
            MapMode::Fit => (0.5, 0.5, 1.0, screen / board),
            MapMode::Fill if board > screen => (0.5, 0.5, 1.0, screen / board),
            MapMode::Fill => (0.5, 0.5, board / screen, 1.0),
            MapMode::Custom => {
                let r = m.region;
                ((r[0] + r[2]) / 2.0, (r[1] + r[3]) / 2.0, r[2] - r[0], r[3] - r[1])
            }
        };
        [cx + m.offset[0], cy + m.offset[1], w * m.scale[0] / m.zoom, h * m.scale[1] / m.zoom]
    }
}

/// Where one LED samples the display: centre and Gaussian radius as fractions of the display.
/// `mapped` is false for keys that fall outside the display (Preserve Aspect Ratio, offsets):
/// those stay off.
#[derive(Debug, Clone, Copy, PartialEq, Serialize)]
pub struct MappedPoint {
    pub slot: u16,
    pub x: f32,
    pub y: f32,
    pub rx: f32,
    pub ry: f32,
    pub mapped: bool,
    /// The sampled part of the display (x0, y0, x1, y1): a key's sampling area never reaches
    /// past it, so a custom region shows nothing from outside the region.
    pub clip: [f32; 4],
}

/// Maps device points (0..1 across the lighting area, with key sizes) onto the display.
pub fn map_points(points: &[LedPoint], m: &ScreenMapping, screen_aspect: f32) -> Vec<MappedPoint> {
    let board = points.first().map(|p| p.aspect).unwrap_or(1.0);
    let [cx, cy, w, h] = m.source(screen_aspect, board);
    let (fx, fy) = (m.flip_x, m.flip_y);
    // Half a grid cell of tolerance: keys at the very edge of the display still count.
    let tol_x = 0.5 / GRID_W as f32;
    let tol_y = 0.5 / GRID_H as f32;
    let clip = [
        (cx - w.abs() / 2.0).clamp(0.0, 1.0),
        (cy - h.abs() / 2.0).clamp(0.0, 1.0),
        (cx + w.abs() / 2.0).clamp(0.0, 1.0),
        (cy + h.abs() / 2.0).clamp(0.0, 1.0),
    ];
    points
        .iter()
        .map(|p| {
            let u = if fx { 1.0 - p.x } else { p.x };
            let v = if fy { 1.0 - p.y } else { p.y };
            let x = cx + (u - 0.5) * w;
            let y = cy + (v - 0.5) * h;
            // About half a key per standard deviation, so neighbouring keys overlap and blend.
            let kw = if p.w > 0.0 { p.w } else { 1.0 / 16.0 };
            let kh = if p.h > 0.0 { p.h } else { 1.0 / 6.0 };
            let rx = (0.55 * kw * w.abs()).max(0.6 / GRID_W as f32);
            let ry = (0.55 * kh * h.abs()).max(0.6 / GRID_H as f32);
            let mapped = x >= -tol_x && x <= 1.0 + tol_x && y >= -tol_y && y <= 1.0 + tol_y;
            MappedPoint { slot: p.slot, x, y, rx, ry, mapped, clip }
        })
        .collect()
}

impl Default for AmbientParams {
    fn default() -> Self {
        Self {
            display: None,
            mode: SamplingMode::Spatial,
            region: [0.25, 0.25, 0.75, 0.75],
            brightness: 1.0,
            saturation: 1.15,
            vibrance: 0.2,
            sensitivity: 0.6,
            contrast: 1.0,
            gamma: 1.0,
            intensity: 1.0,
            black_threshold: 0.12,
            white_threshold: 1.0,
            highlight_protection: 0.5,
            shadow_protection: 0.0,
            dark_scene: DarkScene::Follow,
            min_brightness: 0.0,
            preserve_black: true,
            black_bars: true,
            smoothing: 0.5,
            response: 0.6,
            transition: 0.35,
            performance: Performance::Balanced,
            rate: 30,
            mono: MonoParams::default(),
            mappings: BTreeMap::new(),
        }
    }
}

impl AmbientParams {
    /// Key of the selected display in [`AmbientParams::mappings`].
    pub fn display_key(&self) -> String {
        self.display.clone().unwrap_or_else(|| "primary".into())
    }

    /// The screen mapping for the selected display. Layers saved before mappings existed keep
    /// what they did: Custom screen region mode becomes a Custom mapping of that rectangle.
    pub fn mapping(&self) -> ScreenMapping {
        match self.mappings.get(&self.display_key()) {
            Some(m) => m.sanitized(),
            None if self.mode == SamplingMode::Region => ScreenMapping { mode: MapMode::Custom, region: region(self.region), ..ScreenMapping::default() },
            None => ScreenMapping::default(),
        }
    }

    /// Screen samples per second this layer asks for.
    pub fn sample_rate(&self) -> u32 {
        match self.performance {
            Performance::Eco => 10,
            Performance::Balanced => 24,
            Performance::High => 60,
            Performance::Custom => self.rate.clamp(5, 60),
        }
    }

    /// The tone and colour controls, clamped.
    pub fn tone(&self) -> Tone {
        Tone {
            saturation: self.saturation,
            vibrance: self.vibrance,
            contrast: self.contrast,
            gamma: self.gamma,
            intensity: self.intensity,
            black: self.black_threshold,
            white: self.white_threshold,
            highlight: self.highlight_protection,
            shadow: self.shadow_protection,
            min: self.min_brightness,
            max: self.brightness,
            preserve_black: self.preserve_black,
        }
        .sanitized()
    }
}

/// Luma of a gamma-encoded colour (Rec. 709 weights; good enough for decisions).
fn luma(c: Color) -> f32 {
    0.2126 * c.r + 0.7152 * c.g + 0.0722 * c.b
}

fn sat_val(c: Color) -> (f32, f32) {
    let max = c.r.max(c.g).max(c.b);
    let min = c.r.min(c.g).min(c.b);
    (if max > 0.0 { (max - min) / max } else { 0.0 }, max)
}

fn finite01(c: Color) -> Color {
    let f = |v: f32| if v.is_finite() { v.clamp(0.0, 1.0) } else { 0.0 };
    Color::new(f(c.r), f(c.g), f(c.b))
}

/// One cell grid over part of the screen.
#[derive(Debug, Clone, PartialEq)]
pub struct Grid {
    pub mean: Vec<Color>,
    pub vivid: Vec<Color>,
    /// How colourful a cell is, 0..1 (mean pixel weight).
    pub salience: Vec<f32>,
    pub mean_lab: Vec<Lab>,
    pub vivid_lab: Vec<Lab>,
}

impl Grid {
    /// Reduces the pixels inside `rect` (x0, y0, x1, y1 in pixels) to the cell grid. Every cell
    /// covers at least one pixel, so small images and narrow content areas have no holes.
    fn analyze(w: usize, px: &[Color], rect: [usize; 4]) -> Self {
        let n = GRID_W * GRID_H;
        let mut g = Grid { mean: vec![Color::BLACK; n], vivid: vec![Color::BLACK; n], salience: vec![0.0; n], mean_lab: vec![Lab::BLACK; n], vivid_lab: vec![Lab::BLACK; n] };
        let [x0, y0, x1, y1] = rect;
        let (rw, rh) = ((x1 - x0).max(1), (y1 - y0).max(1));
        let span = |i: usize, cells: usize, len: usize, start: usize| {
            let a = start + i * len / cells;
            let b = (start + (i + 1) * len / cells).max(a + 1).min(start + len);
            (a.min(start + len - 1), b)
        };
        for gy in 0..GRID_H {
            let (ya, yb) = span(gy, GRID_H, rh, y0);
            for gx in 0..GRID_W {
                let (xa, xb) = span(gx, GRID_W, rw, x0);
                let (mut sum, mut vsum, mut wsum, mut cnt) = (Color::BLACK, Color::BLACK, 0.0f32, 0u32);
                for y in ya..yb {
                    for &c in &px[y * w + xa..y * w + xb] {
                        let c = finite01(c);
                        sum = Color::new(sum.r + c.r, sum.g + c.g, sum.b + c.b);
                        // Colourful, lit pixels count most; neutral ones (white text, grey UI) barely.
                        let (s, v) = sat_val(c);
                        let wt = 0.02 + s * s * v;
                        vsum = Color::new(vsum.r + c.r * wt, vsum.g + c.g * wt, vsum.b + c.b * wt);
                        wsum += wt;
                        cnt += 1;
                    }
                }
                let i = gy * GRID_W + gx;
                let k = 1.0 / cnt.max(1) as f32;
                g.mean[i] = sum.scale(k);
                // No pixels (cannot happen with the spans above) means black, never a fallback colour.
                g.vivid[i] = if wsum > 0.0 { vsum.scale(1.0 / wsum) } else { Color::BLACK };
                g.salience[i] = (wsum * k).clamp(0.0, 1.0);
                g.mean_lab[i] = to_oklab(g.mean[i]);
                g.vivid_lab[i] = to_oklab(g.vivid[i]);
            }
        }
        g
    }
}

/// Luma × saturation histogram per coarse cell, for white-area detection.
#[derive(Debug, Clone, PartialEq)]
pub struct WhiteHist {
    pub cells: Vec<[u16; BINS]>,
}

impl WhiteHist {
    fn analyze(w: usize, h: usize, px: &[Color]) -> Self {
        let mut cells = vec![[0u16; BINS]; HIST_W * HIST_H];
        for y in 0..h {
            let cy = (y * HIST_H / h).min(HIST_H - 1);
            for x in 0..w {
                let cx = (x * HIST_W / w).min(HIST_W - 1);
                let c = finite01(px[y * w + x]);
                let li = ((luma(c) * LUMA_BINS as f32) as usize).min(LUMA_BINS - 1);
                let (s, _) = sat_val(c);
                let si = SAT_EDGES.iter().position(|&e| s < e).unwrap_or(SAT_BINS - 1);
                let b = &mut cells[cy * HIST_W + cx][li * SAT_BINS + si];
                *b = b.saturating_add(1);
            }
        }
        Self { cells }
    }

    /// Share of white or near-white content inside `rect` (fractions of the screen), weighted
    /// by how far above the white level it is: 0 = none, 1 = the whole area pure white.
    pub fn white_share(&self, rect: [f32; 4], white_level: f32, tolerance: f32) -> f32 {
        let t = white_level.clamp(0.5, 0.98);
        let tol = tolerance.clamp(0.02, 0.4);
        // Full weight from `full` up; partial between the white level and `full`.
        let full = t + 0.6 * (1.0 - t);
        let mut lw = [0.0f32; LUMA_BINS];
        for (i, w) in lw.iter_mut().enumerate() {
            let (lo, hi) = (i as f32 / LUMA_BINS as f32, (i + 1) as f32 / LUMA_BINS as f32);
            if hi <= t {
                continue;
            }
            let above = ((hi - t.max(lo)) / (hi - lo)).clamp(0.0, 1.0);
            let mid = 0.5 * (t.max(lo) + hi);
            *w = above * ((mid - t) / (full - t)).clamp(0.0, 1.0);
        }
        let mut sw = [0.0f32; SAT_BINS];
        for (i, w) in sw.iter_mut().enumerate() {
            let lo = if i == 0 { 0.0 } else { SAT_EDGES[i - 1] };
            let hi = SAT_EDGES[i];
            *w = ((tol - lo) / (hi - lo)).clamp(0.0, 1.0);
        }
        let (mut white, mut total) = (0.0f32, 0.0f32);
        for cy in 0..HIST_H {
            let yc = (cy as f32 + 0.5) / HIST_H as f32;
            if yc < rect[1] || yc > rect[3] {
                continue;
            }
            for cx in 0..HIST_W {
                let xc = (cx as f32 + 0.5) / HIST_W as f32;
                if xc < rect[0] || xc > rect[2] {
                    continue;
                }
                for (bi, &n) in self.cells[cy * HIST_W + cx].iter().enumerate() {
                    let n = n as f32;
                    total += n;
                    white += n * lw[bi / SAT_BINS] * sw[bi % SAT_BINS];
                }
            }
        }
        if total > 0.0 { (white / total).clamp(0.0, 1.0) } else { 0.0 }
    }
}

/// The analysed content of one display at one moment.
#[derive(Debug, Clone, PartialEq)]
pub struct ScreenFrame {
    /// Increases with every new frame from the same capture.
    pub seq: u64,
    /// The whole screen.
    pub full: Grid,
    /// The screen without black bars (same as `full` when there are none).
    pub content: Grid,
    /// Content rectangle as fractions of the screen: x0, y0, x1, y1.
    pub content_rect: [f32; 4],
    /// Mean luma of the content, 0..1.
    pub luma: f32,
    pub white: WhiteHist,
    /// Width / height of the captured display (physical pixels, rotation applied).
    pub aspect: f32,
}

/// A pixel this dark (every channel, gamma-encoded) can belong to a black bar.
const BAR_MAX: f32 = 0.045;
/// Frames a new bar layout must stay the same before it is used.
const BAR_CONFIRM: u32 = 12;

/// Raw bar detection on one image: `[x0, y0, x1, y1]` of the content in pixels. Strict on purpose:
/// bars must be (nearly) pure black over their full length, at least 3 % of the screen, at most
/// 35 %, and the two bars of a pair must be the same size (letterbox and pillarbox are centred).
/// A dark scene with a bright middle is therefore not mistaken for bars.
fn detect_bars(w: usize, h: usize, px: &[Color]) -> [usize; 4] {
    let dark = |c: &Color| c.r.max(c.g).max(c.b) < BAR_MAX;
    let row_dark = |y: usize| px[y * w..(y + 1) * w].iter().all(dark);
    let col_dark = |x: usize, y0: usize, y1: usize| (y0..y1).all(|y| dark(&px[y * w + x]));
    let mut rect = [0, 0, w, h];
    let mut top = 0;
    while top < h && row_dark(top) {
        top += 1;
    }
    if top == h {
        return rect; // all black: no bars, just a black screen
    }
    let mut bottom = h;
    while bottom > top && row_dark(bottom - 1) {
        bottom -= 1;
    }
    let pair_ok = |a: usize, b: usize, len: usize| {
        let min = (len * 3).div_ceil(100).max(1);
        a >= min && b >= min && a * 100 <= len * 35 && b * 100 <= len * 35 && a.abs_diff(b) <= (len * 3 / 100).max(1)
    };
    let (vt, vb) = if pair_ok(top, h - bottom, h) && bottom - top >= h / 4 { (top, bottom) } else { (0, h) };
    let mut left = 0;
    while left < w && col_dark(left, vt, vb) {
        left += 1;
    }
    let mut right = w;
    while right > left && col_dark(right - 1, vt, vb) {
        right -= 1;
    }
    if pair_ok(left, w - right, w) && right - left >= w / 4 {
        rect[0] = left;
        rect[2] = right;
    }
    rect[1] = vt;
    rect[3] = vb;
    rect
}

/// Keeps black-bar detection stable over time: a new layout is used only after it was seen in
/// [`BAR_CONFIRM`] frames in a row; when picture content appears inside the bars, they shrink at
/// once. One tracker per capture.
#[derive(Debug, Clone, Default)]
pub struct BarTracker {
    dims: (usize, usize),
    current: Option<[usize; 4]>,
    candidate: Option<[usize; 4]>,
    count: u32,
}

impl BarTracker {
    fn update(&mut self, w: usize, h: usize, raw: [usize; 4]) -> [usize; 4] {
        let full = [0, 0, w, h];
        if self.dims != (w, h) {
            *self = BarTracker { dims: (w, h), ..Default::default() };
        }
        let cur = self.current.unwrap_or(full);
        if raw == cur {
            self.candidate = None;
            self.count = 0;
            return cur;
        }
        // Content inside the current bars: shrink immediately (never crop away picture).
        let shrinks = raw[0] < cur[0] || raw[1] < cur[1] || raw[2] > cur[2] || raw[3] > cur[3];
        if shrinks {
            self.current = (raw != full).then_some(raw);
            self.candidate = None;
            self.count = 0;
            return raw;
        }
        if self.candidate == Some(raw) {
            self.count += 1;
        } else {
            self.candidate = Some(raw);
            self.count = 1;
        }
        if self.count >= BAR_CONFIRM {
            self.current = Some(raw);
            self.candidate = None;
            self.count = 0;
            return raw;
        }
        cur
    }
}

impl ScreenFrame {
    /// Analyses a `w`×`h` image of gamma-encoded (sRGB) colours, row-major, top row first, with
    /// bar detection on this image alone.
    pub fn analyze(w: usize, h: usize, px: &[Color], seq: u64) -> Option<Self> {
        if w < 4 || h < 4 || px.len() < w * h {
            return None;
        }
        Some(Self::build(w, h, px, seq, detect_bars(w, h, px)))
    }

    /// Like [`ScreenFrame::analyze`], with bars confirmed over time by `bars`.
    pub fn analyze_tracked(w: usize, h: usize, px: &[Color], seq: u64, bars: &mut BarTracker) -> Option<Self> {
        if w < 4 || h < 4 || px.len() < w * h {
            return None;
        }
        let rect = bars.update(w, h, detect_bars(w, h, px));
        Some(Self::build(w, h, px, seq, rect))
    }

    fn build(w: usize, h: usize, px: &[Color], seq: u64, rect: [usize; 4]) -> Self {
        let full = Grid::analyze(w, px, [0, 0, w, h]);
        let content = if rect == [0, 0, w, h] { full.clone() } else { Grid::analyze(w, px, rect) };
        let n = content.mean.len() as f32;
        let luma = content.mean.iter().map(|c| luma(*c)).sum::<f32>() / n;
        let content_rect = [rect[0] as f32 / w as f32, rect[1] as f32 / h as f32, rect[2] as f32 / w as f32, rect[3] as f32 / h as f32];
        Self { seq, full, content, content_rect, luma, white: WhiteHist::analyze(w, h, px), aspect: w.max(1) as f32 / h.max(1) as f32 }
    }

    /// Width / height of the content area (the display without black bars).
    pub fn content_aspect(&self) -> f32 {
        let r = self.content_rect;
        let (w, h) = ((r[2] - r[0]).max(0.01), (r[3] - r[1]).max(0.01));
        self.aspect * w / h
    }

    /// Largest per-channel difference of the cell means; used to skip unchanged frames.
    pub fn difference(&self, other: &ScreenFrame) -> f32 {
        self.full
            .mean
            .iter()
            .zip(&other.full.mean)
            .map(|(a, b)| (a.r - b.r).abs().max((a.g - b.g).abs()).max((a.b - b.b).abs()))
            .fold(0.0, f32::max)
    }

    /// Perceived brightness of the whole display: mean OKLab lightness of the cells (accounts
    /// for grey and coloured content alike; 0 = black, 1 = white).
    pub fn perceived_lightness(&self) -> f32 {
        let n = self.full.mean_lab.len().max(1) as f32;
        (self.full.mean_lab.iter().map(|c| c.l).sum::<f32>() / n).clamp(0.0, 1.0)
    }

    /// Mean luma of the cells whose centre lies inside `rect`.
    #[allow(dead_code)]
    fn luma_in(&self, rect: [f32; 4]) -> f32 {
        let (mut s, mut n) = (0.0f32, 0u32);
        for gy in 0..GRID_H {
            let yc = (gy as f32 + 0.5) / GRID_H as f32;
            for gx in 0..GRID_W {
                let xc = (gx as f32 + 0.5) / GRID_W as f32;
                if (rect[0]..=rect[2]).contains(&xc) && (rect[1]..=rect[3]).contains(&yc) {
                    s += luma(self.full.mean[gy * GRID_W + gx]);
                    n += 1;
                }
            }
        }
        if n > 0 { s / n as f32 } else { 0.0 }
    }
}

/// Smoothstep 0..1 between `a` and `b`.
fn smooth(a: f32, b: f32, x: f32) -> f32 {
    let t = ((x - a) / (b - a)).clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

/// Gaussian zone weights of every LED over the grid cells, for one mapping rectangle.
#[derive(Debug, Clone)]
struct Zones {
    key: u64,
    /// Per LED: (cell index, weight).
    cells: Vec<Vec<(u16, f32)>>,
}

/// Cache key of the zone weights: mapping, display shape and the points.
fn zones_key(m: &ScreenMapping, aspect: f32, points: &[LedPoint]) -> u64 {
    let mut h: u64 = 0xcbf2_9ce4_8422_2325;
    let mut eat = |v: u32| {
        for b in v.to_le_bytes() {
            h ^= u64::from(b);
            h = h.wrapping_mul(0x0000_0100_0000_01b3);
        }
    };
    let m = m.sanitized();
    for v in [m.region[0], m.region[1], m.region[2], m.region[3], m.offset[0], m.offset[1], m.scale[0], m.scale[1], m.zoom, aspect] {
        eat(v.to_bits());
    }
    eat(m.mode as u32 | (u32::from(m.flip_x) << 4) | (u32::from(m.flip_y) << 5));
    eat(points.len() as u32);
    for p in points.iter().take(4) {
        eat(p.x.to_bits());
        eat(p.y.to_bits());
        eat(p.aspect.to_bits());
    }
    h
}

fn zones(points: &[MappedPoint]) -> Vec<Vec<(u16, f32)>> {
    points
        .iter()
        .map(|p| {
            if !p.mapped {
                // Outside the display: no cells, so the key stays off.
                return Vec::new();
            }
            let sx = (p.rx * GRID_W as f32).max(0.6);
            let sy = (p.ry * GRID_H as f32).max(0.6);
            let cx = p.x.clamp(0.0, 1.0) * GRID_W as f32 - 0.5;
            let cy = p.y.clamp(0.0, 1.0) * GRID_H as f32 - 0.5;
            let (x0, x1) = (((cx - 2.0 * sx).floor().max(0.0)) as usize, ((cx + 2.0 * sx).ceil().max(0.0) as usize).min(GRID_W - 1));
            let (y0, y1) = (((cy - 2.0 * sy).floor().max(0.0)) as usize, ((cy + 2.0 * sy).ceil().max(0.0) as usize).min(GRID_H - 1));
            // Cells whose centre lies outside the sampled part of the display are left out.
            let inside = |x: usize, y: usize| {
                let (u, v) = ((x as f32 + 0.5) / GRID_W as f32, (y as f32 + 0.5) / GRID_H as f32);
                u >= p.clip[0] - 1e-4 && u <= p.clip[2] + 1e-4 && v >= p.clip[1] - 1e-4 && v <= p.clip[3] + 1e-4
            };
            let mut v = Vec::with_capacity((x1 - x0 + 1) * (y1 - y0 + 1));
            for y in y0..=y1 {
                for x in x0..=x1 {
                    let dx = (x as f32 - cx) / sx;
                    let dy = (y as f32 - cy) / sy;
                    let w = (-0.5 * (dx * dx + dy * dy)).exp();
                    if w > 0.01 && inside(x, y) {
                        v.push(((y * GRID_W + x) as u16, w));
                    }
                }
            }
            if v.is_empty() {
                let x = (cx.round().max(0.0) as usize).min(GRID_W - 1);
                let y = (cy.round().max(0.0) as usize).min(GRID_H - 1);
                v.push(((y * GRID_W + x) as u16, 1.0));
            }
            v
        })
        .collect()
}

/// The representative colour of a weighted set of cells.
///
/// Lightness is the plain weighted mean of the cells' lightness: black areas stay dark however
/// colourful their neighbours are. Hue and chroma come from the vivid colours, weighted by how
/// colourful each cell is (white text and grey UI weigh little). Hues are combined as vectors
/// (dominant hue wins), but the chroma magnitude is their mean, so red next to green does not
/// collapse into grey or brown. `sens` (0..1) blends from plain mean chroma to vivid chroma.
fn zone_color(grid: &Grid, cells: impl Iterator<Item = (usize, f32)>, sens: f32) -> Lab {
    let (mut sw, mut l, mut ma, mut mb) = (0.0f32, 0.0f32, 0.0f32, 0.0f32);
    let (mut su, mut va, mut vb, mut vc, mut vl) = (0.0f32, 0.0f32, 0.0f32, 0.0f32, 0.0f32);
    for (i, w) in cells {
        let (m, v) = (grid.mean_lab[i], grid.vivid_lab[i]);
        sw += w;
        // Per cell, colourful cells take the vivid lightness (sparse white text inside a
        // colourful cell does not brighten it); neutral and black cells keep their plain mean.
        let kc = sens * smooth(0.0, 0.25, grid.salience[i]);
        l += w * (m.l + (v.l - m.l) * kc);
        ma += w * m.a;
        mb += w * m.b;
        let u = w * grid.salience[i];
        su += u;
        va += u * v.a;
        vb += u * v.b;
        vc += u * v.chroma();
        vl += u * v.l;
    }
    if sw <= 0.0 {
        return Lab::BLACK;
    }
    let l = l / sw;
    let mean = Lab { l, a: ma / sw, b: mb / sw };
    let len = (va * va + vb * vb).sqrt();
    if su <= 1e-6 || len <= 1e-6 || l <= 0.0 {
        return mean;
    }
    // Chroma relative to lightness of the vivid colour, carried over to the zone's lightness.
    let rel = (vc / su) / (vl / su).max(0.05);
    let c = rel * l;
    let vivid = Lab { l, a: va / len * c, b: vb / len * c };
    // How colourful the zone is overall: a few colourful pixels in a neutral zone count less.
    let colourful = smooth(0.0, 0.25, su / sw);
    let k = sens * colourful;
    Lab { l, a: mean.a + (vivid.a - mean.a) * k, b: mean.b + (vivid.b - mean.b) * k }
}

/// Per-layer state: smoothed LED colours, cached zone weights, and the brightness of a
/// single-zone white device.
#[derive(Debug, Clone, Default)]
pub struct AmbientState {
    last_t: Option<f32>,
    current: Vec<Color>,
    zones: Option<Zones>,
    /// Engine time since which no frame arrived (capture failing).
    missing_since: Option<f32>,
    mono: Option<f32>,
    reading: Option<MonoReading>,
}

impl AmbientState {
    /// Colours for `points` at engine time `t`. `None` (the layer stays transparent) until the
    /// first screen frame arrives. When frames stop (capture failure), the last colours are
    /// held for [`MISSING_HOLD`] seconds and then fade to black.
    pub fn render(&mut self, p: &AmbientParams, points: &[LedPoint], frame: Option<&ScreenFrame>, t: f32) -> Option<&[Color]> {
        let dt = self.last_t.map(|l| (t - l).clamp(0.0, 0.25)).unwrap_or(0.0);
        self.last_t = Some(t);
        let targets = match frame {
            None => {
                if self.current.is_empty() {
                    return None;
                }
                let since = *self.missing_since.get_or_insert(t);
                if t - since < MISSING_HOLD {
                    return Some(&self.current[..]);
                }
                vec![Color::BLACK; self.current.len()]
            }
            Some(f) => {
                self.missing_since = None;
                if p.dark_scene == DarkScene::Hold && f.luma < 0.05 && !self.current.is_empty() {
                    return Some(&self.current[..]);
                }
                self.targets(p, points, f)
            }
        };
        if self.current.len() != targets.len() {
            self.current = targets;
            return Some(&self.current[..]);
        }
        let tr = p.transition.clamp(0.05, 2.0);
        let tau_small = tr * (1.0 + 3.0 * p.smoothing.clamp(0.0, 1.0));
        let tau_big = (tr * (1.0 - 0.9 * p.response.clamp(0.0, 1.0))).max(0.02);
        let delta = |a: Color, b: Color| (a.r - b.r).abs().max((a.g - b.g).abs()).max((a.b - b.b).abs());
        // A scene cut changes most of the keys; a notification or cursor changes a few. Only
        // the first is followed at full speed, so small popups don't flash the keys.
        let n = targets.len().max(1);
        let changed = self.current.iter().zip(&targets).filter(|(c, tg)| delta(**c, **tg) > 0.2).count() as f32 / n as f32;
        let cut = smooth(0.08, 0.3, changed);
        for (c, tg) in self.current.iter_mut().zip(targets) {
            let d = delta(*c, tg);
            let fast = smooth(0.08, 0.35, d) * cut;
            let mut tau = tau_small + (tau_big - tau_small) * fast;
            // Going dark is followed at the response speed: black content means off, without a
            // long dim tail from the smoothing of small changes.
            if tg == Color::BLACK {
                tau = tau.min(tau_big);
            }
            let a = 1.0 - (-dt / tau).exp();
            *c = c.lerp(tg, a);
            // Exactly black when the target is black and the colour has faded below one 8-bit step.
            if tg == Color::BLACK && c.r.max(c.g).max(c.b) < 0.5 / 255.0 {
                *c = Color::BLACK;
            }
        }
        Some(&self.current[..])
    }

    fn targets(&mut self, p: &AmbientParams, points: &[LedPoint], f: &ScreenFrame) -> Vec<Color> {
        let sens = p.sensitivity.clamp(0.0, 1.0);
        let m = p.mapping();
        let spatial = matches!(p.mode, SamplingMode::Spatial | SamplingMode::Region);
        // A custom rectangle is in display coordinates, so it always uses the whole display.
        let bars = p.black_bars && !(spatial && m.mode == MapMode::Custom);
        let grid = if bars { &f.content } else { &f.full };
        let all = || (0..GRID_W * GRID_H).map(|i| (i, 1.0));
        let raw: Vec<Lab> = match p.mode {
            SamplingMode::Spatial | SamplingMode::Region => {
                let aspect = if bars { f.content_aspect() } else { f.aspect };
                let key = zones_key(&m, aspect, points);
                if self.zones.as_ref().is_none_or(|z| z.key != key) {
                    self.zones = Some(Zones { key, cells: zones(&map_points(points, &m, aspect)) });
                }
                let z = self.zones.as_ref().expect("zones");
                z.cells.iter().map(|cells| zone_color(grid, cells.iter().map(|&(i, w)| (i as usize, w)), sens)).collect()
            }
            SamplingMode::Average => vec![zone_color(grid, all(), 0.0); points.len()],
            SamplingMode::Dominant => vec![to_oklab(dominant(grid, sens)); points.len()],
            SamplingMode::Edges => points
                .iter()
                .map(|pt| {
                    let gx = ((pt.x.clamp(0.0, 1.0) * GRID_W as f32) as usize).min(GRID_W - 1);
                    let gy = ((pt.y.clamp(0.0, 1.0) * GRID_H as f32) as usize).min(GRID_H - 1);
                    let (x, y) = (pt.x.clamp(0.0, 1.0), pt.y.clamp(0.0, 1.0));
                    let mut cells: Vec<(usize, f32)> = Vec::with_capacity(24);
                    let xs = gx.saturating_sub(1)..=(gx + 1).min(GRID_W - 1);
                    let ys = gy.saturating_sub(1)..=(gy + 1).min(GRID_H - 1);
                    let bands: [(Vec<usize>, f32); 4] = [
                        (xs.clone().flat_map(|x| [x, GRID_W + x]).collect(), 1.0 - y),
                        (xs.clone().flat_map(|x| [(GRID_H - 1) * GRID_W + x, (GRID_H - 2) * GRID_W + x]).collect(), y),
                        (ys.clone().flat_map(|y| [y * GRID_W, y * GRID_W + 1]).collect(), (1.0 - x).powi(3)),
                        (ys.clone().flat_map(|y| [y * GRID_W + GRID_W - 1, y * GRID_W + GRID_W - 2]).collect(), x.powi(3)),
                    ];
                    for (band, w) in bands {
                        let k = w / band.len().max(1) as f32;
                        cells.extend(band.into_iter().map(|i| (i, k)));
                    }
                    zone_color(grid, cells.into_iter(), sens)
                })
                .collect(),
        };
        let tone = p.tone();
        raw.into_iter().map(|c| tone.apply(c)).collect()
    }

    /// Requested brightness (0..=1) of a single-zone white device at engine time `t`. Same
    /// missing-frame handling as [`AmbientState::render`].
    ///
    /// Smoothing is an exponential approach with separate brightening and dimming time
    /// constants. Small fluctuations get extra smoothing (Transition smoothness); large changes
    /// (a scene cut, a white page opening) are followed at once.
    pub fn render_mono(&mut self, p: &AmbientParams, frame: Option<&ScreenFrame>, t: f32) -> Option<f32> {
        let dt = self.last_t.map(|l| (t - l).clamp(0.0, 0.25)).unwrap_or(0.0);
        self.last_t = Some(t);
        let target = match frame {
            None => {
                let cur = self.mono?;
                let since = *self.missing_since.get_or_insert(t);
                if t - since < MISSING_HOLD {
                    return Some(cur);
                }
                if let Some(r) = &mut self.reading {
                    r.target = 0.0;
                }
                0.0
            }
            Some(f) => {
                self.missing_since = None;
                let r = mono_reading(p, f);
                self.reading = Some(r);
                r.target
            }
        };
        let v = match self.mono {
            None => target,
            Some(cur) => mono_step(&p.mono, cur, target, dt),
        };
        self.mono = Some(v);
        if let Some(r) = &mut self.reading {
            r.requested = v;
        }
        self.mono
    }

    /// The last measurement of a single-zone white device (for the live view).
    pub fn mono_reading(&self) -> Option<MonoReading> {
        self.reading
    }
}

/// One smoothing step of the logical brightness from `cur` towards `target` over `dt` seconds.
pub fn mono_step(m: &MonoParams, cur: f32, target: f32, dt: f32) -> f32 {
    if dt <= 0.0 {
        return cur;
    }
    // Response speed: time constant from about 0.65 s (0 %) down to 40 ms (100 %).
    let base = 0.04 + 0.6 * (1.0 - m.response.clamp(0.0, 1.0));
    let dir = if target > cur { m.rise } else { m.fall }.clamp(0.0, 1.0);
    // Direction speed: 0 % is 2.5x slower than the response speed, 100 % 3x faster.
    let mut tau = base * (2.5 - 2.17 * dir);
    let d = (target - cur).abs();
    // Small fluctuations (a few percent) are calmed; big changes are recognised at once.
    // A black screen is followed at the dimming speed, without a long tail.
    let small = if target == 0.0 { 0.0 } else { 1.0 - smooth(0.02, 0.15, d) };
    tau *= 1.0 + 4.0 * m.smoothness.clamp(0.0, 1.0) * small;
    tau *= 1.0 - 0.6 * smooth(0.2, 0.5, d);
    if target == 0.0 {
        tau *= 0.5;
    }
    let a = 1.0 - (-dt / tau.max(0.01)).exp();
    let mut v = cur + (target - cur) * a;
    // A black screen ends at exactly off once the fade is below 1 %, without a long dim tail.
    if target == 0.0 && v < 0.01 {
        v = 0.0;
    }
    v.clamp(0.0, 1.0)
}

/// Requested brightness of a single-zone white device for one frame, before smoothing.
pub fn mono_level(p: &AmbientParams, f: &ScreenFrame) -> f32 {
    mono_reading(p, f).target
}

/// Measures one frame for a single-zone white device: white coverage and perceived brightness
/// of the whole display, and the logical brightness the selected mode asks for.
pub fn mono_reading(p: &AmbientParams, f: &ScreenFrame) -> MonoReading {
    let m = &p.mono;
    // Always the entire display: see [`MonoParams`].
    let rect = [0.0, 0.0, 1.0, 1.0];
    let coverage = f.white.white_share(rect, m.white_level, m.tolerance);
    let luminance = f.perceived_lightness();
    let share = match m.mode {
        MonoMode::WhiteArea => coverage,
        MonoMode::Luminance => luminance,
    };
    let reading = |target: f32| MonoReading { coverage, luminance, target, requested: 0.0 };
    if share < m.black_threshold.clamp(0.0, 0.2).max(0.002) {
        return reading(0.0);
    }
    let v = (share * m.sensitivity.clamp(0.25, 4.0)).clamp(0.0, 1.0);
    let v = match m.curve {
        ResponseCurve::Linear => v,
        ResponseCurve::EaseIn => v * v,
        ResponseCurve::EaseOut => 1.0 - (1.0 - v) * (1.0 - v),
        ResponseCurve::Smooth => v * v * (3.0 - 2.0 * v),
    };
    let v = v.powf(m.gamma.clamp(0.4, 2.5));
    let (lo, hi) = (m.min.clamp(0.0, 1.0), m.max.clamp(0.0, 1.0));
    reading((lo + (hi.max(lo) - lo) * v).clamp(0.0, 1.0) * p.brightness.clamp(0.0, 1.0))
}

fn region(r: [f32; 4]) -> [f32; 4] {
    let f = |v: f32| if v.is_finite() { v } else { 0.0 };
    let x0 = f(r[0]).clamp(0.0, 0.95);
    let y0 = f(r[1]).clamp(0.0, 0.95);
    [x0, y0, f(r[2]).clamp(x0 + 0.05, 1.0), f(r[3]).clamp(y0 + 0.05, 1.0)]
}

fn weighted(it: impl Iterator<Item = (Color, f32)>) -> Color {
    let (mut acc, mut ws) = (Color::BLACK, 0.0f32);
    for (c, w) in it {
        acc = Color::new(acc.r + c.r * w, acc.g + c.g * w, acc.b + c.b * w);
        ws += w;
    }
    if ws > 0.0 { acc.scale(1.0 / ws) } else { Color::BLACK }
}

/// The most prominent hue of the screen: a 24-bin hue histogram weighted by how colourful and
/// how large each region is; the winning bin's colours are averaged and given the screen's
/// mean lightness. Falls back to the mean for colourless screens.
fn dominant(g: &Grid, sens: f32) -> Color {
    const BINS: usize = 24;
    let mut w = [0.0f32; BINS];
    let mut acc = [Color::BLACK; BINS];
    let mut total = 0.0;
    for (i, c) in g.vivid.iter().enumerate() {
        let (s, v) = sat_val(*c);
        let h = hue(*c);
        let b = ((h * BINS as f32) as usize).min(BINS - 1);
        let wt = s * v * (0.2 + g.salience[i]);
        w[b] += wt;
        acc[b] = Color::new(acc[b].r + c.r * wt, acc[b].g + c.g * wt, acc[b].b + c.b * wt);
        total += wt;
    }
    let mean = weighted(g.mean.iter().map(|c| (*c, 1.0)));
    if total < 0.5 {
        return mean;
    }
    // Strongest bin together with its neighbours, so a hue split across two bins still wins.
    let best = (0..BINS)
        .max_by(|&a, &b| {
            let s = |k: usize| w[(k + BINS - 1) % BINS] + w[k] + w[(k + 1) % BINS];
            s(a).total_cmp(&s(b))
        })
        .unwrap_or(0);
    let ks = [(best + BINS - 1) % BINS, best, (best + 1) % BINS];
    let ws: f32 = ks.iter().map(|&k| w[k]).sum();
    let c = Color::new(ks.iter().map(|&k| acc[k].r).sum::<f32>() / ws, ks.iter().map(|&k| acc[k].g).sum::<f32>() / ws, ks.iter().map(|&k| acc[k].b).sum::<f32>() / ws);
    // The dominant hue at (at most) the vivid colour's own lightness; low sensitivity leans back
    // towards the plain mean.
    let (m, d) = (to_oklab(mean), to_oklab(c));
    let k = 0.4 + 0.6 * sens;
    from_oklab(Lab { l: m.l + (d.l - m.l) * k, a: m.a + (d.a - m.a) * k, b: m.b + (d.b - m.b) * k })
}

/// Hue 0..1.
fn hue(c: Color) -> f32 {
    let max = c.r.max(c.g).max(c.b);
    let min = c.r.min(c.g).min(c.b);
    let d = max - min;
    if d <= 0.0 {
        return 0.0;
    }
    let h = if max == c.r {
        ((c.g - c.b) / d).rem_euclid(6.0)
    } else if max == c.g {
        (c.b - c.r) / d + 2.0
    } else {
        (c.r - c.g) / d + 4.0
    };
    h / 6.0
}

#[cfg(test)]
mod tests {
    use super::*;

    fn img(w: usize, h: usize, f: impl Fn(usize, usize) -> Color) -> Vec<Color> {
        (0..h).flat_map(|y| (0..w).map(move |x| (x, y))).map(|(x, y)| f(x, y)).collect()
    }

    const RED: Color = Color { r: 1.0, g: 0.0, b: 0.0 };
    const GREEN: Color = Color { r: 0.0, g: 1.0, b: 0.0 };
    const BLUE: Color = Color { r: 0.0, g: 0.0, b: 1.0 };
    const WHITE: Color = Color { r: 1.0, g: 1.0, b: 1.0 };

    fn points() -> Vec<LedPoint> {
        // 16 × 6 board.
        (0..6).flat_map(|y| (0..16).map(move |x| (x, y))).enumerate().map(|(i, (x, y))| LedPoint { slot: i as u16, x: (x as f32 + 0.5) / 16.0, y: (y as f32 + 0.5) / 6.0, aspect: 2.8, w: 1.0 / 16.0, h: 1.0 / 6.0 }).collect()
    }

    fn params(mode: SamplingMode) -> AmbientParams {
        AmbientParams { mode, saturation: 1.0, vibrance: 0.0, ..Default::default() }
    }

    fn render(p: &AmbientParams, f: &ScreenFrame) -> Vec<Color> {
        AmbientState::default().render(p, &points(), Some(f), 0.0).unwrap().to_vec()
    }

    fn is_black(c: Color) -> bool {
        c.to_rgb() == ps_core::Rgb::BLACK
    }

    #[test]
    fn left_red_right_blue_maps_spatially() {
        let px = img(128, 72, |x, _| if x < 64 { RED } else { BLUE });
        let f = ScreenFrame::analyze(128, 72, &px, 1).unwrap();
        let out = render(&params(SamplingMode::Spatial), &f);
        let left = out[16 * 2];
        let right = out[16 * 2 + 15];
        assert!(left.r > 0.9 && left.b < 0.1, "{left:?}");
        assert!(right.b > 0.9 && right.r < 0.1, "{right:?}");
        // Keys near the middle blend smoothly rather than switching hard.
        let mid: Vec<f32> = (6..10).map(|x| out[16 * 2 + x].r).collect();
        assert!(mid.windows(2).all(|w| w[1] <= w[0] + 1e-3), "{mid:?}");
    }

    #[test]
    fn white_text_does_not_dominate() {
        // Orange scene with thin white subtitle lines across the bottom third.
        let orange = Color::new(1.0, 0.5, 0.0);
        let px = img(128, 72, |_, y| if y > 50 && y % 4 == 0 { WHITE } else { orange });
        let f = ScreenFrame::analyze(128, 72, &px, 1).unwrap();
        let bottom = render(&params(SamplingMode::Spatial), &f)[16 * 5 + 8];
        let (s, _) = sat_val(bottom);
        assert!(s > 0.8, "bottom row stays orange: {bottom:?}");
    }

    #[test]
    fn letterbox_bars_are_ignored() {
        // 2.39:1 film in a 16:9 frame: black bars top and bottom, green picture.
        let green = Color::new(0.1, 0.8, 0.2);
        let px = img(128, 72, |_, y| if !(9..63).contains(&y) { Color::BLACK } else { green });
        let f = ScreenFrame::analyze(128, 72, &px, 1).unwrap();
        assert!((f.content_rect[1] - 9.0 / 72.0).abs() < 1e-6 && (f.content_rect[3] - 63.0 / 72.0).abs() < 1e-6, "{:?}", f.content_rect);
        let out = render(&params(SamplingMode::Spatial), &f);
        assert!(out[0].g > 0.6, "top row shows the picture, not the bar: {:?}", out[0]);
        let mut p = params(SamplingMode::Spatial);
        p.black_bars = false;
        let out = render(&p, &f);
        assert!(out[0].g < out[16 * 3].g, "without detection the bar darkens the top row");
    }

    // ---- black handling (regressions for the "black areas light up white" report) ----------

    #[test]
    fn pure_black_screen_is_off_in_every_mode_and_setting() {
        let black = ScreenFrame::analyze(64, 36, &img(64, 36, |_, _| Color::BLACK), 1).unwrap();
        for mode in [SamplingMode::Spatial, SamplingMode::Dominant, SamplingMode::Average, SamplingMode::Edges, SamplingMode::Region] {
            for (sat, vib, min) in [(0.0, 0.0, 0.0), (3.0, 1.0, 0.0), (3.0, 1.0, 0.5), (1.15, 0.2, 0.3)] {
                let p = AmbientParams { mode, saturation: sat, vibrance: vib, min_brightness: min, contrast: 2.0, gamma: 0.4, intensity: 2.0, shadow_protection: 1.0, ..Default::default() };
                let out = render(&p, &black);
                assert!(out.iter().all(|c| *c == Color::BLACK), "{mode:?} sat {sat} vib {vib} min {min}: {:?}", out[0]);
            }
        }
    }

    #[test]
    fn black_region_next_to_white_stays_off() {
        // Left half black, right half white: the left keys must be off, the right keys lit.
        let px = img(128, 72, |x, _| if x < 64 { Color::BLACK } else { WHITE });
        let f = ScreenFrame::analyze(128, 72, &px, 1).unwrap();
        for mode in [SamplingMode::Spatial, SamplingMode::Edges] {
            let out = render(&params(mode), &f);
            for y in 0..6 {
                assert!(is_black(out[16 * y]), "{mode:?} row {y} left: {:?}", out[16 * y]);
                assert!(is_black(out[16 * y + 2]), "{mode:?} row {y}: {:?}", out[16 * y + 2]);
                assert!(out[16 * y + 15].r > 0.9 && out[16 * y + 15].g > 0.9, "{mode:?} row {y} right: {:?}", out[16 * y + 15]);
            }
        }
    }

    #[test]
    fn black_region_next_to_saturated_colour_is_not_contaminated() {
        // Black left half beside a saturated red right half.
        let px = img(128, 72, |x, _| if x < 64 { Color::BLACK } else { RED });
        let f = ScreenFrame::analyze(128, 72, &px, 1).unwrap();
        let p = AmbientParams { sensitivity: 1.0, ..params(SamplingMode::Spatial) };
        let out = render(&p, &f);
        assert!(is_black(out[16 * 2]) && is_black(out[16 * 2 + 3]), "{:?}", out[16 * 2 + 3]);
        assert!(out[16 * 2 + 15].r > 0.9);
    }

    #[test]
    fn dark_scene_with_bright_centre_is_not_cropped_as_bars() {
        // A night scene: dark top and bottom of different sizes, a bright object in the middle.
        // This used to be taken for letterbox bars, stretching the white centre over every key.
        let px = img(128, 72, |x, y| if (30..40).contains(&y) && (56..72).contains(&x) { WHITE } else if !(20..=45).contains(&y) { Color::new(0.01, 0.01, 0.015) } else { Color::new(0.03, 0.03, 0.04) });
        let f = ScreenFrame::analyze(128, 72, &px, 1).unwrap();
        assert_eq!(f.content_rect, [0.0, 0.0, 1.0, 1.0], "not letterbox: bars differ in size");
        let out = render(&params(SamplingMode::Spatial), &f);
        assert!(is_black(out[0]) && is_black(out[15]) && is_black(out[16 * 5]), "corners stay off: {:?}", out[0]);
    }

    #[test]
    fn dark_grey_is_dim_neutral_and_dark_colour_is_dim_colour() {
        let px = img(128, 72, |x, _| if x < 64 { Color::new(0.16, 0.16, 0.16) } else { Color::new(0.25, 0.0, 0.0) });
        let f = ScreenFrame::analyze(128, 72, &px, 1).unwrap();
        let out = render(&params(SamplingMode::Spatial), &f);
        let grey = out[16 * 2];
        assert!(grey.r > 0.0 && grey.r < 0.25 && (grey.r - grey.g).abs() < 0.01 && (grey.g - grey.b).abs() < 0.01, "{grey:?}");
        let red = out[16 * 2 + 15];
        assert!(red.r > 0.0 && red.r < 0.4 && red.g < 0.02 && red.b < 0.02, "{red:?}");
    }

    #[test]
    fn min_brightness_does_not_light_black_unless_asked() {
        let px = img(128, 72, |x, _| if x < 64 { Color::BLACK } else { BLUE });
        let f = ScreenFrame::analyze(128, 72, &px, 1).unwrap();
        let p = AmbientParams { min_brightness: 0.4, ..params(SamplingMode::Spatial) };
        assert!(is_black(render(&p, &f)[16 * 2]));
        let p = AmbientParams { min_brightness: 0.4, preserve_black: false, ..params(SamplingMode::Spatial) };
        let c = render(&p, &f)[16 * 2];
        assert!(!is_black(c) && (c.r - c.g).abs() < 0.01, "explicit floor gives dim neutral light: {c:?}");
    }

    #[test]
    fn capture_failure_holds_then_fades_to_black() {
        let lit = ScreenFrame::analyze(64, 36, &img(64, 36, |_, _| RED), 1).unwrap();
        let p = params(SamplingMode::Average);
        let pts = points();
        let mut st = AmbientState::default();
        assert!(st.render(&p, &pts, None, 0.0).is_none(), "transparent before the first frame");
        st.render(&p, &pts, Some(&lit), 0.0);
        let held = st.render(&p, &pts, None, 0.5).unwrap()[0];
        assert!(held.r > 0.9, "held briefly: {held:?}");
        let mut last = held;
        for i in 0..80 {
            last = st.render(&p, &pts, None, 1.0 + i as f32 * 0.05).unwrap()[0];
        }
        assert_eq!(last, Color::BLACK, "faded to black, never to white");
    }

    #[test]
    fn all_black_screen_has_no_bars_and_follows_or_holds() {
        let black = img(64, 36, |_, _| Color::BLACK);
        let f = ScreenFrame::analyze(64, 36, &black, 2).unwrap();
        assert_eq!(f.content_rect, [0.0, 0.0, 1.0, 1.0]);
        let lit = ScreenFrame::analyze(64, 36, &img(64, 36, |_, _| RED), 1).unwrap();
        let pts = points();
        for (mode, expect_lit) in [(DarkScene::Follow, false), (DarkScene::Hold, true)] {
            let mut p = params(SamplingMode::Spatial);
            p.dark_scene = mode;
            let mut st = AmbientState::default();
            st.render(&p, &pts, Some(&lit), 0.0);
            let mut out = vec![];
            for i in 1..80 {
                out = st.render(&p, &pts, Some(&f), i as f32 * 0.05).unwrap().to_vec();
            }
            assert_eq!(out[0].r > 0.5, expect_lit, "{mode:?}");
            if !expect_lit {
                assert!(out.iter().all(|c| *c == Color::BLACK), "Follow ends exactly black");
            }
        }
    }

    #[test]
    fn bar_tracker_confirms_new_bars_and_drops_them_at_once() {
        let film = img(128, 72, |_, y| if !(9..63).contains(&y) { Color::BLACK } else { Color::new(0.2, 0.6, 0.3) });
        let full = img(128, 72, |_, _| Color::new(0.2, 0.6, 0.3));
        let mut t = BarTracker::default();
        let f = ScreenFrame::analyze_tracked(128, 72, &full, 0, &mut t).unwrap();
        assert_eq!(f.content_rect, [0.0, 0.0, 1.0, 1.0]);
        for i in 0..BAR_CONFIRM - 1 {
            let f = ScreenFrame::analyze_tracked(128, 72, &film, i as u64, &mut t).unwrap();
            assert_eq!(f.content_rect, [0.0, 0.0, 1.0, 1.0], "not yet confirmed at {i}");
        }
        let f = ScreenFrame::analyze_tracked(128, 72, &film, 99, &mut t).unwrap();
        assert!(f.content_rect[1] > 0.1, "confirmed: {:?}", f.content_rect);
        let f = ScreenFrame::analyze_tracked(128, 72, &full, 100, &mut t).unwrap();
        assert_eq!(f.content_rect, [0.0, 0.0, 1.0, 1.0], "picture in the bars: dropped at once");
    }

    // ---- colour quality ---------------------------------------------------------------------

    #[test]
    fn mixed_hues_do_not_turn_grey_or_brown() {
        // Red and green stripes inside every zone.
        let px = img(128, 72, |x, _| if (x / 4) % 2 == 0 { RED } else { GREEN });
        let f = ScreenFrame::analyze(128, 72, &px, 1).unwrap();
        let c = render(&AmbientParams { sensitivity: 1.0, ..params(SamplingMode::Spatial) }, &f)[16 * 2 + 7];
        let (s, _) = sat_val(c);
        assert!(s > 0.6, "stays colourful: {c:?}");
    }

    #[test]
    fn saturation_and_vibrance_reach_the_output() {
        let muted = Color::new(0.55, 0.45, 0.4);
        let f = ScreenFrame::analyze(64, 36, &img(64, 36, |_, _| muted), 1).unwrap();
        let s = |p: AmbientParams| sat_val(render(&p, &f)[0]).0;
        let base = s(params(SamplingMode::Average));
        assert!(s(AmbientParams { saturation: 0.0, ..params(SamplingMode::Average) }) < 0.02);
        assert!(s(AmbientParams { saturation: 2.5, ..params(SamplingMode::Average) }) > base * 1.8);
        assert!(s(AmbientParams { vibrance: 1.0, ..params(SamplingMode::Average) }) > base * 1.3);
    }

    #[test]
    fn small_notification_does_not_flash_but_scene_cut_is_followed() {
        let pts = points();
        let p = params(SamplingMode::Spatial);
        let base = ScreenFrame::analyze(128, 72, &img(128, 72, |_, _| Color::new(0.1, 0.1, 0.4)), 1).unwrap();
        let popup = ScreenFrame::analyze(128, 72, &img(128, 72, |x, y| if x > 110 && y > 60 { WHITE } else { Color::new(0.1, 0.1, 0.4) }), 2).unwrap();
        let cut = ScreenFrame::analyze(128, 72, &img(128, 72, |_, _| Color::new(0.9, 0.5, 0.0)), 3).unwrap();
        let mut st = AmbientState::default();
        st.render(&p, &pts, Some(&base), 0.0);
        let a = st.render(&p, &pts, Some(&popup), 0.05).unwrap()[16 * 5 + 15];
        let corner_target = render(&p, &popup)[16 * 5 + 15];
        let start = render(&p, &base)[16 * 5 + 15];
        let popup_progress = (a.r - start.r) / (corner_target.r - start.r);
        let mut st = AmbientState::default();
        st.render(&p, &pts, Some(&base), 0.0);
        let b = st.render(&p, &pts, Some(&cut), 0.05).unwrap()[16 * 5 + 15];
        let cut_target = render(&p, &cut)[16 * 5 + 15];
        let cut_progress = (b.r - start.r) / (cut_target.r - start.r);
        assert!(cut_progress > popup_progress * 2.0, "cut {cut_progress} popup {popup_progress}");
    }

    #[test]
    fn dominant_and_average_differ() {
        // Mostly grey screen with a strong purple area.
        let purple = Color::new(0.6, 0.1, 0.9);
        let grey = Color::new(0.4, 0.4, 0.4);
        let px = img(128, 72, |x, y| if x < 40 && y < 40 { purple } else { grey });
        let f = ScreenFrame::analyze(128, 72, &px, 1).unwrap();
        let d = render(&params(SamplingMode::Dominant), &f)[0];
        let a = render(&params(SamplingMode::Average), &f)[0];
        assert!(sat_val(d).0 > 0.6, "dominant is purple: {d:?}");
        assert!(sat_val(a).0 < 0.4, "average is muted: {a:?}");
    }

    #[test]
    fn small_changes_are_smoothed_and_scene_cuts_followed() {
        let pts = points();
        let p = params(SamplingMode::Average);
        let a = ScreenFrame::analyze(64, 36, &img(64, 36, |_, _| Color::new(0.5, 0.2, 0.2)), 1).unwrap();
        let small = ScreenFrame::analyze(64, 36, &img(64, 36, |_, _| Color::new(0.55, 0.2, 0.2)), 2).unwrap();
        let cut = ScreenFrame::analyze(64, 36, &img(64, 36, |_, _| Color::new(0.0, 0.2, 0.9)), 3).unwrap();
        let start = render(&p, &a)[0];
        let (small_t, cut_t) = (render(&p, &small)[0], render(&p, &cut)[0]);
        let mut st = AmbientState::default();
        st.render(&p, &pts, Some(&a), 0.0);
        let s1 = st.render(&p, &pts, Some(&small), 0.1).unwrap()[0];
        let small_progress = (s1.r - start.r) / (small_t.r - start.r);
        let mut st = AmbientState::default();
        st.render(&p, &pts, Some(&a), 0.0);
        let c1 = st.render(&p, &pts, Some(&cut), 0.1).unwrap()[0];
        let cut_progress = (c1.b - start.b) / (cut_t.b - start.b);
        assert!(cut_progress > small_progress * 2.0, "cut {cut_progress} vs small {small_progress}");
        // Paused time (dt = 0) changes nothing.
        let c2 = st.render(&p, &pts, Some(&cut), 0.1).unwrap()[0];
        assert_eq!(c1, c2);
    }

    #[test]
    fn edges_and_region_modes_render() {
        let px = img(128, 72, |x, y| if y < 6 { RED } else if x > 120 { BLUE } else { Color::new(0.2, 0.2, 0.2) });
        let f = ScreenFrame::analyze(128, 72, &px, 1).unwrap();
        let e = render(&params(SamplingMode::Edges), &f);
        assert!(e[3].r > e[3].b, "top keys take the top edge");
        let mut p = params(SamplingMode::Region);
        p.region = [0.9, 0.2, 1.0, 1.0];
        let r = render(&p, &f);
        assert!(r[16 * 3 + 15].b > 0.5, "region on the blue strip");
    }

    #[test]
    fn tiny_or_bad_images_are_rejected_or_handled() {
        assert!(ScreenFrame::analyze(2, 2, &[Color::BLACK; 4], 0).is_none());
        assert!(ScreenFrame::analyze(10, 10, &[Color::BLACK; 5], 0).is_none());
        let f = ScreenFrame::analyze(8, 6, &img(8, 6, |_, _| RED), 0).unwrap();
        assert!(f.full.mean.iter().all(|c| c.r > 0.9));
        // NaN pixels count as black, never as white.
        let f = ScreenFrame::analyze(16, 9, &img(16, 9, |_, _| Color::new(f32::NAN, f32::NAN, f32::NAN)), 0).unwrap();
        assert!(render(&params(SamplingMode::Spatial), &f).iter().all(|c| *c == Color::BLACK));
    }

    #[test]
    fn params_json_defaults_and_rates() {
        let p: AmbientParams = serde_json::from_str(r#"{"mode":"edges","performance":"eco"}"#).unwrap();
        assert_eq!(p.mode, SamplingMode::Edges);
        assert_eq!(p.sample_rate(), 10);
        assert!(p.preserve_black && p.mono.mode == MonoMode::WhiteArea);
        assert_eq!(AmbientParams { performance: Performance::Custom, rate: 500, ..Default::default() }.sample_rate(), 60);
        // A layer saved before Stage 4 (no new fields) still loads.
        let old = r#"{"display":null,"mode":"spatial","region":[0.25,0.25,0.75,0.75],"brightness":0.8,"saturation":1.6,"sensitivity":0.6,"dark_scene":"follow","min_brightness":0.0,"black_bars":true,"smoothing":0.5,"response":0.6,"transition":0.35,"performance":"balanced","rate":30}"#;
        let p: AmbientParams = serde_json::from_str(old).unwrap();
        assert_eq!(p.saturation, 1.6);
        assert_eq!(p.vibrance, AmbientParams::default().vibrance);
    }

    // ---- white-area detection (single-zone white keyboards) ---------------------------------

    fn mono(px: &[Color], p: &AmbientParams) -> f32 {
        let f = ScreenFrame::analyze(128, 72, px, 1).unwrap();
        mono_level(p, &f)
    }

    #[test]
    fn white_area_ignores_saturated_and_black_screens() {
        let p = AmbientParams::default();
        for c in [Color::BLACK, RED, GREEN, BLUE, Color::new(1.0, 1.0, 0.0), Color::new(0.0, 1.0, 1.0)] {
            assert_eq!(mono(&img(128, 72, |_, _| c), &p), 0.0, "{c:?}");
        }
    }

    #[test]
    fn white_area_follows_the_share_of_white() {
        let p = AmbientParams::default();
        for share in [0.25f32, 0.5, 0.75, 1.0] {
            let cut = (128.0 * share) as usize;
            let v = mono(&img(128, 72, |x, _| if x < cut { WHITE } else { Color::BLACK }), &p);
            assert!((v - share).abs() < 0.04, "{share}: {v}");
        }
        // White on a saturated background counts only the white part.
        let v = mono(&img(128, 72, |x, _| if x < 32 { WHITE } else { RED }), &p);
        assert!((v - 0.25).abs() < 0.04, "{v}");
    }

    #[test]
    fn white_area_controls_work() {
        let half = img(128, 72, |x, _| if x < 64 { WHITE } else { Color::BLACK });
        let p = AmbientParams { mono: MonoParams { max: 0.6, ..Default::default() }, ..Default::default() };
        assert!((mono(&half, &p) - 0.3).abs() < 0.03);
        let p = AmbientParams { mono: MonoParams { sensitivity: 2.0, ..Default::default() }, ..Default::default() };
        assert!(mono(&half, &p) > 0.95);
        let p = AmbientParams { mono: MonoParams { min: 0.2, ..Default::default() }, ..Default::default() };
        assert_eq!(mono(&img(128, 72, |_, _| Color::BLACK), &p), 0.0, "black is off even with a minimum");
        // Light grey below the white level does not count; a pale tint within tolerance does.
        let grey = img(128, 72, |_, _| Color::new(0.6, 0.6, 0.6));
        assert_eq!(mono(&grey, &AmbientParams::default()), 0.0);
        let tinted = img(128, 72, |_, _| Color::new(1.0, 0.95, 0.92));
        assert!(mono(&tinted, &AmbientParams::default()) > 0.9);
        let strict = AmbientParams { mono: MonoParams { tolerance: 0.03, ..Default::default() }, ..Default::default() };
        assert!(mono(&tinted, &strict) < 0.1);
        // Screen luminance mode responds to colours too.
        let lum = AmbientParams { mono: MonoParams { mode: MonoMode::Luminance, ..Default::default() }, ..Default::default() };
        assert!(mono(&img(128, 72, |_, _| GREEN), &lum) > 0.5);
    }

    #[test]
    fn mono_state_smooths_and_fades_to_off_without_frames() {
        let p = AmbientParams::default();
        let white = ScreenFrame::analyze(64, 36, &img(64, 36, |_, _| WHITE), 1).unwrap();
        let mut st = AmbientState::default();
        assert_eq!(st.render_mono(&p, None, 0.0), None);
        assert!(st.render_mono(&p, Some(&white), 0.0).unwrap() > 0.95);
        let mut v = 1.0;
        for i in 0..80 {
            v = st.render_mono(&p, None, 0.05 * i as f32 + 0.05).unwrap();
        }
        assert_eq!(v, 0.0);
    }

    // ---- screen-controlled brightness (ASUS white backlight) ---------------------------------

    fn reading(w: usize, h: usize, px: &[Color], p: &AmbientParams) -> MonoReading {
        mono_reading(p, &ScreenFrame::analyze(w, h, px, 1).unwrap())
    }

    #[test]
    fn white_coverage_follows_the_requested_table() {
        let p = AmbientParams::default();
        for share in [0.0f32, 0.1, 0.25, 0.5, 0.75, 1.0] {
            let cut = (160.0 * share).round() as usize;
            let r = reading(160, 100, &img(160, 100, |x, _| if x < cut { WHITE } else { Color::BLACK }), &p);
            assert!((r.coverage - share).abs() < 0.02, "coverage {share}: {}", r.coverage);
            assert!((r.target - share).abs() < 0.02, "target {share}: {}", r.target);
        }
        // The same share spread as text-like stripes counts the same.
        let r = reading(160, 100, &img(160, 100, |_, y| if y % 4 == 0 { WHITE } else { Color::BLACK }), &p);
        assert!((r.target - 0.25).abs() < 0.02, "{}", r.target);
    }

    #[test]
    fn regression_a_letterboxed_white_centre_is_not_a_white_screen() {
        // The earlier build measured inside the detected black bars: a white middle between bars
        // read as a 100 % white screen, so the backlight went to High.
        let p = AmbientParams { black_bars: true, ..AmbientParams::default() };
        assert!(p.black_bars);
        let film = img(128, 72, |_, y| if (12..60).contains(&y) { WHITE } else { Color::BLACK });
        let f = ScreenFrame::analyze(128, 72, &film, 1).unwrap();
        assert!(f.content_rect[1] > 0.1, "bars are detected for colour devices");
        let r = mono_reading(&p, &f);
        assert!((r.target - 48.0 / 72.0).abs() < 0.03, "whole display measured: {}", r.target);
        // Region or spatial mapping settings of a colour layer do not crop it either.
        let p = AmbientParams { mode: SamplingMode::Region, region: [0.4, 0.4, 0.6, 0.6], ..AmbientParams::default() };
        let r = mono_reading(&p, &ScreenFrame::analyze(128, 72, &img(128, 72, |x, _| if x < 32 { WHITE } else { Color::BLACK }), 1).unwrap());
        assert!((r.target - 0.25).abs() < 0.02, "{}", r.target);
    }

    #[test]
    fn grayscale_and_coloured_content() {
        let p = AmbientParams::default();
        let lum = AmbientParams { mono: MonoParams { mode: MonoMode::Luminance, ..Default::default() }, ..Default::default() };
        // Mid grey is not white, but it is half bright.
        let grey = img(64, 40, |_, _| Color::new(0.5, 0.5, 0.5));
        assert_eq!(reading(64, 40, &grey, &p).target, 0.0);
        let g = reading(64, 40, &grey, &lum).target;
        assert!(g > 0.4 && g < 0.75, "grey perceived {g}");
        // Grey ramp: perceived brightness rises with the grey level.
        let mut last = -1.0;
        for v in [0.0f32, 0.2, 0.4, 0.6, 0.8, 1.0] {
            let r = reading(64, 40, &img(64, 40, |_, _| Color::new(v, v, v)), &lum).target;
            assert!(r > last || (v == 0.0 && r == 0.0), "{v}: {r}");
            last = r;
        }
        // Bright colours: no white coverage, high perceived brightness. Dark colours: low.
        let yellow = img(64, 40, |_, _| Color::new(1.0, 0.9, 0.0));
        assert_eq!(reading(64, 40, &yellow, &p).coverage, 0.0);
        assert!(reading(64, 40, &yellow, &lum).target > 0.8);
        let navy = img(64, 40, |_, _| Color::new(0.0, 0.0, 0.25));
        assert!(reading(64, 40, &navy, &lum).target < 0.3);
        assert_eq!(reading(64, 40, &img(64, 40, |_, _| Color::BLACK), &lum).target, 0.0);
        // Both numbers are always measured, whichever mode is selected.
        let r = reading(64, 40, &yellow, &p);
        assert!(r.luminance > 0.8 && r.coverage == 0.0);
    }

    #[test]
    fn resolution_and_aspect_do_not_change_the_result() {
        let p = AmbientParams::default();
        // The downsampled capture of 1920×1080, 2560×1600 (16:10) and a rotated portrait display.
        for (w, h) in [(160usize, 90usize), (128, 80), (90, 160), (37, 23)] {
            let cut = w / 2;
            let r = reading(w, h, &img(w, h, |x, _| if x < cut { WHITE } else { Color::BLACK }), &p);
            assert!((r.target - cut as f32 / w as f32).abs() < 0.02, "{w}×{h}: {}", r.target);
        }
    }

    #[test]
    fn black_screen_threshold() {
        let p = AmbientParams { mono: MonoParams { black_threshold: 0.05, ..Default::default() }, ..Default::default() };
        // 3 % white (a small window) counts as black with a 5 % threshold, 10 % does not.
        let small = img(100, 100, |x, y| if x < 30 && y < 10 { WHITE } else { Color::BLACK });
        assert_eq!(reading(100, 100, &small, &p).target, 0.0);
        let more = img(100, 100, |x, _| if x < 10 { WHITE } else { Color::BLACK });
        assert!((reading(100, 100, &more, &p).target - 0.1).abs() < 0.02);
    }

    #[test]
    fn engine_uses_the_selected_display() {
        use ps_core::{KeyPos, Layout};
        let keys = (0..4).map(|i| KeyPos { id: format!("k{i}"), label: String::new(), x: i as f32, y: 0.0, w: 1.0, h: 1.0, led: Some(0), shape: "key".into() }).collect();
        let layout = Layout { width: 4.0, height: 1.0, led_slots: 1, keys, art: None, variants: Vec::new(), variant: String::new() };
        let white = std::sync::Arc::new(ScreenFrame::analyze(64, 36, &img(64, 36, |_, _| WHITE), 1).unwrap());
        let black = std::sync::Arc::new(ScreenFrame::analyze(64, 36, &img(64, 36, |_, _| Color::BLACK), 1).unwrap());
        let screens = move |p: &AmbientParams| Some(if p.display.as_deref() == Some(r"\\.\DISPLAY2") { white.clone() } else { black.clone() });
        for (display, lit) in [(None, false), (Some(r"\\.\DISPLAY2".to_string()), true)] {
            let mut e = crate::Engine::new(&layout);
            e.set_monochrome(true);
            let p = AmbientParams { display: display.clone(), ..AmbientParams::default() };
            let scene = crate::Scene { layers: vec![crate::Layer { id: "a".into(), name: "a".into(), visible: true, opacity: 1.0, blend: crate::BlendMode::Normal, effect: crate::Effect::Ambient(p), mask: None, group: None }], ..Default::default() };
            let out = e.render_with(&scene, 0.0, &screens);
            assert_eq!(out[0].r > 200, lit, "{display:?}: {:?}", out[0]);
            let r = e.mono_reading().unwrap();
            assert_eq!(r.coverage > 0.9, lit);
        }
    }

    fn settle(m: &MonoParams, from: f32, to: f32, secs: f32) -> f32 {
        let mut v = from;
        let mut t = 0.0;
        while t < secs {
            v = mono_step(m, v, to, 1.0 / 30.0);
            t += 1.0 / 30.0;
        }
        v
    }

    #[test]
    fn transitions_are_smooth_fast_for_big_changes_and_never_overshoot() {
        let m = MonoParams::default();
        // Rapid change (black → white page): most of the way within half a second.
        assert!(settle(&m, 0.0, 1.0, 0.5) > 0.85);
        // Gradual change: follows monotonically without overshoot.
        let mut v = 0.2;
        let mut last = v;
        for i in 0..90 {
            let target = 0.2 + 0.4 * i as f32 / 90.0;
            v = mono_step(&m, v, target, 1.0 / 30.0);
            assert!(v >= last - 1e-6 && v <= target + 1e-6, "{i}: {v} vs {target}");
            last = v;
        }
        // Brightening and dimming speeds are independent.
        let fast_up = MonoParams { rise: 1.0, fall: 0.0, ..Default::default() };
        let up = settle(&fast_up, 0.2, 0.8, 0.15) - 0.2;
        let down = 0.8 - settle(&fast_up, 0.8, 0.2, 0.15);
        assert!(up > 2.0 * down, "rise {up} vs fall {down}");
        // Response speed scales both.
        let slow = MonoParams { response: 0.0, ..Default::default() };
        assert!(settle(&slow, 0.0, 1.0, 0.3) < settle(&m, 0.0, 1.0, 0.3));
    }

    #[test]
    fn small_fluctuations_are_calmed() {
        let calm = MonoParams { smoothness: 1.0, ..Default::default() };
        let raw = MonoParams { smoothness: 0.0, ..Default::default() };
        // Text scrolling or a blinking cursor: the measured amount flickers by 4 % every frame.
        let wobble = |m: &MonoParams| {
            let mut v = 0.52;
            let (mut lo, mut hi) = (1.0f32, 0.0f32);
            for i in 0..120 {
                v = mono_step(m, v, if i % 2 == 0 { 0.54 } else { 0.5 }, 1.0 / 30.0);
                if i > 30 {
                    lo = lo.min(v);
                    hi = hi.max(v);
                }
            }
            hi - lo
        };
        let (c, r) = (wobble(&calm), wobble(&raw));
        assert!(c < 0.004, "calm {c}");
        assert!(c < r, "calm {c} vs raw {r}");
    }

        // ---- screen mapping ----------------------------------------------------------------------

    /// Left half red, right half blue; top half green-tinted in the bottom quarter for Fill.
    fn halves() -> ScreenFrame {
        ScreenFrame::analyze(128, 80, &img(128, 80, |x, _| if x < 64 { RED } else { BLUE }), 1).unwrap()
    }

    fn red_share(c: Color) -> f32 {
        c.r / (c.r + c.b).max(1e-6)
    }

    #[test]
    fn full_mapping_spans_the_whole_display_by_default() {
        let f = halves();
        let out = render(&params(SamplingMode::Spatial), &f);
        // Leftmost and rightmost columns of the middle row.
        assert!(red_share(out[2 * 16]) > 0.95, "left keys show the left of the display");
        assert!(red_share(out[2 * 16 + 15]) < 0.05, "right keys show the right of the display");
        assert_eq!(f.aspect, 1.6);
    }

    #[test]
    fn flips_mirror_the_mapping() {
        let f = halves();
        let mut p = params(SamplingMode::Spatial);
        p.mappings.insert("primary".into(), ScreenMapping { flip_x: true, ..Default::default() });
        let out = render(&p, &f);
        assert!(red_share(out[2 * 16]) < 0.05 && red_share(out[2 * 16 + 15]) > 0.95);
    }

    #[test]
    fn preserve_aspect_ratio_leaves_keys_beyond_the_display_off() {
        // 16:10 display on a 2.8:1 board: the display covers the middle 57 % of the width.
        let f = ScreenFrame::analyze(128, 80, &img(128, 80, |_, _| WHITE), 1).unwrap();
        let mut p = params(SamplingMode::Spatial);
        p.mappings.insert("primary".into(), ScreenMapping { mode: MapMode::Fit, ..Default::default() });
        let out = render(&p, &f);
        assert_eq!(out[2 * 16], Color::BLACK, "outermost key is outside the display");
        assert!(out[2 * 16 + 8].r > 0.5, "middle keys see the display");
        let m = map_points(&points(), &p.mapping(), 1.6);
        let unmapped = m.iter().filter(|x| !x.mapped).count();
        assert!(unmapped > 0 && unmapped < m.len() / 2, "{unmapped} keys unused");
    }

    #[test]
    fn fill_crops_the_display_instead() {
        let m = ScreenMapping { mode: MapMode::Fill, ..Default::default() };
        let [cx, cy, w, h] = m.source(1.6, 2.8);
        assert_eq!((cx, cy, w), (0.5, 0.5, 1.0));
        assert!((h - 1.6 / 2.8).abs() < 1e-6, "only the middle band of the display is used");
        assert!(map_points(&points(), &m, 1.6).iter().all(|p| p.mapped));
    }

    #[test]
    fn custom_region_offset_scale_and_zoom() {
        let m = ScreenMapping { mode: MapMode::Custom, region: [0.0, 0.0, 0.5, 1.0], ..Default::default() };
        let pts = map_points(&points(), &m, 1.6);
        assert!(pts.iter().all(|p| p.x <= 0.5 + 1e-4), "only the left half is sampled");
        let f = halves();
        let mut p = params(SamplingMode::Spatial);
        p.mappings.insert("primary".into(), m);
        assert!(render(&p, &f).iter().take(96).all(|c| red_share(*c) > 0.9));
        // Zoom 2 halves the sampled size around the centre; offset moves it.
        let z = ScreenMapping { zoom: 2.0, offset: [0.1, 0.0], ..Default::default() }.source(1.6, 2.8);
        assert!((z[0] - 0.6).abs() < 1e-6 && (z[2] - 0.5).abs() < 1e-6);
        // Lock aspect forces equal scales; out-of-range values are clamped.
        let s = ScreenMapping { scale: [2.0, 0.5], lock_aspect: true, zoom: 99.0, ..Default::default() }.sanitized();
        assert_eq!((s.scale, s.zoom), ([2.0, 2.0], 4.0));
    }

    #[test]
    fn old_region_layers_keep_their_rectangle() {
        let p = AmbientParams { mode: SamplingMode::Region, region: [0.1, 0.2, 0.6, 0.9], ..Default::default() };
        let m = p.mapping();
        assert_eq!(m.mode, MapMode::Custom);
        assert_eq!(m.region, [0.1, 0.2, 0.6, 0.9]);
        // Mappings are kept per display.
        let mut p = AmbientParams { display: Some("DISPLAY2".into()), ..Default::default() };
        p.mappings.insert("primary".into(), ScreenMapping { flip_x: true, ..Default::default() });
        assert!(!p.mapping().flip_x, "DISPLAY2 has its own (default) mapping");
        p.mappings.insert("DISPLAY2".into(), ScreenMapping { flip_y: true, ..Default::default() });
        assert!(p.mapping().flip_y);
    }

    #[test]
    fn key_sizes_set_the_sampling_area() {
        // A wide key (space bar) samples a wider area than a normal key.
        let mut pts = points();
        pts[0].w = 6.25 / 16.0;
        let m = map_points(&pts, &ScreenMapping::default(), 1.6);
        assert!(m[0].rx > 5.0 * m[1].rx);
    }
}
